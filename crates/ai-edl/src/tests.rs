//! Unit tests for the AI-EDL v1 contract.

use std::collections::BTreeSet;

use serde_json::json;

use crate::canonical::{apply_repair_patch, canonical_json};
use crate::diff::{apply_diff, contract_intact, diff};
use crate::error::EdlCode;
use crate::validate::{parse_and_validate, validate};

fn base_value() -> serde_json::Value {
    json!({
        "kind": "ai-edl",
        "schema_version": "1.0.0",
        "job_id": "job_20261231_001",
        "source_project": {
            "name": "fixture.fcproj",
            "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "sequence": 7
        },
        "source_media": {
            "uri": "media/raw.mp4",
            "duration_ticks": 45722880000000_i64,
            "fps": "30000/1001"
        },
        "profile": { "format": "long_educational", "aspect": "16:9", "tone": "authoritative" },
        "operations": [
            {
                "op_id": "op_001", "op": "delete_range", "track": "V1",
                "start_ticks": 1016064000000_i64, "end_ticks": 1496154240000_i64,
                "ripple": true, "reason": "dead_air"
            },
            {
                "op_id": "op_002", "op": "caption_block", "track": "C1",
                "start_ticks": 0, "end_ticks": 812851200000_i64,
                "text": "Fixture caption", "style": "clean_lower_third"
            }
        ],
        "qa_policy": { "target_lufs": -14.0, "max_retries": 2, "require_captions": true }
    })
}

fn assert_code(v: serde_json::Value, expected: EdlCode) {
    let s = serde_json::to_string(&v).unwrap();
    let err = parse_and_validate(&s).expect_err("expected validation failure");
    assert_eq!(err.code(), expected, "issues: {:?}", err.issues());
}

#[test]
fn valid_document_roundtrips_and_is_canonical() {
    let edl = parse_and_validate(&base_value().to_string()).unwrap();
    assert!(validate(&edl).is_empty());
    let c1 = canonical_json(&edl).unwrap();
    let c2 = canonical_json(&parse_and_validate(&c1).unwrap()).unwrap();
    assert_eq!(c1, c2, "canonical form must be idempotent");
    assert!(!c1.contains(" \"kind\""), "canonical JSON must be compact");
    assert!(c1.find("\"kind\"").unwrap() < c1.find("\"qa_policy\"").unwrap(), "keys sorted");
}

#[test]
fn rejects_wrong_kind_or_schema_version() {
    let mut v = base_value();
    v["kind"] = json!("cmx3600");
    assert_code(v, EdlCode::ESchema);

    let mut v = base_value();
    v["schema_version"] = json!("2.0.0");
    assert_code(v, EdlCode::ESchema);
}

#[test]
fn rejects_ms_timestamps_and_unknown_fields() {
    let mut v = base_value();
    v["operations"][0]["start_ms"] = json!(4120);
    assert_code(v, EdlCode::ESchema);

    let mut v = base_value();
    v["operations"][0]["start_ticks"] = json!(10.5);
    assert_code(v, EdlCode::ESchema);

    let mut v = base_value();
    v["extra"] = json!(true);
    assert_code(v, EdlCode::ESchema);
}

#[test]
fn rejects_negative_and_out_of_bounds_ticks() {
    let mut v = base_value();
    v["operations"][0]["start_ticks"] = json!(-1_i64);
    assert_code(v, EdlCode::EBounds);

    let mut v = base_value();
    v["operations"][0]["end_ticks"] = json!(1016064000000_i64);
    assert_code(v, EdlCode::EBounds);

    let mut v = base_value();
    v["operations"][0]["end_ticks"] = json!(50000000000000_i64);
    assert_code(v, EdlCode::EBounds);
}

#[test]
fn rejects_schema_mismatches_in_ops_and_policy() {
    let mut v = base_value();
    v["operations"].as_array_mut().unwrap().push(json!({
        "op_id": "op_003", "op": "zoom_keyframe", "track": "V1",
        "at_ticks": 3048192000000_i64, "scale": 1.12, "interp": "ease_out_cubic"
    }));
    assert_code(v, EdlCode::ESchema);

    let mut v = base_value();
    v["operations"].as_array_mut().unwrap().push(json!({
        "op_id": "op_003", "op": "zoom_keyframe", "track": "V1",
        "at_ticks": 3048192000000_i64, "scale": 9.0, "interp": "easeOut"
    }));
    assert_code(v, EdlCode::EBounds);

    let mut v = base_value();
    v["qa_policy"]["max_retries"] = json!(3);
    assert_code(v, EdlCode::ESchema);

    let mut v = base_value();
    v["operations"][0]["op_id"] = json!("bad_id");
    assert_code(v, EdlCode::ESchema);
}

#[test]
fn rejects_collisions() {
    let mut v = base_value();
    v["operations"].as_array_mut().unwrap().push(json!({
        "op_id": "op_003", "op": "caption_block", "track": "C1",
        "start_ticks": 400000000000_i64, "end_ticks": 700000000000_i64, "text": "Overlap"
    }));
    assert_code(v, EdlCode::ECollision);

    let mut v = base_value();
    v["operations"].as_array_mut().unwrap().push(json!({
        "op_id": "op_001", "op": "split", "track": "V1", "at_ticks": 1000000
    }));
    assert_code(v, EdlCode::ECollision);
}

#[test]
fn rejects_forbidden_paths_and_path_like_tracks() {
    let mut v = base_value();
    v["source_media"]["uri"] = json!("../../crates/engine/src/lib.rs");
    assert_code(v, EdlCode::ECoreMutation);

    let mut v = base_value();
    v["operations"][0]["track"] = json!("../Cargo.toml");
    assert_code(v, EdlCode::EBounds);
}

#[test]
fn repair_patch_guards_protect_contract_and_passing_ops() {
    let doc = parse_and_validate(&base_value().to_string()).unwrap();
    let allowed = BTreeSet::from(["op_002".to_owned()]);

    let bad_version = vec![crate::PatchOp::Replace {
        path: "/qa_policy/max_retries".into(),
        value: json!(1),
    }];
    assert!(apply_repair_patch(&doc, &bad_version, &allowed, 8).is_err());

    let touching_passing_op = vec![crate::PatchOp::Replace {
        path: "/operations/0".into(),
        value: serde_json::to_value(&doc.operations[0]).unwrap(),
    }];
    // Even a no-op replace of a non-allow-listed op is refused.
    assert!(apply_repair_patch(&doc, &touching_passing_op, &allowed, 8).is_err());

    let valid = vec![crate::PatchOp::Replace {
        path: "/operations/1/end_ticks".into(),
        value: json!(900000000000_i64),
    }];
    let patched = apply_repair_patch(&doc, &valid, &allowed, 8).unwrap();
    assert!(contract_intact(&doc, &patched));
    assert_eq!(patched.operations[1].span(), Some((crate::Tick(0), crate::Tick(900000000000))));
}

#[test]
fn diff_reproduces_after_document() {
    let before = parse_and_validate(&base_value().to_string()).unwrap();
    let mut v = base_value();
    v["operations"].as_array_mut().unwrap().push(json!({
        "op_id": "op_003", "op": "audio_gain", "track": "A1", "db": -1.5, "mode": "adjust"
    }));
    let after = parse_and_validate(&v.to_string()).unwrap();
    let patches = diff(&before, &after).unwrap();
    assert_eq!(patches.len(), 1, "only the added op should be patched");
    let rebuilt = apply_diff(&before, &after).unwrap();
    assert_eq!(rebuilt, after);
}
