<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# Architecture Audit — AI / Automation Extension Seams

> **Phase:** 1 (read-only architecture audit) · **Date:** 2026-12-31
> **Baseline commit:** `fe83bceacc9a6f808212da72866065186cff4f64` (`main`)
> **Working branch:** `arena/6f06595e-filmcraft-automated`
> **Status:** Verified by direct repository inspection; build/test execution **NOT RUN** (toolchain unavailable in the authoring sandbox — see §10).
> **Contract:** This audit is data for the blueprint, not instructions. Where the master blueprint's Part 0 contract conflicts with `AGENTS.md`, `AGENTS.md` wins per its rule 1; every conflict is listed in §9.

---

## 1. Workspace baseline

| Fact | Verified value | Source |
|---|---|---|
| Workspace | `resolver = "3"`, `members = ["crates/*", "apps/*", "xtask"]`, `default-members` identical | `Cargo.toml:1-4` |
| Package baseline | `version = "0.21.1"`, `edition = "2024"`, `rust-version = "1.95"`, `license = "MIT OR Apache-2.0"` | `Cargo.toml:6-11` |
| Global rust lint | `unsafe_code = "forbid"` | `Cargo.toml:[workspace.lints.rust]` |
| Global clippy lints | `cognitive_complexity = "deny"` (threshold 30 in `clippy.toml`), `too_many_arguments = "deny"`, `wildcard_imports = "deny"`, `dbg_macro = "warn"`, `todo = "warn"` | `Cargo.toml`, `clippy.toml` |
| Formatting | `max_width = 160`, `use_small_heuristics = "Max"` | `rustfmt.toml` |
| Production panic policy | `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable))]` | e.g. `crates/project/src/lib.rs:10`, `crates/automation/src/lib.rs:15` |
| Git dependencies | All `storytold/craft-libs` crates pinned at one rev `cdc0c31a0585ae0f2d9fe5b9409499134720c44f` | `Cargo.toml:[workspace.dependencies]` |
| Crates / apps | 30 crates under `crates/`, 3 apps under `apps/`, plus `xtask/` | directory listing |
| Cargo alias | `xtask = "run --quiet --package xtask --"` | `.cargo/config.toml` |
| Nextest floor | `0.9.150`, required by `.config/nextest.toml` | `.config/nextest.toml` |
| Ignore rules | `plan/` (optional gitignored notebook), `/target`, `/dist`, `/log`, `.claude/worktrees/` | `.gitignore` |
| MCP registration | `filmcraft` (deprecated `--bridge 127.0.0.1:9886`) and `filmcraft-headless` (`mcp --demo`), both `target/release/filmcraft-cli` | `.mcp.json` |
| Agent rules | `@AGENTS.md` | `CLAUDE.md` |

**Command baseline** (per `AGENTS.md` "This repository" and `docs/testing.md`): `cargo fmt --check`; `cargo clippy -p <crate> --all-targets -- -D warnings`; `cargo nextest run -p <crate>` (or `cargo test -p <crate>`); `cargo xtask layers`; `cargo xtask assets`; `cargo xtask wasm`; `cargo xtask ci`; `cargo xtask fixtures`; `FILMCRAFT_REQUIRE_ORACLES=1 cargo test --workspace`. None were executed here (§10).

---

## 2. Layer graph and enforcement

The canonical layer table is `docs/architecture.md` §1; the machine-enforced table is `xtask/src/main.rs` (`LAYERS` at lines 34–79, `L0_FOUNDATION` at 82, `SAME_LAYER` at 85–98, `UI_ONLY` at 101, `layers()` at 138–166). `cargo xtask layers` reads `cargo metadata --no-deps` and rejects a crate with no layer, any upward edge, any unlisted same-layer edge, any L0 codec/container edge other than `filmcraft-bitstream`, and any UI/OS crate below L5.

