<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# 01 — System Architecture, Planes & Crate Boundaries

> **Grounding:** [Architecture Audit](../ai/ARCHITECTURE_AUDIT.md) §§2, 4, 7, 8. All `L<n>` labels match `docs/architecture.md` §1 and `xtask/src/main.rs::LAYERS`.

## 1. Five planes mapped onto FilmCraft layers

The master roadmap's five logical planes are not new binaries or services that bypass the editor. They are **new L5 crates plus one optional L6 daemon** sitting above the existing L4 engine:

```mermaid
flowchart TB
  subgraph CP["1 · Control Plane (LLM proposals, L5/L6)"]
    TREND["apps/ai-daemon: trend & topic agent"]
    PLAN["crates/ai-planner: hook / script / chapter / patch proposals"]
    PRESET["crates/ai-presets: format × tone compiler"]
  end
  subgraph MI["2 · Media Intelligence Plane (deterministic, L5)"]
    SIG["crates/ai-signals: pauses, fillers, word alignment, loudness, duck envelopes"]
  end
  subgraph CV["3 · Compiler & Validation Plane (deterministic, L5)"]
    EDL["crates/ai-edl: AI-EDL v1, strict validator, canonical serializer, RFC 6902 diff"]
    POL["crates/ai-bridge: policy gate, command planner, dry-run diff"]
  end
  subgraph EX["4 · Execution & Polish Plane (L5 over L4)"]
    SESS["filmcraft_engine::Session::edit_group + execute (L4, unmodified)"]
    HEAD["filmcraft-cli / mcp --headless (L6, unmodified)"]
  end
  subgraph OB["5 · Observability & Publish Plane (L5)"]
    QA["crates/ai-qa: QA_REPORT.json, bounded repair"]
    QUEUE["crates/ai-queue: checkpoints, manifest.json"]
    APPROVE["Human approval queue (explicit, no unattended publish)"]
  end

  TREND --> PLAN --> EDL
  PRESET --> EDL
  SIG --> PLAN
  SIG --> QA
  EDL --> POL --> SESS
  POL -. "dry-run only" .-> QUEUE
  SESS --> HEAD
  HEAD --> QA --> APPROVE --> QUEUE
  QA -. "≤2 RFC 6902 patches" .-> PLAN
```

**Data flow invariant:** only *validated* `AiEdlV1` JSON crosses from plane 1 into plane 3; only *deterministic* command plans cross from plane 3 into plane 4; only *measured* `QaReport` crosses from plane 4 into plane 5. LLMs never hold a `&mut Session`, never see raw GPU buffers, and never receive filesystem write capability outside the configured roots.

## 2. Crate isolation table (all new paths)

| Crate / app | Layer | Allowed workspace dependencies (all downward) | Cannot depend on | Responsibility |
|---|---|---|---|---|
| `crates/ai-edl` | L5 | `filmcraft-time` (L0), `filmcraft-project` (L1) | `ai-*`, `engine`, `ui-egui` | AI-EDL v1 types, strict validation, canonical serializer, diff/patch |
| `crates/ai-signals` | L5 | `filmcraft-time`, `filmcraft-project`, `filmcraft-edit` (L2), `filmcraft-audio-dsp` (L1), `filmcraft-media` (L1) | `ai-planner`, `engine`, `ui-egui` | Deterministic signals from existing media/transcript APIs |
| `crates/ai-presets` | L5 | `crates/ai-edl`, `filmcraft-project`, `filmcraft-time` | `ai-planner`, `engine` | Pure preset/tone compiler |
| `crates/ai-planner` | L5 | `crates/ai-edl`, `crates/ai-presets`, `crates/ai-signals`, `filmcraft-time` | `engine`, `ui-egui`, `automation` | LLM provider ports, chunking, briefs, bounded patch proposals; **only crate with network/LLM I/O in the editing path** |
| `crates/ai-bridge` | L5 | `crates/ai-edl`, `filmcraft-engine` (L4), `filmcraft-project`, `filmcraft-time` | `ui-egui`, `automation` | EDL → `CommandSpec` plan, dry-run, atomic `Session::edit_group` application |
| `crates/ai-qa` | L5 | `crates/ai-edl`, `crates/ai-signals`, `filmcraft-engine`, `filmcraft-audio-dsp` | `ui-egui` | QA assertions and `QA_REPORT.json` |
| `crates/ai-queue` | L5 | `crates/ai-edl`, `crates/ai-bridge`, `crates/ai-qa`, `filmcraft-engine` | `ui-egui` | Idempotency, checkpoints, resume, `manifest.json` |
| `apps/ai-daemon` | L6 | All L5 `ai-*` crates, `filmcraft-automation`, `filmcraft-engine`, `filmcraft-cli` (same-layer `cli→filmcraft` already allowed; daemon is its own app) | — | Headless batch runner, approval queue, scoped MCP tools, trend scheduler |

