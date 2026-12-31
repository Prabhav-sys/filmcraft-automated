//! Canonical serialisation and guarded RFC 6902 repair patches (blueprint 02 §8, 07 §5b).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{EdlError, Result};
use crate::types::{AiEdlV1, Operation};

/// One RFC 6902 patch operation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum PatchOp {
    Add { path: String, value: Value },
    Remove { path: String },
    Replace { path: String, value: Value },
    Move { from: String, path: String },
}

/// Recursively sorts object keys, producing canonical JSON data.
pub fn canonical_value(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted = Map::new();
            let mut keys: Vec<String> = map.keys().cloned().collect();
            keys.sort();
            for key in keys {
                if let Some(v) = map.get(&key) {
                    sorted.insert(key, canonical_value(v.clone()));
                }
            }
            Value::Object(sorted)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(canonical_value).collect()),
        other => other,
    }
}

/// Canonical bytes: UTF-8 compact JSON, sorted keys, operations in canonical order.
pub fn canonical_bytes(edl: &AiEdlV1) -> Result<Vec<u8>> {
    let mut doc = edl.clone();
    doc.operations.sort_by(|a, b| a.canonical_key().cmp(&b.canonical_key()));
    let value = serde_json::to_value(doc)?;
    let canonical = canonical_value(value);
    serde_json::to_vec(&canonical).map_err(EdlError::from)
}

/// Canonical UTF-8 JSON string.
pub fn canonical_json(edl: &AiEdlV1) -> Result<String> {
    String::from_utf8(canonical_bytes(edl)?).map_err(|e| EdlError::Canonical(e.to_string()))
}

/// Apply a bounded RFC 6902 patch to a clone of `edl`, then re-validate.
///
/// Guards (blueprint 07 §5b):
/// - at most `max_ops` entries (also capped at 32);
/// - `Add`/`Remove`/`Replace`/`Move` are confined to `/operations` and its entries;
/// - `Replace` of an existing operation is allowed only when its `op_id` is in `allowed_op_ids`;
/// - `Add` at `/operations/-` is allowed only when the new `Operation` deserialises and its
///   `op_id` is not already present;
/// - no path may mention `schema_version`, `kind`, `qa_policy`, `source_project`, `source_media`,
///   `profile` or `job_id`.
pub fn apply_repair_patch(edl: &AiEdlV1, patch: &[PatchOp], allowed_op_ids: &BTreeSet<String>, max_ops: u32) -> Result<AiEdlV1> {
    if patch.is_empty() {
        return Err(EdlError::Patch("empty patch".into()));
    }
    if patch.len() > usize::try_from(max_ops.min(32)).unwrap_or(0) {
        return Err(EdlError::Patch("patch exceeds max_patch_ops".into()));
    }
    for op in patch {
        check_patch_op(op, allowed_op_ids)?;
    }
    let mut value = serde_json::to_value(edl)?;
    for op in patch {
        apply_one(&mut value, op, allowed_op_ids)?;
    }
    let patched: AiEdlV1 = serde_json::from_value(value)?;
    let issues = crate::validate::validate(&patched);
    if issues.is_empty() {
        Ok(patched)
    } else {
        Err(EdlError::Validation(issues))
    }
}

fn forbidden_segment(segment: &str) -> bool {
    matches!(
        segment,
        "schema_version" | "kind" | "qa_policy" | "source_project" | "source_media" | "profile" | "job_id"
    )
}

fn check_path(path: &str, allow_append: bool) -> Result<Vec<String>> {
    let parts: Vec<String> = path.split('/').skip(1).map(str::to_owned).collect();
    if path.is_empty() || !path.starts_with('/') || parts.is_empty() || parts[0] != "operations" {
        return Err(EdlError::Patch(format!("path outside /operations: {path}")));
    }
    if parts.iter().any(|p| forbidden_segment(p) || p.contains('~') || p.contains("..")) {
        return Err(EdlError::Patch(format!("forbidden path segment: {path}")));
    }
    if parts.len() > 3 {
        return Err(EdlError::Patch(format!("path too deep: {path}")));
    }
    if allow_append && parts.len() == 2 && parts[1] == "-" {
        return Ok(parts);
    }
    if parts.len() >= 2 && parts[1] != "-" {
        parts[1].parse::<usize>().map_err(|_| EdlError::Patch(format!("non-numeric operation index: {path}")))?;
    }
    Ok(parts)
}

fn op_id_at(value: &Value, parts: &[String]) -> Result<Option<String>> {
    if parts.len() < 2 {
        return Ok(None);
    }
    let index = parts[1].parse::<usize>().map_err(|_| EdlError::Patch("bad operation index".into()))?;
    let Some(ops) = value.get("operations").and_then(Value::as_array) else {
        return Err(EdlError::Patch("missing operations array".into()));
    };
    let Some(entry) = ops.get(index) else {
        return Err(EdlError::Patch("operation index out of bounds".into()));
    };
    Ok(entry.get("op_id").and_then(Value::as_str).map(str::to_owned))
}

