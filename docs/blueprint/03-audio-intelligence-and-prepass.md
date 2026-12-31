<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# 03 — Audio Intelligence & Deterministic Pre-Pass

> **Grounding:** [Architecture Audit](../ai/ARCHITECTURE_AUDIT.md) §5. Almost every primitive below already exists in `filmcraft-edit::transcript`, `filmcraft-audio-dsp`, and `crates/engine/src/transcript.rs`; this phase is an **orchestration + signals contract**, not a reimplementation.

## 1. Contract: zero LLM calls

The pre-pass produces `Signals` from media and project data alone. It MUST be deterministic for a fixed `(media_identity, project_digest, preset_id)`, runnable offline, and produce the same `Tick` ranges on every execution. No network call, no model inference from an external LLM, no randomness. (Local Whisper ASR is a separate, consent-gated provider behind `craft_asr::transcribe::Transcriber`, not an LLM decision step.)

```rust
// crates/ai-signals/src/lib.rs (sketch — exact signatures fixed at implementation)
pub struct Signals {
    pub job_id: String,
    pub sequence_duration: filmcraft_time::Tick,
    pub silence_ranges: Vec<filmcraft_time::TimeRange>,   // from raw PCM energy / VAD
    pub pause_ranges: Vec<filmcraft_time::TimeRange>,     // from transcript word gaps
    pub filler_ranges: Vec<filmcraft_time::TimeRange>,    // from transcript words
    pub word_count: usize,
    pub transcript_digest: [u8; 32],
    pub loudness: filmcraft_audio_dsp::loudness::LoudnessSummary,
    pub voice_activity: Vec<(f64, f64)>,                  // seconds; ducking input
    pub frame_rate: filmcraft_time::FrameRate,
}
```

## 2. Signal sources (verified symbols)

| Signal | Primary API | Input | Output & conversion |
|---|---|---|---|
| Word timestamps | `filmcraft_project::transcript::{Transcript, Word}`; `Session::transcriber` / `craft_asr::transcribe::Transcriber`; `transcript.set` for BYO transcripts | media item or `transcript.inspect` | `Word { text, start: Tick, end: Tick, speaker, confidence }` in **media time** |
| Sequence word projection | `filmcraft_edit::transcript::sequence_words(seq, transcripts, media_of)` (`crates/edit/src/transcript.rs:68`) | `Sequence` + transcripts | `Vec<SeqWord>` in **sequence time**, carrying `clip` and `word` indices |
| Pauses / dead air (text) | `filmcraft_edit::transcript::find_pauses(words, min, keep, rate)` (290), `merge_ranges` (364), `ripple_delete_ranges` (378) | `SeqWord`s + min/keep `Tick` | `Vec<TimeRange>` of removable pauses; `transcript.removePauses {"minSeconds","keepSeconds"}` (`transcript.rs:1824`) |
| Fillers | `filmcraft_edit::transcript::find_fillers(words, fillers)` (316), `filler_ranges` (342) | `SeqWord`s + configured filler list | `Vec<TimeRange>`; `transcript.removeFillers {"fillers":[str]}` (`transcript.rs:1841`) |
| Silence / VAD (raw PCM) | Decode via `filmcraft_media::MediaSource::audio(start, frames, rate)`; frame RMS / energy threshold with hysteresis | PCM `AudioBuffer` | `Vec<TimeRange>` in `Tick`s; cross-checked against `pause_ranges` so word gaps and audio silence agree |
| Programme loudness | `filmcraft_audio_dsp::loudness::{LoudnessMeter, measure, normalize_gain_db, normalize_gain_db_peak_limited, LoudnessSummary}` (`crates/audio-dsp/src/loudness.rs`) | Planar `&[&[f32]]` + `sample_rate` | `integrated_lufs`, `loudness_range_lu`, `max_momentary_lufs`, `max_short_term_lufs`, `sample_peak_dbfs`, `true_peak_dbtp` |
| Voice activity / duck envelope | `filmcraft_audio_dsp::ducking::{envelope_db, activity, sensitivity_threshold_db, duck_keyframes}` (`crates/audio-dsp/src/ducking.rs`) | Voice track PCM + `hop_s`, `window_s`, `threshold_db`, `min_on_s`, `bridge_s` | `Vec<(f64,f64)>` activity regions and `(f64,f64)` duck keyframes; convert to `Tick` before `mixer.setKeyframe` |
| Caption blocks | `filmcraft_edit::transcript::{CaptionRules, caption_blocks, blocks_to_captions}` (393–529), `transcript.createCaptions` (1845) | `SeqWord`s + rules | `Vec<CaptionBlock>` with exact word-boundary `Tick`s |

