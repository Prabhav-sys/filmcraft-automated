<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# 02 — AI-EDL v1 Schema, Compiler & Conflict Resolution

> **Grounding:** [Architecture Audit](../ai/ARCHITECTURE_AUDIT.md) §§3, 4, 9.
> **Naming:** **AI-EDL v1** — an *agent intent* document, deliberately distinct from CMX 3600 EDL in `crates/interchange/src/edl.rs` and from reusable EDL types in `craft-timeline` (`AGENTS.md` rule 9).

## 1. Why the sample EDL must change

The originating blueprint's example used `"start_ms": 4120`, `"track": "v1"`, `"ease": "ease_out_cubic"`. Three repository facts force a revision:

1. **Time:** all edit math is `filmcraft_time::Tick(i64)` at `TICKS_PER_SECOND = 254_016_000_000` (`crates/time/src/lib.rs`); `*_ms` cannot represent 23.976/29.97 frame boundaries or 44.1 kHz sample positions exactly. AI-EDL v1 uses integer `ticks` everywhere; external ms/seconds/timecode are converted once at ingress with `FrameRate::snap`.
2. **Tracks:** `Sequence` uses numeric `TrackId`/`ClipId`/`ItemId` and `CaptionTrack` (`"C1"` alias), not `"v1"`/`"t1"`/`"a2"`. Logical aliases are resolved via `sequence_inspect` and recorded in the compile report.
3. **Interpolation:** `effects.setParam` / `effects.addKeyframe` accept `linear|bezier|autoBezier|continuousBezier|hold|easeIn|easeOut`, not CSS-style `ease_out_cubic`. A documented compatibility map translates `ease_out_cubic → easeOut`, `ease_in_out_cubic → bezier`, `linear → linear`, `hold → hold`; unrecognised values are `E_SCHEMA` errors, never silently defaulted.

Also note `schema_version` in `.fcproj` is an integer `u32` from `craft_fcproj_format::SCHEMA_VERSION` (`crates/format/src/lib.rs:65`), whereas AI-EDL uses semver string `"1.0.0"`. They are separate namespaces; never mix them.

## 2. Canonical JSON shape (normative example)

```json
{
  "kind": "ai-edl",
  "schema_version": "1.0.0",
  "job_id": "job_20261231_001",
  "source_project": { "name": "untitled.fcproj", "sha256": "<hex>", "sequence": 7 },
  "source_media": { "uri": "media/raw.mp4", "duration_ticks": 45722880000000, "fps": "30000/1001" },
  "profile": { "format": "long_educational", "aspect": "16:9", "tone": "authoritative" },
  "operations": [
    { "op_id": "op_001", "op": "delete_range", "track": "V1", "start_ticks": 1047268800000, "end_ticks": 1501440000000, "ripple": true, "reason": "dead_air" },
    { "op_id": "op_002", "op": "zoom_keyframe", "track": "V1", "at_ticks": 3052800000000, "scale": 1.12, "interp": "easeOut" },
    { "op_id": "op_003", "op": "caption_block", "track": "C1", "start_ticks": 0, "end_ticks": 813504000000, "style": "clean_lower_third", "text": "..." },
    { "op_id": "op_004", "op": "audio_gain", "track": "A1", "db": -1.5, "mode": "adjust" },
    { "op_id": "op_005", "op": "audio_duck", "track": "A2", "start_ticks": 0, "end_ticks": 45722880000000, "target_db": -18.0, "fade_ticks": 50800000000 }
  ],
  "qa_policy": { "target_lufs": -14.0, "max_true_peak_dbtp": -1.0, "max_retries": 2, "require_captions": true }
}
```

`duration_ticks` `45_722_880_000_000` = 180 s × 254 016 000 000; `1_047_268_800_000` ≈ 4.12 s shown only for illustration. In production, exact `Tick` values are produced by conversion from measured signals (`find_pauses`, `find_fillers`) or by `FrameRate::snap` on explicit frame boundaries — never typed by hand as decimal seconds.