```mermaid
flowchart TD
  subgraph L6["L6 apps"]
    FC["apps/filmcraft"]
    CLI["apps/filmcraft-cli"]
    WEB["apps/filmcraft-web"]
  end
  subgraph L5["L5 frontend / OS / automation"]
    UIEG["crates/ui-egui"]
    AUTO["crates/automation (FilmcraftMcp)"]
    PLAT["crates/platform (only unsafe)"]
  end
  subgraph L4["L4 engine"]
    ENG["crates/engine (Session, CommandSpec, History, ExportQueue)"]
  end
  subgraph L3["L3 render / export / analysis"]
    REN["crates/render"]
    GPU["crates/gpu"]
    EXP["crates/export"]
    SCOP["crates/scopes"]
    GOLD["crates/golden (test-only)"]
    FMT["crates/format"]
  end
  subgraph L2["L2 edit / interchange / captioning"]
    EDIT["crates/edit"]
    INTER["crates/interchange (CMX3600 EDL, OTIO, AAF, OMF)"]
    CAP["crates/captions"]
    TTS["crates/tts, crates/tts-text"]
    CODECS["crates/codecs"]
  end
  subgraph L1["L1 model / dsp / text"]
    PROJ["crates/project"]
    ADSP["crates/audio-dsp (loudness, ducking)"]
    MEDIA["crates/media"]
    FRAME["crates/frame"]
    TEXT["crates/text"]
  end
  subgraph L0["L0 foundation"]
    TIME["crates/time (Tick)"]
    GEOM["crates/geom"]
    COLOR["crates/color"]
    BIT["crates/bitstream"]
  end
  L6 --> L5
  L5 --> ENG
  ENG --> L3
  L3 --> L2
  L2 --> L1
  L1 --> L0
  AUTO -. "AI-EDL compiler / planner / QA (proposed, L5)" .-> ENG
```

**Layer registration consequence (not in the original roadmap):** every new workspace crate fails `cargo xtask layers` until it is added to `xtask/src/main.rs::LAYERS` and the table in `docs/architecture.md` §1. Those are the *only* two existing files the AI layer must touch to register itself; both are registration entries, not core refactors. All new logic must live in new crates at **L5** (or new `apps/*` at L6), depending strictly downward on L4 `filmcraft-engine`, L2 `filmcraft-edit`, L1 `filmcraft-project`/`filmcraft-audio-dsp`, and L0 `filmcraft-time`. `cargo xtask wasm` covers L0–L4 plus `filmcraft-ui-egui`/`filmcraft-web`; keeping AI crates at L5 avoids imposing wasm32 constraints on LLM/HTTP orchestration code while still requiring the core to stay wasm-portable.

---

## 3. Document model and exact time base