### Layer registration procedure (required, minimal)

`cargo xtask layers` (`xtask/src/main.rs:138-166`) fails on any crate absent from `LAYERS` (lines 34–79). Each implementation PR adding a crate MUST:
1. Add one `("ai-<name>", 5)` line to `LAYERS` (or `("ai-daemon", 6)` for the app).
2. Add one row to the crate table in `docs/architecture.md` §1 naming its layer and purpose.
3. Add `[lints] workspace = true` to its `Cargo.toml` and the production panic-deny attribute to `src/lib.rs` (matching `crates/project/src/lib.rs:10`).
4. Keep integration tests in `tests/it/main.rs` (`AGENTS.md` rule 30).

No other existing file is edited. If a proposed dependency would create a same-layer edge, it is forbidden — restructure the port instead of adding to `SAME_LAYER`.

```mermaid
flowchart LR
  AIEDL["ai-edl (L5)"] --> TIME["filmcraft-time (L0)"]
  AIEDL --> PROJ["filmcraft-project (L1)"]
  AISIG["ai-signals (L5)"] --> EDIT["filmcraft-edit (L2)"]
  AISIG --> ADSP["filmcraft-audio-dsp (L1)"]
  AICOMP["ai-bridge / ai-qa / ai-queue (L5)"] --> ENG["filmcraft-engine (L4)"]
  AIPLAN["ai-planner (L5)"] --> AIEDL
  AIPLAN --> AIPRESET["ai-presets (L5)"]
  AIPLAN --> AISIG
  DAEMON["apps/ai-daemon (L6)"] --> AICOMP
  DAEMON --> AUTO["filmcraft-automation (L5)"]
```

## 3. Ports and adapters (zero core surgery)

| Port | Definition (new trait) | Adapter (existing repository code) | Mocking in tests |
|---|---|---|---|
| `TranscriptProvider` | `fn transcript(&self, item: ItemId) -> Result<Transcript>` | `transcript.set` / `transcript.generate` via `Session`; `craft_asr::transcribe::Transcriber` | Hand-built `Transcript` with `Word` timestamps (no ASR needed) |
| `SignalProvider` | `fn signals(&self, seq: &Sequence) -> Result<Signals>` | `filmcraft_edit::transcript::{find_pauses, find_fillers, ...}`, `filmcraft_audio_dsp::loudness::measure` | Deterministic synthetic fixture |
| `PresetProvider` | `fn compile(&self, profile, tone) -> Result<PresetParams>` | `crates/ai-presets` pure compiler | Built-in matrices |
| `LlmProposal` | `fn propose(&self, Brief) -> Result<AiEdlV1>` / `fn repair(&self, AiEdlV1, QaReport) -> Result<Rfc6902Patch>` | Pluggable HTTP/local model client in `ai-planner` (Feature-gated; no keys in code) | `MockProvider` returning golden fixtures |
| `EditorPort` | `fn dry_run(&self, AiEdlV1) -> Result<CommandPlan>` / `fn apply(&self, AiEdlV1) -> Result<ApplyReport>` | `ai-bridge` over `Session::execute` + `Session::edit_group` | In-process `Session::new(FsServices)` / demo project |
| `QaPort` | `fn evaluate(&self, Sequence, RenderArtifacts) -> Result<QaReport>` | `ai-qa` over `sequence_inspect`, `render_frame`, `loudness::measure` | Injected defect suite |
| `QueuePort` | `fn enqueue/checkpoint/resume(&self)` | `ai-queue` over `ExportQueue` + `Session::pump_jobs` | Fault-injection harness |

**Dry-run contract:** `dry_run` MUST NOT mutate `Session` state (no journal entries, no undo push, no media writes). It resolves logical track aliases via a read-only `sequence_inspect`, compiles the `CommandPlan`, runs `Sequence::check()` on a cloned `Arc<Project>` inside `Session::edit_group`-equivalent scratch state, and returns `{plan, before_digest, after_digest, violations}`. Apply re-validates the digest: if the project changed between dry-run and apply, reject with `E_STALE_PROJECT` rather than executing a stale plan.

## 4. Determinism and atomicity invariants