## 3. JSON Schema (draft 2020-12, `schemas/ai-edl/v1.schema.json`)

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://filmcraft.local/schemas/ai-edl/v1.schema.json",
  "title": "FilmCraft AI-EDL v1",
  "type": "object",
  "additionalProperties": false,
  "required": ["kind", "schema_version", "job_id", "source_project", "profile", "operations", "qa_policy"],
  "properties": {
    "kind": { "const": "ai-edl" },
    "schema_version": { "const": "1.0.0" },
    "job_id": { "type": "string", "pattern": "^[A-Za-z0-9_.-]{1,128}$" },
    "source_project": {
      "type": "object", "additionalProperties": false,
      "required": ["name", "sha256", "sequence"],
      "properties": {
        "name": { "type": "string", "minLength": 1, "maxLength": 512 },
        "sha256": { "type": "string", "pattern": "^[0-9a-f]{64}$" },
        "sequence": { "type": "integer", "minimum": 0 }
      }
    },
    "source_media": {
      "type": "object", "additionalProperties": false,
      "required": ["uri", "duration_ticks", "fps"],
      "properties": {
        "uri": { "type": "string", "minLength": 1, "maxLength": 4096 },
        "duration_ticks": { "type": "integer", "minimum": 0 },
        "fps": { "type": "string", "pattern": "^[0-9]+/[0-9]+$" }
      }
    },
    "profile": {
      "type": "object", "additionalProperties": false,
      "required": ["format", "aspect", "tone"],
      "properties": {
        "format": { "enum": ["short_retention", "long_educational", "podcast_multicam", "doc_cinematic"] },
        "aspect": { "enum": ["16:9", "9:16", "1:1", "4:5", "2.39:1"] },
        "tone": { "enum": ["energetic", "calm", "authoritative", "conversational", "documentary"] }
      }
    },
    "operations": {
      "type": "array", "minItems": 0, "maxItems": 50000,
      "items": { "oneOf": [
        { "$ref": "#/$defs/delete_range" },
        { "$ref": "#/$defs/split" },
        { "$ref": "#/$defs/caption_block" },
        { "$ref": "#/$defs/zoom_keyframe" },
        { "$ref": "#/$defs/audio_gain" },
        { "$ref": "#/$defs/audio_duck" }
      ]}
    },
    "qa_policy": {
      "type": "object", "additionalProperties": false,
      "required": ["target_lufs", "max_retries", "require_captions"],
      "properties": {
        "target_lufs": { "type": "number", "minimum": -30, "maximum": -5 },
        "max_true_peak_dbtp": { "type": "number", "minimum": -6, "maximum": 0 },
        "max_retries": { "type": "integer", "minimum": 0, "maximum": 2 },
        "require_captions": { "type": "boolean" }
      }
    }
  },
  "$defs": {
    "op_common": {
      "type": "object",
      "required": ["op_id", "op", "track"],
      "properties": {
        "op_id": { "type": "string", "pattern": "^op_[0-9]{1,9}$" },
        "reason": { "type": "string", "maxLength": 256 }
      }
    },
    "interp": { "enum": ["linear", "bezier", "autoBezier", "continuousBezier", "hold", "easeIn", "easeOut"] },
    "delete_range": {
      "allOf": [
        { "$ref": "#/$defs/op_common" },
        { "type": "object", "additionalProperties": false,
          "required": ["op_id", "op", "track", "start_ticks", "end_ticks", "ripple"],
          "properties": {
            "op_id": { "type": "string" }, "op": { "const": "delete_range" },
            "track": { "type": "string", "minLength": 1, "maxLength": 64 },
            "start_ticks": { "type": "integer", "minimum": 0 },
            "end_ticks": { "type": "integer", "minimum": 1 },
            "ripple": { "type": "boolean" }, "reason": { "type": "string", "maxLength": 256 }
          }
        }
      ]
    },
    "split": {
      "allOf": [
        { "$ref": "#/$defs/op_common" },
        { "type": "object", "additionalProperties": false,
          "required": ["op_id", "op", "track", "at_ticks"],
          "properties": {
            "op_id": { "type": "string" }, "op": { "const": "split" },
            "track": { "type": "string" }, "at_ticks": { "type": "integer", "minimum": 0 },
            "all_tracks": { "type": "boolean" }, "reason": { "type": "string", "maxLength": 256 }
          }
        }
      ]
    },
    "caption_block": {
      "allOf": [
        { "$ref": "#/$defs/op_common" },
        { "type": "object", "additionalProperties": false,
          "required": ["op_id", "op", "track", "start_ticks", "end_ticks", "text"],
          "properties": {
            "op_id": { "type": "string" }, "op": { "const": "caption_block" },
            "track": { "type": "string" },
            "start_ticks": { "type": "integer", "minimum": 0 },
            "end_ticks": { "type": "integer", "minimum": 1 },
            "text": { "type": "string", "minLength": 1, "maxLength": 2000 },
            "style": { "type": "string", "maxLength": 128 },
            "reason": { "type": "string", "maxLength": 256 }
          }
        }
      ]
    },
    "zoom_keyframe": {
      "allOf": [
        { "$ref": "#/$defs/op_common" },
        { "type": "object", "additionalProperties": false,
          "required": ["op_id", "op", "track", "at_ticks", "scale", "interp"],
          "properties": {
            "op_id": { "type": "string" }, "op": { "const": "zoom_keyframe" },
            "track": { "type": "string" }, "at_ticks": { "type": "integer", "minimum": 0 },
            "scale": { "type": "number", "exclusiveMinimum": 0, "maximum": 8 },
            "interp": { "$ref": "#/$defs/interp" }, "reason": { "type": "string", "maxLength": 256 }
          }
        }
      ]
    },
    "audio_gain": {
      "allOf": [
        { "$ref": "#/$defs/op_common" },
        { "type": "object", "additionalProperties": false,
          "required": ["op_id", "op", "track", "db"],
          "properties": {
            "op_id": { "type": "string" }, "op": { "const": "audio_gain" },
            "track": { "type": "string" }, "db": { "type": "number", "minimum": -60, "maximum": 12 },
            "mode": { "enum": ["set", "adjust", "normalizeMax", "normalizeAll"] },
            "reason": { "type": "string", "maxLength": 256 }
          }
        }
      ]
    },
    "audio_duck": {
      "allOf": [
        { "$ref": "#/$defs/op_common" },
        { "type": "object", "additionalProperties": false,
          "required": ["op_id", "op", "track", "start_ticks", "end_ticks", "target_db"],
          "properties": {
            "op_id": { "type": "string" }, "op": { "const": "audio_duck" },
            "track": { "type": "string" },
            "start_ticks": { "type": "integer", "minimum": 0 },
            "end_ticks": { "type": "integer", "minimum": 1 },
            "target_db": { "type": "number", "minimum": -60, "maximum": 0 },
            "fade_ticks": { "type": "integer", "minimum": 0 },
            "reason": { "type": "string", "maxLength": 256 }
          }
        }
      ]
    }
  }
}
```

**Implementation note:** the Rust crate is the authoritative validator (typed `#[serde(deny_unknown_fields)]` enums + semantic checks). `schemas/ai-edl/v1.schema.json` is published alongside it for external tooling and golden-schema parity tests; adding a `jsonschema` Rust dependency requires a licence check against `standards/licences.md` first (rule 26), so it is not assumed here.

