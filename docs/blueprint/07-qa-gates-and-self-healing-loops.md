<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# 07 — Automated QA Gates, Visual/Audio Diff & Bounded Self-Healing

> **Grounding:** [Architecture Audit](../ai/ARCHITECTURE_AUDIT.md) §§5, 6; [02 EDL](02-edl-schema-and-compiler-spec.md) §7; [03 Pre-Pass](03-audio-intelligence-and-prepass.md) §5; `crates/audio-dsp/src/loudness.rs`, `crates/automation/src/server.rs`, `crates/golden/tests/golden.rs`.

## 1. Principle: detect, bound, escalate — never swallow

`crates/ai-qa` evaluates the **applied sequence** and the **rendered artifact** against declarative checks derived from `qa_policy` and the preset. It emits `QA_REPORT.json` with typed pass/fail/warning entries. Any failed check either enters a **bounded repair** (max 2 RFC 6902 patches, per `qa_policy.max_retries`, capped at 2) or routes to `needs_human_review`. There is no silent-failure fallback and no export of a known-corrupted MP4 (`AGENTS.md` rule 15: never present unsupported, partial or placeholder behaviour as success).

```mermaid
flowchart TB
  A["Applied Sequence + render.mp4 + Signals"] --> B["qa::evaluate (all checks)"]
  B --> C{"failures?"}
  C -->|none| D["QA_REPORT: pass → ReadyForApproval"]
  C -->|"repairable & retries < 2"| E["ai-planner: Prompt C\nminimal RFC 6902 patch"]
  E --> F["ai-edl::validate(patched) + ai-bridge::dry_run"]
  F -->|invalid| G["needs_human_review"]
  F -->|valid| H["Apply patch (one undo step) + re-render"]
  H --> B
  C -->|"unrepairable or retries exhausted"| G
```

## 2. Defect taxonomy & assertions

| Check ID | Defect | Deterministic assertion | Source / anchor | Repairable? |
|---|---|---|---|---|
| `Q_SCHEMA` | Invalid AI-EDL reaching bridge | `ai_edl::validate` returns `Ok` | document 02 §3/§7 | Yes (1×) |
| `Q_BOUNDS` | Negative or out-of-duration `Tick` | All `TimeRange`s within `[0, duration]`, `start < end` | `Sequence::check_bounds` (`sequence.rs:375`) | Yes (1×) |
| `Q_OVERLAP` | Overlapping clips / captions on one track | `Sequence::check()` passes on all tracks + caption tracks | `sequence.rs:362`, `Track::check` | Yes (1×) |
| `Q_CAPTION_MISSING` | `require_captions` true but no caption covers speech regions | Each speech interval from `Signals` intersects a `Caption` span; no caption longer than `CaptionRules` max | `filmcraft_edit::transcript::caption_blocks`, `captions.list` | Yes (≤2) |
| `Q_CAPTION_CLIPPED` | Caption cut off by sequence end or frame edge | `caption.end_ticks <= duration` and `start >= 0`; text fits style bounds | `captions.add` / `captions.setTimes` (`captions.rs:817`) | Yes (≤2) |
| `Q_BLACK_FRAME` | Unexpected black frame inside a video segment | Sampled `render_frame` PNGs have luma above a non-black relation threshold over sampled interior frames (excluding intentional black gaps/transitions) | `render_frame` (`automation/src/server.rs:456`), `crates/scopes` | No → human |
| `Q_FROZEN_AUDIO` | Identical PCM blocks over speech window | Consecutive decoded windows of voice track have non-zero variance while `Signals` reports speech | `MediaSource::audio`, `filmcraft_audio_dsp` | No → human |
| `Q_LOUDNESS` | Programme outside target LUFS / true peak | `LoudnessSummary.integrated_lufs` within `±tolerance` of `qa_policy.target_lufs`; `true_peak_dbtp <= max_true_peak_dbtp` | `audio_dsp::loudness::measure`, `normalize_gain_db_peak_limited` | Yes (bounded gain patch ≤2) |
| `Q_ASPECT` | Sequence aspect ≠ profile aspect or PAR distorted | `SequenceSettings` size/PAR matches `profile.aspect` (`checked_par`, `conformed_size`) | `project::sequence::{checked_par, conformed_size}` | No → human |
| `Q_ASSET_LICENSE` | Unlicensed or unattributed B-roll/SFX | Every referenced asset has `approved_for_use == true`, sidecar and `ATTRIBUTION.md` row | document 05 §2, `cargo xtask assets` | No → quarantine |
| `Q_DUCK_HEADROOM` | Music too loud under voice | Measured music level during `Signals.voice_activity` ≤ voice level − required headroom | `audio_dsp::ducking`, document 05 §4 | Yes (≤2) |
| `Q_EXPORT_INTEGRITY` | Missing/truncated MP4 or failed encode | `file.exportMedia` result OK, `jobs.list` shows `Done`, file size > 0, decoder probes expected duration | `file.exportMedia`, `jobs.list` | No → re-render once, else human |