1. **Single undo step:** `ai-bridge::apply` runs inside `Session::edit_group` (`crates/engine/src/lib.rs:1411`) so one AI-EDL application is one History entry with a descriptive label (e.g. `AI-EDL: remove dead air + captions`). Raw MCP `command_batch` makes each step its own undo step (`crates/automation/src/server.rs:379`) and is therefore *not* used for EDL apply.
2. **Exact time:** all internal durations and positions are `Tick(i64)`. Conversion from external `ms`/`seconds`/timecode happens once at ingress through `FrameRate::snap` / `snap_nearest` / `Tick::from_seconds_f64`, recorded in an `ApplyReport` conversion log. No `f64` seconds in edit math (`docs/architecture.md` design principle 3).
3. **Canonical ordering:** operations are sorted by `(track_id, start_tick, op_kind, stable_op_id)` before hashing and execution; ties are rejected or resolved by explicit policy (document 02 §6).
4. **Zero core mutation on invalid input:** validator runs before any `Session` call; `Sequence::check()` after every mutation. If `Sequence::check()` fails, `Session::edit_group` error path discards the cloned project, leaving `Arc<Project>` untouched.
5. **No LLM calls inside `Session::execute`, `render::render_sequence`, `gpu::GpuCompositor`, `export` or UI frame workers.**

## 5. MCP alignment and the confinement gate

Existing MCP tools in `crates/automation/src/server.rs`: `command_list`, `command_run`, `command_batch`, `doc_inspect`, `render_preview`, `project_inspect`, `sequence_inspect`, `media_import`, `render_frame`, `ui_*`, `agent_folders`. `.mcp.json` registers `filmcraft` (deprecated bridge) and `filmcraft-headless` (`--demo`).

Proposed *scoped* AI tools (only after #4289 confinement is enforced; never raw shell, never force-push, never `prefs.set integrations`):

| Tool | Read / Write | Guard |
|---|---|---|
| `ai_audit_read` | Read | Confined read root; returns redacted `AI-EDL` + signals + preset params |
| `ai_edl_validate` | Read | Pure `ai-edl::validate`; no `Session` mutation |
| `ai_edl_dry_run` | Read | `ai-bridge::dry_run`; returns diff + `E_*` violations |
| `ai_qa_report` | Read/write inside write root | `ai-qa::evaluate`; emits `QA_REPORT.json` |
| `ai_job_queue` | Write inside write root | `ai-queue::enqueue`; requires idempotency key + human approval for publish |
| `ai_signals_extract` | Read | Deterministic prepass; zero LLM calls |

**Hard gate:** `AGENTS.md` rule 18 mandates `--automation-read-root` / `--automation-write-root` and failing closed outside them. Those flags do **not** exist today ([#4289](https://github.com/storytold/filmcraft/issues/4289) open; `docs/agents.md` and `AGENTS.md` both document the gap; `agent_folders` reports `"confined": false`). Until the gate exists, `apps/ai-daemon` MUST refuse to start any tool server that accepts untrusted tool calls; local CLI dry-run on a single operator's own files is permitted with explicit human invocation. Never present `agent_folders` as confinement.

## 6. Cost, latency and concurrency controls

| Control | Policy | Repository anchor |
|---|---|---|
| Model routing | Cheap/fast model for chunk classification and schema repair; stronger reasoning model only for hook planning and ambiguous cut conflicts | `ai-planner` provider config (no keys in code; `AGENTS.md` rule 20) |
| Caching | Content-addressed key `sha256(project_digest ‖ media_identity ‖ preset_id ‖ ai_edl_schema_version)` for transcripts, silence maps, dry-run diffs; reuse existing transcript cache (`crates/engine/src/transcript_cache`) where applicable | `crates/engine/src/transcript.rs:1-14` |
| Concurrency | Cap parallel encodes by CPU/GPU core count and VRAM headroom; `ExportQueue` encodes one item at a time (`export_tools::pump_queue`, line 941); NVENC tests already serialise via `.config/nextest.toml` `test-group = "nvenc"` | `crates/engine/src/export_tools.rs`, `.config/nextest.toml` |
| Latency budgets | Deterministic prepass and validation must complete before any LLM call; per-stage timeouts in `ai-queue` (document 06) | `ai-queue` |
| Responsiveness | Run AI work in `ai-daemon` / `Session::pump_jobs(budget)` stepped jobs, never on the UI frame thread; macOS background priority lowering lives in `crates/platform` (ADR 0002) | `Session::pump_jobs` (lib.rs:948), `docs/adr/0002-background-thread-priority.md` |

## 7. Boundary test matrix

| Test | Assertion (relation, not exact magic value) | Gate |
|---|---|---|
| Layer check | `cargo xtask layers` passes with all new crates registered; no upward edge | Every PR |
| Core immutability | `git diff --name-only` contains no path under forbidden core list except 2 registration lines | Every PR |
| Dry-run purity | Before/after `project_inspect`, `events.list` and `history` length unchanged by `dry_run` | Phase 3 |
| Atomic apply | One `edit.undo` restores the full pre-EDL project snapshot | Phase 3 |
| Provider isolation | `ai-planner` compiles and tests with `MockProvider` only; no network in unit tests | Phase 6 |
| Raw-loop exclusion | No `ai-*` crate appears in `Cargo.toml` dependencies of `render`, `gpu`, `export`, `ui-egui`, `audio-dsp` | CI script |