## 4. Operation semantics and exact command mapping

| AI-EDL op | Deterministic semantics | Existing command / API seam | Failure if |
|---|---|---|---|
| `split` | Cut clips intersecting `at_ticks` on the resolved track (or all tracks when `all_tracks`) | `sequence.addEdit {"time":ticks}` / `sequence.addEditAllTracks` / `timeline.razor {"time":ticks,"track":id,"clip":id}` (`commands.rs:3024, 3040, 3945`) | `at_ticks` outside sequence duration; locked track |
| `delete_range` | Split at both ends if needed; `ripple: true` closes gap, `false` leaves gap | `timeline.razor` + `edit.rippleDelete {"clips":[id]}` (2504) or `sequence.lift`/`sequence.extract` (requires in/out marks, 3050/3061) | Overlap with protected range; negative or inverted interval |
| `caption_block` | Insert one `Caption` with exact start/end `Tick`s and style | `captions.add {"track", "text", "time":ticks, "durationSeconds":f64}` (captions.rs:750) + `captions.setTimes` (817) for exact end; `captions.setStyle` | Overlap on the same caption track (`captions/tests.rs:137` asserts overlap rejection); text > 2000 bytes; missing style |
| `zoom_keyframe` | Write an animated `scale` keyframe in media time on the clip under `at_ticks` | `effects.setParam {"clip", "effect":"motion", "param":"scale", "value":scale, "time":media_ticks, "keyframe":true, "interp":...}` (4135) or `effects.addKeyframe` (4483) | `scale` out of `effect_defs()` parameter range; no clip at `at_ticks` |
| `audio_gain` | Apply clip gain to resolved audio clip(s) | `clip.audioGain {"clips":[id], "mode":..., "db":..., "relative":...}` (2951) | `db` outside [-60, 12]; locked/missing track |
| `audio_duck` | Compute voice-activity envelope via `audio_dsp::ducking::{envelope_db, activity, duck_keyframes}`; quantise to ticks; write mixer gain keyframes | `mixer.setKeyframe {"strip":"A2", "lane":"volume", "keys":[[ticks,db],...]}` (`mixer.rs:1592, 1016`) | Envelope > `MAX_SET_KEYS` per call (batch in chunks); non-finite dB |

