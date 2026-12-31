//! Semantic validator for AI-EDL v1 (blueprint 02 §5–§7).
//!
//! Strict, total and panic-free: collects every [`ValidationIssue`] instead of
//! short-circuiting on the first defect, so bounded repair has full context.

use std::collections::{BTreeMap, BTreeSet};

use filmcraft_project::bounded_time_range;
use filmcraft_time::Tick;

use crate::error::{EdlCode, ValidationIssue};
use crate::types::{AiEdlV1, Operation, QaPolicy, SourceMedia, SourceProject};

/// Validate a deserialised document. An empty result means valid.
pub fn validate(edl: &AiEdlV1) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    validate_header(edl, &mut issues);
    validate_qa_policy(&edl.qa_policy, &mut issues);
    if let Some(media) = &edl.source_media {
        validate_source_media(media, &mut issues);
    }
    validate_operations(edl, &mut issues);
    issues
}

/// Parse and validate canonical JSON bytes in one step.
pub fn parse_and_validate(json: &str) -> crate::error::Result<AiEdlV1> {
    let edl: AiEdlV1 = serde_json::from_str(json)?;
    let issues = validate(&edl);
    if issues.is_empty() {
        Ok(edl)
    } else {
        Err(crate::error::EdlError::Validation(issues))
    }
}

fn push(issues: &mut Vec<ValidationIssue>, code: EdlCode, path: &str, op_id: Option<&str>, message: &str) {
    issues.push(ValidationIssue::new(code, path, op_id.map(str::to_owned), message));
}

fn forbidden_path_hit(s: &str) -> bool {
    const FORBIDDEN: [&str; 7] = ["..", ".git/", "crates/", "Cargo.toml", ".github/workflows/", "AGENTS.md", "LICENSE-"];
    FORBIDDEN.iter().any(|needle| s.contains(needle))
}

fn valid_job_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

fn valid_fps(s: &str) -> bool {
    let Some((num, den)) = s.split_once('/') else { return false };
    num.parse::<u32>().is_ok_and(|n| n > 0) && den.parse::<u32>().is_ok_and(|d| d > 0)
}

fn validate_header(edl: &AiEdlV1, issues: &mut Vec<ValidationIssue>) {
    if !valid_job_id(&edl.job_id) {
        push(issues, EdlCode::ESchema, "/job_id", None, "must match ^[A-Za-z0-9_.-]{1,128}$");
    }
    validate_source_project(&edl.source_project, issues);
    if edl.operations.len() > 50_000 {
        push(issues, EdlCode::ESchema, "/operations", None, "at most 50000 operations");
    }
}

fn validate_source_project(p: &SourceProject, issues: &mut Vec<ValidationIssue>) {
    if p.name.is_empty() || p.name.len() > 512 {
        push(issues, EdlCode::ESchema, "/source_project/name", None, "length must be 1..=512");
    }
    if forbidden_path_hit(&p.name) {
        push(issues, EdlCode::ECoreMutation, "/source_project/name", None, "forbidden path or core file reference");
    }
    if !p.sha256.is_valid() {
        push(issues, EdlCode::ESchema, "/source_project/sha256", None, "must be 64 lowercase hex digits");
    }
}

fn validate_source_media(m: &SourceMedia, issues: &mut Vec<ValidationIssue>) {
    if m.uri.is_empty() || m.uri.len() > 4096 {
        push(issues, EdlCode::ESchema, "/source_media/uri", None, "length must be 1..=4096");
    }
    if forbidden_path_hit(&m.uri) {
        push(issues, EdlCode::ECoreMutation, "/source_media/uri", None, "forbidden path or core file reference");
    }
    if !valid_fps(&m.fps) {
        push(issues, EdlCode::ESchema, "/source_media/fps", None, "must be positive num/den");
    }
    check_tick(m.duration_ticks, "/source_media/duration_ticks", None, None, issues);
}

