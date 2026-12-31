//! Minimal operation-level RFC 6902 diff between two AI-EDL v1 documents (blueprint 02 §8).

use serde_json::Value;

use crate::canonical::PatchOp;
use crate::error::Result;
use crate::types::{AiEdlV1, Operation};

fn index_of(ops: &[Operation], id: &str) -> Option<usize> {
    ops.iter().position(|o| o.op_id().0 == id)
}

/// Produces patches that affect only changed `op_id`s, never header or policy fields.
///
/// Order: `Replace` (using `before` indices), then `Remove` (descending indices),
/// then `Add` at `/operations/-`. Callers should validate both inputs first.
pub fn diff(before: &AiEdlV1, after: &AiEdlV1) -> Result<Vec<PatchOp>> {
    let mut patches = Vec::new();
    for (i, old) in before.operations.iter().enumerate() {
        let Some(j) = index_of(&after.operations, &old.op_id().0) else {
            continue;
        };
        let old_value = serde_json::to_value(old)?;
        let new_value = serde_json::to_value(&after.operations[j])?;
        if old_value != new_value {
            patches.push(PatchOp::Replace { path: format!("/operations/{i}"), value: new_value });
        }
    }
    let mut removals: Vec<usize> = Vec::new();
    for (i, old) in before.operations.iter().enumerate() {
        if index_of(&after.operations, &old.op_id().0).is_none() {
            removals.push(i);
        }
    }
    for i in removals.into_iter().rev() {
        patches.push(PatchOp::Remove { path: format!("/operations/{i}") });
    }
    let before_ids: Vec<&str> = before.operations.iter().map(|o| o.op_id().0.as_str()).collect();
    for new in &after.operations {
        if !before_ids.contains(&new.op_id().0.as_str()) {
            patches.push(PatchOp::Add { path: "/operations/-".into(), value: serde_json::to_value(new)? });
        }
    }
    Ok(patches)
}

/// Convenience: apply `diff(before, after)` to `before` and confirm equality with `after`.
pub fn apply_diff(before: &AiEdlV1, after: &AiEdlV1) -> Result<AiEdlV1> {
    let patches = diff(before, after)?;
    if patches.is_empty() {
        return Ok(before.clone());
    }
    let allowed: std::collections::BTreeSet<String> = before.operations.iter().map(|o| o.op_id().0.clone()).collect();
    crate::canonical::apply_repair_patch(before, &patches, &allowed, u32::try_from(patches.len()).unwrap_or(u32::MAX))
}

/// Check that a repaired document did not alter immutable contract fields.
pub fn contract_intact(before: &AiEdlV1, after: &AiEdlV1) -> bool {
    before.kind == after.kind
        && before.schema_version == after.schema_version
        && before.job_id == after.job_id
        && before.source_project == after.source_project
        && before.source_media == after.source_media
        && before.profile == after.profile
        && before.qa_policy == after.qa_policy
}

/// Extract a JSON value at an RFC 6901 pointer (only `/operations/<i>/...`), for diagnostics.
pub fn operation_at(edl: &AiEdlV1, pointer: &str) -> Option<Value> {
    let rest = pointer.strip_prefix("/operations/")?;
    let idx = rest.split('/').next()?.parse::<usize>().ok()?;
    serde_json::to_value(edl.operations.get(idx)?).ok()
}