**Two-stage compile:** `ai-bridge::compile` resolves logical tracks (`"V1"`, `"A1"`, `"C1"`, numeric ids) against `sequence_inspect`, maps each op to a `CommandStep { id: &'static str, params: Value }`, and sorts by dependency phase:

1. **Structural** (`split`, `delete_range`) — earliest, because they change timeline positions and clip ids.
2. **Position-dependent** (`zoom_keyframe`, `caption_block`, `audio_gain`) — resolved against *post-structural* clip ids and positions.
3. **Mix** (`audio_duck`) — last, against the final voice track.

This ordering is why an LLM must not emit clip ids from the pre-edit sequence: the bridge re-resolves ids after phase 1 (or rejects `E_STALE_PROJECT`).

## 5. Rounding, tick conversion and bounds

| Conversion | Rule |
|---|---|
| External `seconds`/`ms` → `Tick` | `FrameRate::snap(Tick::from_seconds_f64(x))` at ingress; record original value and snapped `Tick` in `ApplyReport`. Never round-trip ticks → ms → ticks. |
| `Tick` → frame boundary | `FrameRate::snap(tick)` for edit points; `snap_nearest` only when explicitly requested by an ingress option (matches `sequence.addEdit`, `commands.rs:3026`). |
| Caption duration | At least one frame (`rate.frame_duration()`), matching `captions.add` (`captions.rs:762`). |
| Duck envelope seconds → ticks | `Tick::from_seconds_f64` then `FrameRate::snap`; enforce monotonic non-decreasing keys before `mixer.setKeyframe`. |
| Bounds | `0 <= start_ticks < end_ticks <= sequence.duration` and `end_ticks - start_ticks <= Tick::MAX`; `Sequence::check_bounds()` enforces hostile-value safety (`sequence.rs:375`). |

## 6. Conflict resolution (deterministic, documented)