**Threshold policy:** numeric thresholds (LUFS tolerance, black-frame luma relation, frozen-audio variance) live in a versioned `qa_policy` config, not hardcoded in assertions, and are validated for finiteness (`E_SCHEMA` if NaN/infinite). Assertions compare **relations** (`within`, `above`, `changed`), not exact chosen constants (`AGENTS.md` rule 28).

## 3. `QA_REPORT.json` contract

```json
{
  "kind": "ai-qa-report",
  "schema_version": "1.0.0",
  "job_id": "job_20261231_001",
  "ai_edl_digest": "<sha256 of canonical AI-EDL>",
  "render_sha256": "<sha256 of render.mp4>",
  "status": "needs_human_review",
  "measurements": {
    "integrated_lufs": -14.2,
    "true_peak_dbtp": -1.4,
    "caption_coverage_ratio": 0.98,
    "sampled_frames": 24,
    "voice_activity_regions": 31
  },
  "checks": [
    { "id": "Q_LOUDNESS", "status": "pass", "observed": {}, "expected": {} },
    {
      "id": "Q_CAPTION_MISSING", "status": "fail",
      "failed_ranges": [{ "start_ticks": 1047268800000, "end_ticks": 1370880000000 }],
      "repairable": true, "repair_retries_used": 1
    }
  ],
  "warnings": ["LOUDNESS_PEAK_LIMITED"],
  "repair_history": [
    { "attempt": 1, "patch_sha256": "<hex>", "affected_op_ids": ["op_011"], "result": "still_failing" }
  ],
  "routing": { "decision": "needs_human_review", "reason": "repair budget exhausted", "human_checklist": ["Review caption at 00:00:04;12"] }
}
```

`status ∈ {pass, needs_human_review, failed}`; `failed` is reserved for infrastructure/export failures, `needs_human_review` for creative or unrepairable defects. `repair_history` makes every automated edit auditable; `human_checklist` gives exact `Tick`/timecode locations via `filmcraft_time::format_time` (display only).

## 4. Bounded self-healing (Prompt C)

Input to the repair LLM: the canonical `AI-EDL` + **only the failed checks** of `QA_REPORT.json` + `qa_policy`. Output: a minimal RFC 6902 patch.

**Hard rules on patches:**
1. MAY touch only `op_id`s listed in `failed_ranges`/`failed_checks`; MUST NOT alter passing segments, unrelated tracks, `kind`, `schema_version`, `source_project` or `qa_policy`.
2. `ai_edl::validate` parses the patch into a typed enum and applies it to a clone; any `remove` of a required field, any `replace` of `schema_version`, or any patch larger than `max_patch_ops` (default 8) is rejected before `Session::execute`.
3. After apply: `ai-bridge::dry_run` → `Session::edit_group` (one undo step) → `file.exportMedia` → `qa::evaluate` again.
4. Budget: `qa_policy.max_retries` capped at **2**. On exhaustion or non-repairable defect → `needs_human_review`. No third attempt, no silent relaxation of `qa_policy`, no "good enough" publish.

**Deterministic-first repair:** where a defect has a deterministic fix (e.g. `Q_LOUDNESS` gain via `normalize_gain_db_peak_limited`, `Q_CAPTION_MISSING` span from `CaptionRules`), apply that fix before spending an LLM repair retry. This keeps cost down and the audit trail clean.

## 5. Visual & audio diff methodology

- **Visual:** render sampled frames at deterministic sequence ticks via `render_frame` (PNG, downscaled with `automation::png_rgba`), compare against pre-edit baseline using `crates/scopes` numeric summaries (histogram/waveform) and golden-image conventions from `crates/golden/tests/golden.rs`. Store numeric deltas and hashes in `QA_REPORT.json`; commit only small text golden digests, not large image corpora (`AGENTS.md` "Corpora and fixtures").
- **Audio:** `LoudnessSummary` before/after; windowed RMS/variance for frozen-audio detection; duck envelope vs voice activity relation (document 05 §4).
- **Structural:** canonical AI-EDL diff + `before_digest`/`after_digest` from dry-run + `Session::edit_group` undo verification.

## 5a. `qa_policy` contract and sampling strategy