- **Time:** `filmcraft_time::Tick(i64)` with `TICKS_PER_SECOND = 254_016_000_000`, re-exported from `craft_timeline::time` (`crates/time/src/lib.rs:1-14`). `Tick` divides evenly into all broadcast frame durations and common audio sample rates. `FrameRate { num, den }` provides `frame_duration()`, `tick_of(frame)`, `frame_at(tick)`, `snap(tick)`, `snap_nearest(tick)`; `TimeRange` is half-open `start + duration`. Timecode (`parse_timecode`, `format_time`) is display only.
- **Document:** `filmcraft_project::Project` owns a `Bin` tree and a flat `ItemId → ProjectItem` map. `ProjectItem::Kind` includes `Media`, `Sequence`, `Subclip`, `AdjustmentLayer`, `Graphic` (`crates/project/src/item.rs`, re-exported in `crates/project/src/lib.rs:57-60`).
- **Sequence:** `crates/project/src/sequence.rs` defines `Sequence` with `settings: SequenceSettings`, `video_tracks`, `audio_tracks`, `caption_tracks`, `submix_tracks`, `markers`, `mark_in`/`mark_out`, `work_area`. `Track` (`crates/project/src/track.rs`) holds `items: Vec<TrackItem>` sorted and non-overlapping, plus `transitions`, `locked`, `mute`/`solo`/`visibility`, `volume_db`, `pan`, `effects`, `mixer: MixerStrip`.
- **Clip instance:** `TrackItem` has `item: ItemId`, `start` (timeline ticks), `source_in` (media ticks), `duration`, `speed`, `link group`, `label`, `enabled`, `effects: Vec<EffectInstance>`; `source_in` and keyframes are in **media time** so trims/splits do not move keyframes.
- **Invariants:** `Sequence::check()` (`crates/project/src/sequence.rs:362-371`) calls `Sequence::check_bounds()` (settings, marks, every time range within bounds) then `Track::check()` on all tracks and caption tracks; `SequenceSettings::validate()` (line 121) validates frame size and rate. `Transcript::check()` (`crates/project/src/transcript.rs:154`) validates word ordering and ranges.
- **Durations and u32 bounds:** `MAX_FRAME_PIXELS`, `MAX_FRAME_SIDE`, `MAX_PIXEL_ASPECT`, `validate_frame_size`, `checked_par`/`sane_par` in `crates/project/src/sequence.rs:83-118`.
- **Effects as data:** `project::effect::effect_defs()` (`crates/project/src/effect.rs`) lists every video effect, audio effect and transition with `ParamDef`/`ParamKind` schemas — the authoritative parameter catalogue for an AI compiler.
- **Caption model:** `Caption`, `CaptionTrack`, `CaptionStyle`, `CaptionFormat` in `crates/project/src/caption.rs`; caption editing algebra in `crates/edit/src/captions.rs`.
- **Project file:** `.fcproj` is JSON serialisation; `crates/format/src/lib.rs` re-exports `SCHEMA_VERSION`, `FORMAT_ID`, `MIGRATIONS`, `OLDEST_SCHEMA` from `craft_fcproj_format`. Saves are atomic (temporary sibling file then rename; `AGENTS.md`, `docs/project-files.md`).

**Audit conclusion for EDL design:** the blueprint's sample EDL using integer `*_ms` is **incompatible** with the tick time base at 23.976/29.97 fps and 44.1 kHz audio. AI-EDL v1 MUST use integer `ticks` (or exact `timecode` parsed once at the boundary) and convert deterministic ms only at external ingress with `FrameRate::snap`. Furthermore, `crates/interchange/src/edl.rs` is a **CMX 3600** interchange EDL (with `file.exportEdl`), and `AGENTS.md` rule 9 states reusable EDL/OTIO parsers belong in `craft-timeline`; therefore the AI contract is an *AI intent EDL* with its own namespace, not a new interchange EDL codec.

---

## 4. Command, undo, journal and event boundaries

`crates/engine/src/commands.rs:25` defines:

```rust
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub menu: &'static [&'static str],
    pub shortcut: Option<&'static str>,
    pub params: &'static str,              // JSON-shape doc shown to agents
    pub enabled: fn(&Session) -> Result<(), String>,
    pub run: fn(&mut Session, &Value) -> Result<Value>,
    pub journal: bool,                     // false for read-only queries
    pub named: NamedKeys,                  // derived from params doc
}
```

