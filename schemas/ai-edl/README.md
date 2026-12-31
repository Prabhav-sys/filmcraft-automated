<!-- Apache-2.0 §4(b) notice: new files created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# AI-EDL v1 schema and golden fixtures (Phase 2, partial)

- `v1.schema.json` — JSON Schema draft 2020-12 for `kind: "ai-edl"`, `schema_version: "1.0.0"`.
  Extracted verbatim from [`docs/blueprint/02-edl-schema-and-compiler-spec.md`](../../docs/blueprint/02-edl-schema-and-compiler-spec.md) §3.
- `fixtures/valid/` — documents that must be accepted.
- `fixtures/invalid/` — documents that must be rejected, one rule broken per file (see the table below).

## What this is not

The Rust crate `crates/ai-edl` (the authoritative validator with canonical serializer, RFC 6902 diff and
semantic checks) is **not** implemented yet. Phase 0 must be green on a machine with the toolchain
before a code PR opens (`docs/blueprint/00` §5, `docs/ai/BASELINE.md`). Nothing here is wired into
`Session::execute`, the workspace `Cargo.toml`, or `xtask layers`.

## Checking the fixtures

Any JSON Schema 2020-12 validator will do. The check used for this commit:

1. The schema itself passes the 2020-12 meta-schema.
2. Every file in `fixtures/valid/` validates with no errors.
3. Every file in `fixtures/invalid/` fails, and the failing keyword is the one named in its file name:

| Fixture | Rule broken | Keyword that fires |
|---|---|---|
| `01_schema_version_2` | unknown schema version | `const` |
| `02_unknown_top_field` | field not in the schema | `additionalProperties` |
| `03_unknown_op_kind` | op not in the six-op vocabulary | `const` (on `op`) |
| `04_negative_start_ticks` | negative tick | `minimum` |
| `05_zero_end_ticks` | `end_ticks` must be ≥ 1 | `minimum` |
| `06_zoom_scale_zero` | scale must be > 0 | `exclusiveMinimum` |
| `07_zoom_scale_over_8` | scale ≤ 8 | `maximum` |
| `08_gain_out_of_range` | `db` ≤ 12 | `maximum` |
| `09_max_retries_3` | repair budget capped at 2 | `maximum` |
| `10_fps_not_rational` | fps must be `n/d` | `pattern` |
| `11_sha256_uppercase` | lowercase hex only | `pattern` |
| `12_css_interp_name` | `ease_out_cubic` is not a canonical interp | `enum` |
| `13_empty_caption_text` | caption text ≥ 1 char | `minLength` |
| `14_bad_op_id_format` | `op_id` must match `op_<digits>` | `pattern` |
| `15_missing_qa_policy` | required top-level key | `required` |
| `16_bad_aspect` | aspect enum | `enum` |
| `17_duck_target_positive` | duck target ≤ 0 dB | `maximum` |
| `18_float_ticks` | ticks are integers, never floats | `type` |

## Ingress note

The spec maps CSS-style interpolation names (`ease_out_cubic → easeOut`, `ease_in_out_cubic → bezier`,
`linear → linear`, `hold → hold`) **before** validation. The schema only accepts the canonical enum,
so fixture `12` is rejected on purpose. The translation table belongs to the Rust ingress code, which
is not written yet.

## Not covered by the schema

Semantic checks run after schema validation and are not testable here: bounds against
`sequence.duration`, overlap (`E_COLLISION`), locked tracks (`E_POLICY`), canonical ordering and digest,
and the `E_STALE_PROJECT` source hash match.