fn ensure_allowed(id: Option<&str>, allowed: &BTreeSet<String>) -> Result<()> {
    match id {
        Some(id) if allowed.contains(id) => Ok(()),
        Some(id) => Err(EdlError::Patch(format!("operation {id} is not in the repair allow-list"))),
        None => Err(EdlError::Patch("operation has no op_id".into())),
    }
}

fn check_patch_op(op: &PatchOp, allowed: &BTreeSet<String>) -> Result<()> {
    match op {
        PatchOp::Add { path, .. } | PatchOp::Replace { path, .. } => {
            check_path(path, true)?;
            Ok(())
        }
        PatchOp::Remove { path } => {
            check_path(path, false)?;
            Ok(())
        }
        PatchOp::Move { from, path } => {
            check_path(from, false)?;
            check_path(path, false)?;
            Ok(())
        }
    }
}

fn check_new_operation(value: &Value, existing: &Value) -> Result<()> {
    let op: Operation = serde_json::from_value(value.clone())?;
    let ops = existing.get("operations").and_then(Value::as_array).ok_or_else(|| EdlError::Patch("missing operations".into()))?;
    if ops.iter().any(|e| e.get("op_id") == Some(&Value::String(op.op_id().0.clone()))) {
        return Err(EdlError::Patch("added op_id already exists".into()));
    }
    Ok(())
}

fn replace_at(root: &mut Value, parts: &[String], value: Value, allowed: &BTreeSet<String>) -> Result<()> {
    let id = op_id_at(root, parts)?;
    ensure_allowed(id.as_deref(), allowed)?;
    let index = parts[1].parse::<usize>().map_err(|_| EdlError::Patch("bad index".into()))?;
    let ops = root.get_mut("operations").and_then(Value::as_array_mut).ok_or_else(|| EdlError::Patch("missing operations".into()))?;
    let entry = ops.get_mut(index).ok_or_else(|| EdlError::Patch("index out of bounds".into()))?;
    if parts.len() == 2 {
        let replacement: Operation = serde_json::from_value(value)?;
        let old_id = entry.get("op_id").and_then(Value::as_str);
        if Some(replacement.op_id().0.as_str()) != old_id {
            return Err(EdlError::Patch("cannot change op_id in replace".into()));
        }
        *entry = serde_json::to_value(replacement)?;
    } else {
        let field = parts[2].as_str();
        if field == "op_id" || field == "op" {
            return Err(EdlError::Patch("cannot change op_id or op kind".into()));
        }
        let obj = entry.as_object_mut().ok_or_else(|| EdlError::Patch("operation is not an object".into()))?;
        if !obj.contains_key(field) {
            return Err(EdlError::Patch(format!("unknown field {field}")));
        }
        obj.insert(field.to_owned(), value);
    }
    Ok(())
}

fn apply_one(root: &mut Value, patch: &PatchOp, allowed: &BTreeSet<String>) -> Result<()> {
    match patch {
        PatchOp::Add { path, value } => {
            let parts = check_path(path, true)?;
            if parts.len() == 2 && parts[1] == "-" {
                check_new_operation(value, root)
            } else {
                Err(EdlError::Patch("add is only supported at /operations/-".into()))
            }
        }
        PatchOp::Replace { path, value } => {
            let parts = check_path(path, false)?;
            replace_at(root, &parts, value.clone(), allowed)
        }
        PatchOp::Remove { path } => {
            let parts = check_path(path, false)?;
            let id = op_id_at(root, &parts)?;
            ensure_allowed(id.as_deref(), allowed)?;
            let index = parts[1].parse::<usize>().map_err(|_| EdlError::Patch("bad index".into()))?;
            let ops = root.get_mut("operations").and_then(Value::as_array_mut).ok_or_else(|| EdlError::Patch("missing operations".into()))?;
            if parts.len() == 2 {
                ops.remove(index);
            } else {
                let field = parts[2].as_str();
                let obj = ops.get_mut(index).and_then(Value::as_object_mut).ok_or_else(|| EdlError::Patch("not an object".into()))?;
                obj.remove(field);
            }
            Ok(())
        }
        PatchOp::Move { from, path } => {
            let from_parts = check_path(from, false)?;
            let to_parts = check_path(path, false)?;
            let id = op_id_at(root, &from_parts)?;
            ensure_allowed(id.as_deref(), allowed)?;
            if from_parts.len() != 2 || to_parts.len() != 2 {
                return Err(EdlError::Patch("move is only supported between whole operations".into()));
            }
            let i = from_parts[1].parse::<usize>().map_err(|_| EdlError::Patch("bad from index".into()))?;
            let j = to_parts[1].parse::<usize>().map_err(|_| EdlError::Patch("bad path index".into()))?;
            let ops = root.get_mut("operations").and_then(Value::as_array_mut).ok_or_else(|| EdlError::Patch("missing operations".into()))?;
            if i >= ops.len() || j >= ops.len() {
                return Err(EdlError::Patch("move index out of bounds".into()));
            }
            let item = ops.remove(i);
            ops.insert(j, item);
            Ok(())
        }
    }
}