```json
{
  "target_lufs": -14.0,
  "lufs_tolerance": 1.5,
  "max_true_peak_dbtp": -1.0,
  "max_retries": 2,
  "max_patch_ops": 8,
  "require_captions": true,
  "caption_coverage_min_ratio": 0.97,
  "sample_frames_per_minute": 2,
  "black_luma_relation_min": 0.02,
  "frozen_audio_variance_min": 1e-8,
  "duck_headroom_db": 12.0
}
```

All fields are finite and validated with typed serde + range checks (`E_SCHEMA` on NaN/infinity/negative durations). `max_retries` is capped at 2 regardless of policy input.

- **Frame sampling:** `sample_frames_per_minute` evenly spaced interior ticks, snapped via `FrameRate::snap`, excluding declared `Transition` ranges and intentional black generator clips; each sampled frame is rendered through `render_frame` (`automation/src/server.rs:456`, PNG via `automation::png_rgba`) and summarised with `crates/scopes` numeric helpers. Store sample ticks and numeric summaries in `QA_REPORT.json` so a reviewer can reproduce exact frames in the GUI.
- **Audio sampling:** decode voice/bed PCM in bounded chunks (`MAX_AUDIO_CHUNK_BYTES`-style budgeting as in `crates/engine/src/transcript.rs`); compute `LoudnessSummary` over the whole programme with `LoudnessMeter::process` and per-window variance over each `Signals.voice_activity` region for `Q_FROZEN_AUDIO`, so a single silent intro cannot mask a frozen middle segment.
- **False-positive control:** thresholds are calibrated on the synthetic golden fixtures; any check with a false-positive rate that blocks valid synthetic renders is treated as a defect in the check, not relaxed silently in `qa_policy`.

## 5b. Example bounded repair patch (Prompt C)

Given `Q_CAPTION_MISSING` on `[1047268800000, 1370880000000]` and `Q_CAPTION_CLIPPED` on `op_012`, a valid minimal patch might be:

```json
[
  { "op": "add", "path": "/operations/-", "value": {
      "op_id": "op_047", "op": "caption_block", "track": "C1",
      "start_ticks": 1047268800000, "end_ticks": 1370880000000,
      "text": "...", "reason": "qa_repair:Q_CAPTION_MISSING" } },
  { "op": "replace", "path": "/operations/11/end_ticks", "value": 1370880000000 }
]
```

Rejected patches include any `replace` on `/schema_version`, `/kind`, `/qa_policy`, `/source_project`, any `add` on an unrelated `track`, any patch with more than `max_patch_ops` entries, and any patch whose resulting AI-EDL fails `ai_edl::validate` or `ai_bridge::dry_run`. The patch is hashed into `repair_history` before application (`crates/ai-qa` + `crates/ai-edl::patch`).

## 5c. Human review hand-off format

`human_checklist` entries carry: `check_id`, `start_ticks`, `end_ticks`, `timecode` (from `filmcraft_time::format_time`, display only), `short_explanation`, `suggested_command` (e.g. `captions.setTimes` or `edit.undo`), and `undo_label` of the `Session::edit_group` step to revert. Opening the checkpoint `.fcproj` in FilmCraft plus those IDs lets a reviewer reproduce and repair the exact issue without reading LLM logs.

## 6. Phase 10 exit gate: injected defect suite

Inject defects into synthetic fixtures and assert detection + repair routing:

| Injected defect | Expected detection | Expected routing |
|---|---|---|
| Missing subtitle over a speech region | `Q_CAPTION_MISSING` | Repair (≤2), else human |
| Caption ending past sequence duration | `Q_CAPTION_CLIPPED` | Repair (≤2) |
| Clipped audio / true peak above ceiling | `Q_LOUDNESS` | Deterministic gain or repair |
| Frozen audio window during speech | `Q_FROZEN_AUDIO` | `needs_human_review` |
| Black frame inside a non-black segment | `Q_BLACK_FRAME` | `needs_human_review` |
| Aspect mismatch (16:9 in 9:16 profile) | `Q_ASPECT` | `needs_human_review` |
| Overlapping clips / captions in EDL | `Q_OVERLAP` | Validator rejects pre-execution |
| Unlicensed B-roll slot | `Q_ASSET_LICENSE` | Quarantine (`E_ASSET_MISSING`) |
| Truncated MP4 artifact | `Q_EXPORT_INTEGRITY` | One re-render, else `needs_human_review` |

**Exit gate:** ≥95% of injected defects detected (measured on the suite, with the denominator and fixture list recorded in the PR). Every detected defect produces a `QA_REPORT.json` entry; no false "pass" is permitted. False-positive rate and repair success rate are reported separately, not folded into the 95% figure.