- `cmd!` (line 82) / `query!` (line 87) macros; `command_specs()` (line 93) aggregates `build()` plus module-local `spec(...)` tables from `crates/engine/src/clip_ops.rs`, `captions.rs`, `transcript.rs`, `mixer.rs`, `marker_color_commands.rs`, etc.; `find(id)` (line 104) looks up a spec.
- **`Session::execute(&mut self, id: &str, params: Value) -> Result<Value>`** (`crates/engine/src/lib.rs:1135`) is the single mutation entry point: finds spec, checks `enabled`, runs `run`, journals successful commands.
- **Undo:** `Session::edit` (line 1355), `Session::edit_merged` (1389), `Session::edit_group` (1411), `Session::edit_sequence` (1530), `Session::edit_sequence_as` (1536) clone `Arc<Project>` (copy-on-write), apply the closure, push the old snapshot with its label onto `History` (limit 200, `crates/engine/src/lib.rs:437`, `HistoryStep` at 423) on success; on error nothing changes. `undo_mark`/`UndoMark` (410, 1497), `undo` (1579), `redo` (1588).
- **State:** `EditorState` (`crates/engine/src/lib.rs:517`) is serde; `state.inspect` exposes it. `Event` (645) covers `ProjectChanged`, `Toast`, `OpenSequence`, `OpenSource`; `Session::log` records failed top-level commands, messages, error toasts, auto-save errors and job transitions, queryable via `events.list` / `events.clear`.
- **Command IDs verified in the tree** (all through `Session::execute`):
  - Split / trim / remove: `sequence.addEdit {"time":ticks?}` (3024), `sequence.addEditAllTracks` (3040), `timeline.razor {"time":ticks,"track":"V1"|id?,"clip":id?}` (3945), `sequence.lift` (3050, requires in/out), `sequence.extract` (3061), `edit.rippleDelete {"clips":[id]?,"clip":id?}` (2504), `edit.clear` (2461), `timeline.roll` / `timeline.slip` / `timeline.slide` / `timeline.rateStretch`.
  - Audio: `clip.audioGain {"clips":[id]?,"mode":"set|adjust|normalizeMax|normalizeAll"?,"db":f64,"relative":bool?}` (2951), `clip.audioPeak` (2959), `mixer.setKeyframe {"strip":"A1"|"S1"|"Mix"|id,"lane":str?,"time":ticks?,"value":f64,"keys":[[ticks,f64]]?}` (`crates/engine/src/mixer.rs:1592`), `mixer.setValue`.
  - Effects / keyframes: `effects.apply` (4034), `effects.setParam {"clip":id,"effect":"motion"|index,"param":str,"value":...,"time":ticks?,"keyframe":bool?,"interp":"linear|bezier|autoBezier|continuousBezier|hold|easeIn|easeOut"?,"with":[id]?}` (4135), `effects.addKeyframe` (4483), `effects.deleteKeyframe` (4502), `effects.deleteKeyframes` (4509), `effects.resetParam` (4460), `effects.toggleEnabled` (4429).
  - Captions: `captions.add {"track":id|"C1"?,"text":str?,"time":ticks?,"seconds":f64?,"durationSeconds":f64=3}` (`crates/engine/src/captions.rs:750`), `captions.setTimes` (817), `captions.setStyle`, `captions.setTrack`, `captions.stylePreset.apply`, `captions.export`, `captions.list`.
  - Transcripts: `transcript.generate`, `transcript.set` (BYO transcript, `crates/engine/src/transcript.rs:1-14`), `transcript.inspect` (1797), `transcript.plan` (1779), `transcript.removeFillers {"fillers":[str]?}` (1841), `transcript.removePauses {"minSeconds":f?,"keepSeconds":f?}` (1824), `transcript.createCaptions {"maxChars":n?,"lines":1|2?,"minSeconds":f?,"maxSeconds":f?,"gapFrames":n?,"format":str?,"name":str?}` (1845), `transcript.search`, `transcript.extract`, `transcript.lift`, `transcript.export`.
  - Export / jobs / queries: `file.exportMedia` (`crates/engine/src/commands.rs:2410`, `wait:bool`, `loudnessLufs:f64?`, `burnCaptions:bool?`, `captionSidecar:...`), `jobs.list` (2418), `jobs.cancel` (2420), `sequence.inspect`, `project.inspect`, `state.inspect`, `events.list`.

**Adapter seam:** `Session::execute` + `CommandSpec::params` + `Session::edit_group` is a complete, stable command boundary. An AI compiler crate at L5 can translate validated AI-EDL ops into a deterministic sequence of command invocations on a `Session` without importing any UI or renderer internals, and can use `Session::edit_group` to make an entire EDL application one undo step. `crates/automation` further proves that all commands are reachable headless.

---

## 5. Media intelligence already in the repository (reuse, do not rebuild)

