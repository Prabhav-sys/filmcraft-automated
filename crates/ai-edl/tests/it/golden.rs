//! Golden fixture suite: valid canonical documents and invalid code expectations.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use filmcraft_ai_edl::{EdlCode, canonical_json, parse_and_validate};

fn golden_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/golden")
}

#[test]
fn valid_canonical_goldens_match_byte_for_byte() {
    let dir = golden_dir();
    let mut count = 0;
    for entry in fs::read_dir(&dir).expect("golden dir") {
        let path = entry.expect("entry").path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if !name.starts_with("valid_") || !name.ends_with(".canonical.json") {
            continue;
        }
        let raw = fs::read_to_string(&path).expect("read golden");
        let edl = parse_and_validate(&raw).unwrap_or_else(|e| panic!("{name} should be valid: {e}"));
        let canonical = canonical_json(&edl).expect("canonical");
        assert_eq!(canonical, raw.trim_end(), "{name} canonical bytes changed");
        count += 1;
    }
    assert!(count >= 2, "expected at least two valid golden fixtures");
}

#[test]
fn invalid_goldens_report_expected_codes() {
    let dir = golden_dir();
    let expected_raw = fs::read_to_string(dir.join("expected_codes.json")).expect("expected_codes.json");
    let expected: BTreeMap<String, String> = serde_json::from_str(&expected_raw).expect("expected map");
    assert!(!expected.is_empty(), "expected_codes.json must not be empty");
    for (name, code) in &expected {
        let raw = fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let err = parse_and_validate(&raw).unwrap_err();
        assert_eq!(err.code().to_string(), *code, "{name}: issues {:?}", err.issues());
        assert!(!err.issues().is_empty(), "{name}: no structured issues");
    }
}

#[test]
fn hostile_inputs_return_errors_without_panicking() {
    let inputs = [
        "",
        "{",
        "null",
        "[]",
        "{\"kind\":\"ai-edl\"}",
        "{\"operations\":[{\"op\":\"delete_range\",\"start_ticks\":1e999}]}",
    ];
    for input in inputs {
        assert!(parse_and_validate(input).is_err(), "input must be rejected: {input}");
    }
    assert_eq!(EdlCode::ESchema.retry_budget(), 1);
    assert_eq!(EdlCode::EQa.retry_budget(), 2);
    assert_eq!(EdlCode::ECoreMutation.retry_budget(), 0);
}