| Conflict | Policy |
|---|---|
| Two `delete_range` ops overlap | `E_COLLISION` reject (never auto-merge silently); bounded repair may emit a single union range |
| `caption_block` overlaps an existing caption on the same track | `E_COLLISION` reject; `ai-qa` may propose a quantized boundary shift via RFC 6902 patch |
| Two `zoom_keyframe` ops at the same `(clip, media_ticks, param)` | Keep the later `op_id` in canonical order only if `merge: "last_wins"` policy is explicitly set; default `E_COLLISION` |
| `delete_range` intersects a `zoom_keyframe` or `caption_block` | Structural phase executes first; position-dependent ops are re-anchored to sequence ticks and re-validated; if the anchor clip no longer exists → `E_BOUNDS` |
| `audio_duck` ranges overlap | Union of voice-activity regions, then `ducking::duck_keyframes` (single envelope) |
| Unknown track alias | `E_BOUNDS` (alias table must resolve against `sequence_inspect`) |
| Locked track targeted | `E_POLICY` reject; never unlock on behalf of an LLM |

## 7. Failure taxonomy and repair budget

| Code | Meaning | Validator action | LLM repair? |
|---|---|---|---|
| `E_SCHEMA` | Malformed JSON, unknown field, bad enum/interp, wrong type | Reject immediately | Yes — 1× |
| `E_BOUNDS` | Negative, non-finite, out-of-duration ticks; unresolved track alias | Reject immediately | Yes — 1× |
| `E_COLLISION` | Overlapping non-blend ranges or duplicate keyframes | Reject / snap only if explicit policy allows | Yes — 1× |
| `E_ASSET_MISSING` | Unresolved B-roll URI, caption style, font path | Quarantine job | No — fetch/fix asset by deterministic pipeline or human |
| `E_CORE_MUTATION` | Op attempts to write a forbidden path or core crate | Hard fail PR / CI | No — never retried |
| `E_POLICY` | Locked track, brand-safety, unlicensed asset, unapproved publish | Reject / route to human | Only after human policy change |
| `E_STALE_PROJECT` | `source_project.sha256` differs from current session | Reject apply; re-run dry-run | No — re-generate from fresh signals |
| `E_QA` | Post-render QA assertion failed | Route to `ai-qa` bounded repair | Yes — max 2 patches (document 07) |

Every error carries `{code, op_id?, path, message, repairable, retry_budget_remaining}`; no error is swallowed. Failed top-level commands appear in `Session::log` and `events.list` automatically.

## 8. Canonical serializer, diff tool and compatibility

- **Canonical form:** UTF-8 JSON, no insignificant whitespace, object keys sorted lexicographically, `operations` sorted by canonical key `(track, start_ticks, op_kind, op_id)`, numbers serialised without exponent where integral, `sha256` lowercase hex. Canonical digest = `sha256(canonical_bytes)`.
- **Diff:** `ai_edl::diff(before: &AiEdlV1, after: &AiEdlV1) -> Result<Rfc6902Patch>` produces minimal RFC 6902 operations (`add`, `remove`, `replace`, `move`) affecting only changed `op_id`s and never `kind` or `schema_version`. Repair patches produced by the LLM are parsed into the same typed patch enum and re-validated by applying to a clone before execution.
- **Golden fixtures:** `crates/ai-edl/tests/it/golden/` holds valid EDLs, invalid EDLs with expected `E_*` codes, canonical-byte goldens and round-trip cases. Assertions check invariants (canonical idempotence, error code, round-trip equality, `Sequence::check()` relation), not arbitrary chosen byte strings (`AGENTS.md` rules 27–28).
- **Backward compatibility:** `schema_version` is semver. `1.x.y` adds optional fields only; `2.0.0` requires a migration module with golden tests. Unknown `schema_version` is `E_SCHEMA` — never coerced. `.fcproj` files never contain AI-EDL, so no project migration is required.