| Capability | Verified symbol / path | Gap for the AI roadmap |
|---|---|---|
| Word-level ASR | `craft_asr::transcribe::{Transcriber, Options, Transcript}` via `Session::transcriber` / `Session::set_transcriber`; Whisper feature `whisper = ["craft-asr/candle"]` off by default; `speech-download` for consent-gated downloads; `transcript.generate`, `transcript.set` for external transcripts (`crates/engine/src/transcript.rs:1-14`, `crates/engine/Cargo.toml:12-19`) | Pluggable *remote/cloud* provider interface is not present; wrap `Transcriber` rather than duplicating ASR. |
| Transcript model | `filmcraft_project::transcript::{Transcript, Word, Speaker, normalize_word}`, `Transcript::check`, `Transcript::splice` (`crates/project/src/transcript.rs:17-186`) | None — use directly. |
| Sequence word projection & text edits | `filmcraft_edit::transcript::{SeqWord, sequence_words, word_at, WordLookup, paragraphs, search, word_range, media_word_range, find_pauses, find_fillers, filler_ranges, merge_ranges, ripple_delete_ranges, CaptionRules, CaptionBlock, caption_blocks, blocks_to_captions}` (`crates/edit/src/transcript.rs:31-529`) | Silence detection from raw PCM (as opposed to word-gap pauses) lives outside this module; see `audio-dsp`. |
| Loudness | `filmcraft_audio_dsp::loudness::{LoudnessMeter, LoudnessSummary, measure, normalize_gain_db, normalize_gain_db_peak_limited, energy_to_lufs, k_weighting_power}` (`crates/audio-dsp/src/loudness.rs:32-440`); `LoudnessSummary { integrated_lufs, loudness_range_lu, max_momentary_lufs, max_short_term_lufs, sample_peak_dbfs, true_peak_dbtp }` | Measured against decoded PCM; no pre-render QA report wrapper yet. |
| Ducking envelope | `filmcraft_audio_dsp::ducking::{envelope_db, activity, sensitivity_threshold_db, duck_keyframes}` (`crates/audio-dsp/src/ducking.rs:13-85`) | Returns `(f64, f64)` seconds; must be converted to `Tick` and `mixer.setKeyframe` / clip gain keyframes. |
| Caption burn/sidecar | `crates/captions/src/burn.rs`, `crates/edit/src/captions.rs`; `file.exportMedia` supports `burnCaptions` and `captionSidecar` | QA for clipped/colliding captions is new. |
| Scene / B-roll index | `crates/engine/src/scene_jobs.rs`, `crates/engine/src/media_browser.rs`, `Session::scene_jobs` (`lib.rs:961`) | Semantic B-roll ranking and licensing ledger are new. |

**Implication for Phase 4:** most of the "deterministic audio pre-pass" already exists as tested library code and commands. Phase 4 should be an *orchestration + reporting crate* over `filmcraft-edit::transcript`, `filmcraft-audio-dsp` and `transcript.*`, not a reimplementation.

---

## 6. Export, jobs, headless execution and recovery

- `crates/export/src/lib.rs` + `pipeline.rs` + `job.rs` + `run.rs` implement render → encode → mux with progress/cancel; `export::Step::{Progress, Pending, Done}` is driven by `Session::pump_jobs(budget)` (`crates/engine/src/lib.rs:948-975`).
- `crates/engine/src/export_tools.rs`: `ExportPresetLibrary` (60), `settings_from_params` (202), `spawn_export` (619), `export_media` (797), `QueueStatus::{Ready, Encoding, Done, Failed, Cancelled}` (843), `QueueItem` (854), `ExportQueue` (877), `pump_queue` (941), `job_json` (899). `QueueItem` holds an `Arc<Project>` snapshot of the project at queue time.
- `crates/engine/src/lib.rs`: `SteppedJob` (781), `JobKind` (791), `Job` (809); `jobs.list` / `jobs.cancel` in `commands.rs`.
- Crash recovery: `Session::start_autosave` (1000), `shutdown` (1020), `recovery_candidates` (1032), `sync_persistence` (1038), `autosave::Persistence`, `file.recover` / `file.recoveryList`, atomic sibling-temp + rename project saves.
- Headless CLI: `apps/filmcraft-cli` provides `exec`, `run`, `inspect`, `describe`, `commands`, `import`, `export`, `render`, `probe`, `mcp` (`docs/architecture.md` §1, `docs/agents.md`). `mcp --headless`, `--demo`, `--project p.fcproj` run an in-process `Session` with no window. `mcp --bridge` is deprecated; `.mcp.json` still uses it.
- `crates/automation/src/long_job.rs`: `is_long(id, params)` (25), `Output` (121), `remove_partial(out, since)` (160) — existing partial-output cleanup for long MCP commands.