fn finite_in(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

fn check_f64(v: f64, path: &str, lo: f64, hi: f64, exclusive_lo: bool, issues: &mut Vec<ValidationIssue>) {
    let ok = if exclusive_lo {
        v.is_finite() && v > lo && v <= hi
    } else {
        finite_in(v, lo, hi)
    };
    if !ok {
        push(issues, EdlCode::ESchema, path, None, "value out of allowed finite range");
    }
}

fn validate_qa_policy(p: &QaPolicy, issues: &mut Vec<ValidationIssue>) {
    check_f64(p.target_lufs, "/qa_policy/target_lufs", -30.0, -5.0, false, issues);
    if let Some(tp) = p.max_true_peak_dbtp {
        check_f64(tp, "/qa_policy/max_true_peak_dbtp", -6.0, 0.0, false, issues);
    }
    if p.max_retries > 2 {
        push(issues, EdlCode::ESchema, "/qa_policy/max_retries", None, "must be 0..=2");
    }
    check_f64(p.lufs_tolerance, "/qa_policy/lufs_tolerance", 0.0, 6.0, true, issues);
    if !(1..=32).contains(&p.max_patch_ops) {
        push(issues, EdlCode::ESchema, "/qa_policy/max_patch_ops", None, "must be 1..=32");
    }
    check_f64(p.caption_coverage_min_ratio, "/qa_policy/caption_coverage_min_ratio", 0.0, 1.0, false, issues);
    if !(1..=60).contains(&p.sample_frames_per_minute) {
        push(issues, EdlCode::ESchema, "/qa_policy/sample_frames_per_minute", None, "must be 1..=60");
    }
    check_f64(p.black_luma_relation_min, "/qa_policy/black_luma_relation_min", 0.0, 1.0, true, issues);
    check_f64(p.frozen_audio_variance_min, "/qa_policy/frozen_audio_variance_min", 0.0, f64::MAX, true, issues);
    check_f64(p.duck_headroom_db, "/qa_policy/duck_headroom_db", 0.0, 40.0, false, issues);
}

fn check_tick(t: Tick, path: &str, op_id: Option<&str>, bound: Option<Tick>, issues: &mut Vec<ValidationIssue>) {
    if t < Tick::ZERO || t > Tick::MAX {
        push(issues, EdlCode::EBounds, path, op_id, "tick must be within 0..=Tick::MAX");
    } else if let Some(b) = bound
        && t > b
    {
        push(issues, EdlCode::EBounds, path, op_id, "tick exceeds source duration");
    }
}

fn check_range(start: Tick, end: Tick, path: &str, op_id: &str, bound: Option<Tick>, issues: &mut Vec<ValidationIssue>) {
    check_tick(start, path, Some(op_id), bound, issues);
    check_tick(end, path, Some(op_id), bound, issues);
    if start < Tick::ZERO || end <= start || !bounded_time_range(start, Tick(end.0 - start.0)) {
        push(issues, EdlCode::EBounds, path, Some(op_id), "range must be non-negative with end_ticks > start_ticks");
    }
}

fn check_common(op: &Operation, bound: Option<Tick>, issues: &mut Vec<ValidationIssue>) {
    let op_id = op.op_id();
    let path = "/operations";
    if !op_id.is_valid() {
        push(issues, EdlCode::ESchema, "/operations/op_id", Some(&op_id.0), "must match ^op_[0-9]{1,9}$");
    }
    if !op.track().is_valid() {
        push(issues, EdlCode::EBounds, "/operations/track", Some(&op_id.0), "invalid or path-like track alias");
    }
    if op.reason().is_some_and(|r| r.len() > 256) {
        push(issues, EdlCode::ESchema, "/operations/reason", Some(&op_id.0), "reason exceeds 256 bytes");
    }
    if let Some((start, end)) = op.span() {
        if start == end {
            check_tick(start, path, Some(&op_id.0), bound, issues);
        } else {
            check_range(start, end, path, &op_id.0, bound, issues);
        }
    }
}

fn validate_single_op(op: &Operation, bound: Option<Tick>, issues: &mut Vec<ValidationIssue>) {
    check_common(op, bound, issues);
    let id = op.op_id().0.as_str();
    match op {
        Operation::CaptionBlock(o) => {
            if o.text.is_empty() || o.text.len() > 2000 {
                push(issues, EdlCode::ESchema, "/operations/text", Some(id), "text must be 1..=2000 bytes");
            }
            if o.style.as_ref().is_some_and(|s| s.len() > 128) {
                push(issues, EdlCode::ESchema, "/operations/style", Some(id), "style exceeds 128 bytes");
            }
        }
        Operation::ZoomKeyframe(o) => {
            if !finite_in(o.scale, 0.0, 8.0) || o.scale <= 0.0 {
                push(issues, EdlCode::EBounds, "/operations/scale", Some(id), "scale must be finite in (0, 8]");
            }
        }
        Operation::AudioGain(o) => {
            if !finite_in(o.db, -60.0, 12.0) {
                push(issues, EdlCode::EBounds, "/operations/db", Some(id), "db must be finite in [-60, 12]");
            }
        }
        Operation::AudioDuck(o) => {
            if !finite_in(o.target_db, -60.0, 0.0) {
                push(issues, EdlCode::EBounds, "/operations/target_db", Some(id), "target_db must be finite in [-60, 0]");
            }
            if let Some(fade) = o.fade_ticks {
                check_tick(fade, "/operations/fade_ticks", Some(id), None, issues);
                if fade.0 > 0 && o.end_ticks.0.saturating_sub(o.start_ticks.0) < fade.0 {
                    push(issues, EdlCode::EBounds, "/operations/fade_ticks", Some(id), "fade exceeds duck range");
                }
            }
        }
        Operation::DeleteRange(_) | Operation::Split(_) => {}
    }
}

fn validate_operations(edl: &AiEdlV1, issues: &mut Vec<ValidationIssue>) {
    let bound = edl.duration_bound();
    for op in &edl.operations {
        validate_single_op(op, bound, issues);
    }
    check_op_collisions(edl, issues);
}

/// Key for collision grouping: `(track, op_kind)`.
fn group_key(op: &Operation) -> (String, &'static str) {
    (op.track().0.clone(), op.kind_name())
}

fn ranges_overlap(a: (Tick, Tick), b: (Tick, Tick)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

fn check_group(ops: &[&Operation], kind: &'static str, issues: &mut Vec<ValidationIssue>) {
    let is_range = matches!(kind, "delete_range" | "caption_block");
    let is_point = matches!(kind, "split" | "zoom_keyframe");
    for (i, a) in ops.iter().enumerate() {
        for b in &ops[i + 1..] {
            let Some((sa, ea)) = a.span() else { continue };
            let Some((sb, eb)) = b.span() else { continue };
            let collision = if is_range {
                ranges_overlap((sa, ea), (sb, eb))
            } else if is_point {
                sa == sb
            } else {
                false
            };
            if collision {
                let id = a.op_id().0.clone();
                push(
                    issues,
                    EdlCode::ECollision,
                    "/operations",
                    Some(&id),
                    "overlapping or duplicate operation on the same track",
                );
            }
        }
    }
}

fn check_op_collisions(edl: &AiEdlV1, issues: &mut Vec<ValidationIssue>) {
    let mut seen_ids = BTreeSet::new();
    for op in &edl.operations {
        if !seen_ids.insert(op.op_id().0.as_str()) {
            push(issues, EdlCode::ECollision, "/operations/op_id", Some(&op.op_id().0), "duplicate op_id");
        }
    }
    let mut groups: BTreeMap<(String, &'static str), Vec<&Operation>> = BTreeMap::new();
    for op in &edl.operations {
        groups.entry(group_key(op)).or_default().push(op);
    }
    for ((_, kind), ops) in groups {
        check_group(&ops, kind, issues);
    }
}