## 3. Pluggable ASR provider interface

```rust
pub trait AsrProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn transcribe(&self, req: &AsrRequest) -> Result<Transcript, SignalError>;
}
```

- **Local adapter:** wraps `craft_asr::transcribe::Transcriber` via `Session::transcriber` (`crates/engine/src/transcript.rs`); consumes feature `whisper = ["craft-asr/candle"]` and optional `speech-download` consent-gated model downloads (`crates/engine/Cargo.toml:12-19`). Check the exact trait method signatures in `craft-libs` at pin `cdc0c31a...` before implementing (audit §10 UNVERIFIED #3).
- **BYO adapter:** imports an existing SRT/VTT/TTML or project `Transcript` via `transcript.set`; zero inference.
- **Remote adapter (optional, opt-in):** only in `ai-planner`/`apps/ai-daemon`, never in `ai-signals` unit tests; credentials come from environment/secret store at runtime, never from code, logs or fixtures (`AGENTS.md` rule 20).
- **Cache key:** `sha256(media_identity ‖ file_stamp ‖ provider_name ‖ model_id ‖ options_hash)`; aligns with the repository's media cache (`Session::media_stamps`, `crates/engine/src/transcript.rs` cache note).

## 4. Deterministic prepass order

```mermaid
flowchart LR
  A["1 · Resolve media & FrameRate"] --> B["2 · Obtain/verify Transcript (media time)"]
  B --> C["3 · sequence_words → SeqWord (sequence time)"]
  C --> D["4 · find_pauses + find_fillers + merge_ranges"]
  A --> E["5 · Decode PCM → loudness::measure + ducking::envelope_db/activity"]
  D --> F["6 · Snap all ranges to Tick; build Signals"]
  E --> F
  F --> G["7 · Emit deterministic Silence/Filler/Loudness map + cache"]
  G --> H["8 · Feed ai-presets & ai-planner (no LLM in 1–7)"]
```

1. Resolve active `Sequence`, `SequenceSettings::frame_rate`, and `MediaPool` sources via `session.inspect` + `sequence.inspect`.
2. Ensure a `Transcript` exists for each audio-bearing item; if not, fail with `E_ASSET_MISSING` (or invoke the configured `AsrProvider` explicitly with consent). Never invent placeholder words.
3. Project words into sequence time with `filmcraft_edit::transcript::sequence_words`.
4. Detect pauses (`find_pauses`) and fillers (`find_fillers` → `filler_ranges`), merge overlapping ranges (`merge_ranges`), and clamp to sequence bounds with `bounded_time_range` (`crates/project/src/sequence.rs`).
5. Decode voice/bed PCM in bounded chunks (reuse `MAX_AUDIO_CHUNK_BYTES`-style budgeting from `crates/engine/src/transcript.rs`) and compute `LoudnessSummary` and `ducking::envelope_db` / `activity`.
6. Convert all seconds-based outputs (`ducking::envelope_db` uses `hop_s`, `window_s`; `duck_keyframes` returns `(f64, f64)` seconds) to `Tick` exactly once via `FrameRate::snap(Tick::from_seconds_f64(_))`; assert monotonicity.
7. Write `signals.json` (canonical JSON, digest recorded) to the job's working directory; no core project mutation.

**Pause-guardrail:** never remove a pause shorter than the configured `keep` threshold or a pause adjacent to a speaker change (from `Transcript::speaker_name` / `Speaker` labels) unless the preset explicitly allows it. Protecting the first/last 250 ms of a clip prevents accidental click edits.

## 5. Loudness math (EBU R128 / BS.1770)

`filmcraft_audio_dsp::loudness` implements K-weighting (`k_prefilter`, `k_rlb`, `default_channel_weights`, `k_weighting_power`), gated integrated loudness with relative threshold (`relative_threshold`), momentary/short-term windows, and true peak (`true_peak_dbtp`). Target gain:

```text
g_db = loudness::normalize_gain_db(measured.integrated_lufs, target_lufs)
g_db = loudness::normalize_gain_db_peak_limited(
    measured.integrated_lufs, target_lufs, measured.true_peak_dbtp, max_true_peak_dbtp
)
```

- Typical targets: `long_educational` / `doc_cinematic` −14 LUFS (`max_true_peak_dbtp = −1.0`), `podcast_multicam` −16 LUFS, `short_retention` −14 LUFS with peak ceiling −1.0 dBTP. Values are **preset policy**, not physical constants, and can be overridden by `qa_policy`.
- `file.exportMedia` already accepts `loudnessLufs: f64?` (`crates/engine/src/commands.rs:2410`), so the final normalisation can be applied by the existing export pipeline; `ai-qa` verifies the rendered file's `LoudnessSummary` against the declared target.
- If `normalize_gain_db_peak_limited` sacrifices the loudness target to protect true peak, record a `LOUDNESS_PEAK_LIMITED` warning in `QA_REPORT.json` rather than claiming compliance.

## 6. Noise, edge cases and failure behaviour

| Edge case | Behaviour |
|---|---|
| Silent / unmeasurable audio | `LoudnessSummary` returns non-finite `integrated_lufs`; `normalize_gain_db` returns `0.0`; emit `E_ASSET_MISSING` or `QA_SILENT_PROGRAMME`, never divide by zero |
| No transcript and ASR disabled (`whisper` off by default) | Fail with actionable `E_ASSET_MISSING`: use `transcript.set` or enable the configured provider with consent |
| Word timestamps out of order / overlapping | `Transcript::check()` rejects; quarantine job |
| Very long programme (90+ min) | Chunk PCM decoding with bounded byte budget; stream loudness via `LoudnessMeter::process` rather than allocating the whole programme |
| Conflicting pause and filler ranges | `merge_ranges` produces a union; no double deletion |
| Determinism check | Re-running `ai-signals::extract` on the same fixture yields identical canonical `signals.json` digest |

## 6a. VAD / silence detector specification (deterministic PCM pass)

Word-gap pauses from `filmcraft_edit::transcript::find_pauses` are fast and align exactly to caption words, but they miss breathing noise, room tone and non-speech audio. The PCM silence map complements them:

```text
frame_size = FrameRate::snap(rate, 10 ms)          # 10 ms analysis hop, exact integer ticks
window     = 3 frames                              # 30 ms RMS window
threshold  = noise_floor_db + sensitivity_margin_db   # hysteresis: enter below, exit above
hangover   = FrameRate::snap(rate, 120 ms)         # keep "speech" alive briefly across plosives
min_silence = FrameRate::snap(rate, 180 ms)        # preset-driven; below this is not a candidate
```

1. Decode the voice track through `MediaSource::audio(start, frames, rate)` in bounded chunks; compute per-frame RMS in `f64` (analysis only — never used for edit positions).
2. Estimate `noise_floor_db` from the lowest 10% of non-zero frames in the first 30 s (or full programme for shorter media); clamp to a finite range so a fully silent input cannot produce `-inf`.
3. Apply **hysteresis**: enter silence below `threshold − 2 dB`, exit above `threshold + 2 dB`, extend the exit by `hangover`. This prevents a single consonant or click from fragmenting a pause into dozens of micro-ranges.
4. Merge adjacent silence frames into `Vec<TimeRange>`; snap both boundaries to `FrameRate::snap` and clamp with `bounded_time_range`.
5. Intersect with `pause_ranges` from `find_pauses`: emit `silence_ranges` (audio truth) and `pause_ranges` (transcript truth) separately in `Signals`; `ai-planner` may delete only their **intersection** for aggressive presets and their **union** only when `Q_FROZEN_AUDIO` / speaker-change guards allow it.

**Speaker-change guard:** if any `Word` with a different `Speaker` label occurs inside a candidate range, mark the range `protected: true`; never delete it under `short_retention` or `podcast_multicam` without explicit human approval.

## 6b. Word alignment, cache key and signal digests

- **Alignment:** `craft_asr` word timestamps arrive in **media time** (`Word.start`/`Word.end` as `Tick`). `filmcraft_edit::transcript::sequence_words` projects them through each `TrackItem`'s `start`, `source_in` and `speed` into **sequence time**. All AI-EDL operations use sequence ticks; `zoom_keyframe` is the sole exception where the keyframe time is converted back to **media ticks** for `effects.setParam {"time": media_ticks}` (document 02 §4, `docs/architecture.md` §3).
- **Confidence:** `Word.confidence` is carried into `Signals` metadata. Low-confidence words (< configured floor) are never used as caption boundaries; snap to the nearest high-confidence neighbour or emit `E_ASSET_MISSING` if none exists.
- **Cache key:** `sha256(media_identity ‖ file_stamp ‖ provider_name ‖ model_id ‖ options_hash ‖ frame_rate_num/den)`. `media_identity`/`file_stamp` mirror `FileRecord`/`FileStamp` in `crates/project/src/item.rs` and `Session::media_stamps`; reuse `crates/engine/src/transcript_cache` where available. Cache entries are content-addressed and never trusted without verifying the source stamp.
- **Digest:** `signals.json` is canonical JSON (sorted keys, no insignificant whitespace); `signals_digest = sha256(canonical_bytes)` is embedded in `checkpoint.json`, `manifest.json` and `QA_REPORT.json` provenance so a stale signal map cannot be silently reused after a media relink.

## 6c. Integration with existing transcript commands

Where the desired edit is expressible directly, prefer the repository's tested, single-undo-step commands over generating low-level `delete_range` ops:

| Intent | Existing command | Precondition |
|---|---|---|
| Remove dead air / pauses | `transcript.removePauses {"minSeconds":f?,"keepSeconds":f?}` (`crates/engine/src/transcript.rs:1824`) | A `Transcript` exists on the active sequence |
| Remove filler words | `transcript.removeFillers {"fillers":[str]?}` (`1841`) | Same |
| Generate captions | `transcript.createCaptions {"maxChars","lines","minSeconds","maxSeconds","gapFrames","format","name"}` (`1845`) | Same; `CaptionRules` governs splitting |
| Bring your own transcript | `transcript.set` (`crates/engine/src/transcript.rs` head) | External SRT/VTT/TTML or project `Transcript` |

`ai-signals` computes the thresholds and verifies the resulting `Signals`; `ai-bridge` decides whether to emit a single high-level command or an exact `AI-EDL` op list, and records that choice in `dry_run.json`. Both paths land in one `Session::edit_group` step.

## 7. Test matrix (Phase 4 exit gate)

| Test | Fixture | Assertion |
|---|---|---|
| `pause_ranges_snap_to_frame_boundaries` | Synthetic WAV + `Transcript` with known gaps | Every `TimeRange.start`/`end` satisfies `rate.frame_at(t) * frame_duration == t` |
| `filler_and_pause_ranges_never_overlap_after_merge` | Transcript containing "um", "uh", "you know" and pauses | Pairwise disjoint; no negative durations |
| `loudness_normalization_respects_true_peak` | Synthetic tone + transient | `normalize_gain_db_peak_limited` result keeps `true_peak_dbtp <= max_true_peak_dbtp` |
| `duck_envelope_is_monotonic_in_ticks` | Synthetic voice + music WAV | Converted `mixer.setKeyframe` keys are non-decreasing and within `[0, duration]` |
| `prepass_makes_zero_llm_calls` | `MockLlmProvider` that panics on invocation | Prepass completes; proves deterministic boundary |
| `deterministic_digest_on_repeat` | Same fixture twice | Canonical `signals.json` sha256 equal |
| `hostile_input_no_panic` | Empty audio, 1-sample audio, NaN gain, `Tick::MAX` | All return typed `Err`, no panic (panic-deny lints) |

**Fixtures:** generate with `cargo xtask fixtures` into `target/fixtures/` (gitignored); do not commit large media corpora (`AGENTS.md` "Corpora and fixtures"). Golden JSON for `signals.json` belongs under `crates/ai-signals/tests/it/golden/`.