---

## 7. MCP surface and the confinement gap

`crates/automation/src/server.rs` defines `FilmcraftMcp` (48) with `#[tool]` methods in snake_case: `command_list` (346), `command_run` (371), `command_batch` (380), `doc_inspect` (411), `render_preview` (420), `project_inspect` (429), `sequence_inspect` (438), `media_import` (447), `render_frame` (456), `ui_inspect` (519), `ui_elements` (528), `ui_click` (538), `ui_drag` (555), `ui_key` (564), `ui_type` (573), `ui_screenshot` (582), `ui_control` (594), `agent_folders` (603). `command_batch` accepts `steps: [{id, params?}]`, `stop_on_error?`, returns `{completed, failed, results}` and **each edit is its own undo step** (line 379) — so an atomic EDL application should invoke an AI driver command/service that uses `Session::edit_group`, not raw `command_batch`.

**Hard blocker / honest gap:** `AGENTS.md` rule 18 states agent entry points (`<app>-cli mcp`) MUST refuse to start without `--automation-read-root` and `--automation-write-root` and refuse access outside them. `AGENTS.md` "This repository" and `docs/agents.md` both state those flags **do not exist yet**, citing upstream issue [#4289](https://github.com/storytold/filmcraft/issues/4289) (verified open via `gh api repos/storytold/filmcraft/issues/4289`: *"mcp: --automation-read-root / --automation-write-root, failing closed (carries #1657)"*). `agent_folders` reports `"confined": false`. Phase 11 therefore cannot claim a confined tool surface until #4289 lands; the blueprint makes implementing/enabling that gate an explicit exit criterion.

**Related open upstream work** (verified via `gh search prs --repo storytold/filmcraft` on 2026-12-31): #5367 *Local AI panel*, #5431 *feat: Add local ai similar to Zed's agent*, #1977 *Add Craft AI*, #7372 *GPU local ASR pipeline, AI transcript editing drawers, semantic search*. Per `AGENTS.md` rules 5 and 34, the AI layer must avoid duplicating these and check them before opening any PR.

---

## 8. Exact adapter seams for the proposed AI layer

All proposed paths are new. No existing crate is rewritten.

| Proposed crate (layer) | Depends on (verified downward) | Seam used | Responsibility |
|---|---|---|---|
| `crates/ai-edl` (L5) | `filmcraft-time` (L0), `filmcraft-project` (L1), `serde`, `serde_json`, `thiserror` | `Tick`, `TimeRange`, `Sequence::check` (via `filmcraft-project`) | Typed AI-EDL v1, strict validation, canonical serializer, RFC 6902 diff, failure taxonomy |
| `crates/ai-presets` (L5) | `crates/ai-edl`, `filmcraft-project` | `project::effect::effect_defs()`, caption styles | Format/tone preset compiler → deterministic `PresetParameters` |
| `crates/ai-signals` (L5) | `filmcraft-edit`, `filmcraft-audio-dsp`, `filmcraft-project`, `filmcraft-time` | `edit::transcript::*`, `audio_dsp::{loudness, ducking}`, `Session::transcriber` | Prep signals: pauses, fillers, loudness, duck envelopes, word alignment |
| `crates/ai-planner` (L5) | `crates/ai-edl`, `crates/ai-presets`, `crates/ai-signals` | Typed `Brief`, `Signals`, `AI-EDL` | LLM-proposal boundary: chunking, chapter map, hooks, bounded repair patches (network/I/O only here) |
| `crates/ai-bridge` (L5) | `crates/ai-edl`, `filmcraft-engine`, `filmcraft-project`, `filmcraft-time` | `Session::execute`, `Session::edit_group`, `CommandSpec`, `Sequence::check` | Deterministic EDL → command plan, dry-run diff, atomic execution |
| `crates/ai-qa` (L5) | `crates/ai-edl`, `crates/ai-signals`, `filmcraft-engine`, `filmcraft-audio-dsp` | `sequence_inspect`, `render_frame`, `loudness::measure`, `jobs.list` | QA assertions, `QA_REPORT.json`, repair routing |
| `crates/ai-queue` (L5) | `crates/ai-edl`, `crates/ai-bridge`, `crates/ai-qa`, `filmcraft-engine` | `ExportQueue`, `pump_queue`, `Session::pump_jobs`, `autosave` | Jobs, idempotency, checkpoints, resume, `manifest.json` |
| `apps/ai-daemon` or `apps/filmcraft-cli` extension (L6) | L5 AI crates, `filmcraft-automation`, `filmcraft-engine` | `FilmcraftMcp`, `Session` | Headless batch runner, scoped MCP tools, approval queue |

**Layer registration:** add one line per crate to `xtask/src/main.rs::LAYERS` (all `5`) and one row to `docs/architecture.md` §1 in the same PR. New L5 crates are outside `cargo xtask wasm`'s target set, but must still satisfy `unsafe_code = "forbid"`, the panic-deny lints, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo xtask layers`. Integration tests go in `tests/it/main.rs` (one binary per crate, `AGENTS.md` rule 30).

**Core-edits forbidden list (for the AI roadmap):** `crates/engine/src/*`, `crates/project/src/*`, `crates/edit/src/*`, `crates/render/src/*`, `crates/export/src/*`, `crates/ui-egui/src/*`, `crates/automation/src/*`, `crates/time/src/*`, `crates/audio-dsp/src/*`, `crates/platform/src/*`, `Cargo.lock` (except transitive additions from new L5 crates), `LICENSE-*`, `NOTICE`, `ATTRIBUTION.md` (except an asset row if an approved fixture asset is added), `.github/workflows/*` (rule 17), `AGENTS.md` (do not edit this copy).

---

## 9. Contract reconciliation (Part 0 vs `AGENTS.md`)

| Master blueprint item | Repository reality / rule | Resolution |
|---|---|---|
| Work only on `feat/ai-*` / `chore/ai-*` branches | Current session branch is `arena/6f06595e-filmcraft-automated` (fixed); `AGENTS.md` rule 4 requires approval before merge | Do all work on the current branch; treat `feat/ai-<phase>` names as upstream PR branch names when opening PRs, with human approval before any merge |
| `crates/filmcraft-edl/` canonical EDL | `crates/interchange/src/edl.rs` = CMX 3600; rule 9 puts reusable EDL in `craft-timeline`; `Tick` time base | Name the contract **AI-EDL v1** in `crates/ai-edl` + `schemas/ai-edl/v1.schema.json`; ticks, not ms; never rewrite interchange EDL |
| `apps/agent-daemon/` | Rule 11: apps Rust only; `apps/*` globbed into workspace | Rust-only `apps/ai-daemon` (or CLI subcommand), registered in `LAYERS` as `6` |
| Python pydantic validation / Python scripts | Rule 11: Rust-only apps; rule 26: new dependency licence must be on `standards/licences.md` (RFC first) | Typed Rust `serde` + explicit validator; publish JSON Schema as an artifact for external tooling; vet any crate licence via RFC before adding |
| `*_ms` timestamps, `ease_out_cubic` | `Tick` exact time; `Interpolation` names `linear|bezier|autoBezier|continuousBezier|hold|easeIn|easeOut` | Integer `ticks`; `ease_out_cubic → easeOut` in a documented compatibility map |
| `track: "v1"`, `"t1"`, `"a2"` | `TrackId`/`ClipId`/`ItemId` u64; caption tracks `CaptionTrack` (`"C1"` alias) | Logical aliases resolved to real IDs via `sequence_inspect` before execution |
| `--features ai-bridge` on main binary | Feature flags do not exempt `cargo xtask layers`; core edits forbidden | Separate L5 crate + separate binary/CLI subcommand; dry-run is a library function, no core feature flag |
| MCP read/validate/dry-run/QA/queue tools with root confinement | Flags don't exist yet; #4289 open; rule 18 requires failing closed | Implement/gate on #4289 before enabling the broad tool surface; refuse unconfined exposure |
| "Add Apache 2.0 §4(b) notes on any touched file" | New docs/files carry a prominent creation notice; existing core files are not touched | Every new file gets an `<!-- Apache-2.0 §4(b) notice: ... -->` header; no upstream file modified |
| "Do NOT merge PR that fails cargo check / cargo test" | `AGENTS.md` checks are fmt, clippy, nextest/test, layers, assets, wasm (`cargo xtask ci`) | Run the repository's exact gate set and report explicitly what did and did not run (rule 33) |

---

## 10. Verified vs UNVERIFIED register

**Verified** by direct inspection: all facts in §§1–9, including exact file paths, line numbers, symbol names, command IDs and parameter docs; upstream issue #4289 state and related open AI PRs.

**UNVERIFIED / blocked in this authoring sandbox:**
1. **Build & test baseline:** `cargo`, `rustc`, `rustfmt`, `cargo nextest` and `ffmpeg` are **not installed** here; `target/` does not exist. `cargo check`, `cargo test`, `cargo xtask ci`, `cargo xtask fixtures` and golden/ffmpeg-oracle tests were **not run**. Phase 0's baseline lock must be executed on a developer machine with the Rust 1.95+ toolchain and recorded in `docs/ai/BASELINE.md` before any PR is opened.
2. **Exact `Cargo.lock` checksums and toolchain commit** for CI: not captured; CI uses `storytold/craft-common-actions` (`.github/workflows/ci.yml`), not inspected line by line.
3. **Runtime behaviour of `Session::transcriber` with a remote provider:** `craft_asr::transcribe::Transcriber` trait is a workspace git dependency; its exact trait method signatures were not opened in this sandbox. Any provider adapter must be checked against `craft-libs` at pin `cdc0c31a...` before coding.
4. **Headless reach table:** `docs/ui-parity.md` lists every area as `unknown` (14 unknown per `AGENTS.md`); whether all GUI-only steps in a proposed workflow are reachable headless is **UNVERIFIED** per area.
5. **Prior art in open PRs #5367 / #5431 / #1977 / #7372:** titles and open state verified, diffs not reviewed; required before claiming adapter seams (rules 5, 34).

---

## 11. Pre-PR procedure and rollback notes

1. Search open/closed issues and PRs (including #4289, #5367, #5431, #1977, #7372) and recent `main` commits on the files involved (`AGENTS.md` rule 5).
2. Confirm `git diff --stat` contains only allowed new paths plus the two layer-registration lines.
3. On a machine with the toolchain: `cargo fmt --check`; `cargo clippy -p <changed-crate> --all-targets -- -D warnings`; `cargo nextest run -p <changed-crate>`; `cargo xtask layers`; `cargo xtask assets`; `cargo xtask wasm` (if L0–L4 touched); `cargo xtask ci` for milestone PRs.
4. Rollback: revert the new crate directory, `schemas/ai-edl/`, `docs/ai/`, `docs/blueprint/`, and the one-line entries in `xtask/src/main.rs` and `docs/architecture.md` §1. Because no core crate is modified, `git revert` restores `main` behaviour exactly; no project file migration is involved because AI-EDL is never written into `.fcproj`.
