<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# 06 — Batch Queue, Headless Execution, Checkpoints & Recovery

> **Grounding:** [Architecture Audit](../ai/ARCHITECTURE_AUDIT.md) §§6, 7; `crates/engine/src/export_tools.rs`, `crates/engine/src/lib.rs`, `crates/automation/src/long_job.rs`, `apps/filmcraft-cli`.

## 1. Reuse before building

FilmCraft already has substantial job machinery; `crates/ai-queue` composes it, it does not replace it:

| Existing capability | Verified location | How `ai-queue` uses it |
|---|---|---|
| Export queue state (`Ready`, `Encoding`, `Done`, `Failed`, `Cancelled`) | `export_tools::QueueStatus` (843), `QueueItem` (854), `ExportQueue` (877), `pump_queue` (941) | One encode at a time; AI job phases wrap queued exports |
| Stepped jobs & progress | `Session::pump_jobs(budget)` (`lib.rs:948`), `SteppedJob` (781), `Job` (809), `JobKind` (791) | Drive long exports without blocking the UI/event loop |
| Job inspection & cancel | `jobs.list` (2418), `jobs.cancel` (2420), `export_tools::job_json` (899) | Status polling and cancellation propagation |
| Headless MCP runtime | `filmcraft-cli mcp --headless`, `--demo`, `--project p.fcproj`; `FilmcraftMcp::headless` (`automation/src/server.rs:214`) | In-process `Session` execution, no window |
| Long-command partial cleanup | `automation/src/long_job.rs::{is_long, Output, remove_partial}` | Remove stale partial artifacts on resume |
| Crash recovery & atomic saves | `Session::start_autosave` (1000), `shutdown` (1020), `recovery_candidates` (1032), `sync_persistence` (1038), atomic sibling-temp + rename `.fcproj` | Project state survives crash; AI checkpoint files are written atomically the same way |
| Export parameters | `file.exportMedia` (`commands.rs:2410`): `wait:bool`, `preset`, `settings`, `loudnessLufs`, `burnCaptions`, `captionSidecar`, `sequence`, `range`, `wait` | Deterministic export settings recorded in `manifest.json` |

## 2. AI job state machine

```mermaid
stateDiagram-v2
  [*] --> Queued: enqueue(idempotency_key)
  Queued --> Signals: acquire resources
  Signals --> Planned: ai-signals + ai-presets + ai-planner
  Planned --> Validated: ai-edl::validate + ai-bridge::dry_run
  Validated --> Applied: ai-bridge::apply (Session::edit_group)
  Applied --> Rendering: launch file.exportMedia / ExportQueue
  Rendering --> Qa: render complete
  Qa --> NeedsHumanReview: unrepairable QA failure / E_POLICY
  Qa --> Repairing: failed check & retries < max_retries (≤2)
  Repairing --> Validated: RFC 6902 minimal patch
  Qa --> ReadyForApproval: all checks pass
  ReadyForApproval --> Published: explicit human approval
  Queued --> Failed: timeout / cancelled / fatal error
  Signals --> Failed
  Planned --> Failed
  Validated --> Failed
  Applied --> Failed
  Rendering --> Failed
  Failed --> Queued: retry with same idempotency_key + backoff
  ReadyForApproval --> Cancelled: human
  NeedsHumanReview --> Cancelled: human
```

**Invariant:** `Published` is unreachable without an explicit human approval event. No AI job auto-publishes, auto-notifies externally, or auto-spends money (`AGENTS.md` rule 4).

## 3. Idempotency, timeouts, backoff

- **Idempotency key:** `sha256(media_identity ‖ source_project.sha256 ‖ preset_id ‖ qa_policy ‖ ai_edl_schema_version ‖ target_output_name)`. Re-enqueuing a key already in `Terminal(Done|NeedsHumanReview)` returns the existing `manifest.json`; re-enqueuing a `Failed` key increments `attempt` and applies backoff. Completed outputs are never silently overwritten.
- **Per-stage timeouts:** `signals` (configurable), `plan` (per-window + global), `validate/dry_run`, `apply`, `render` (derived from duration and measured throughput; no infinite waits), `qa`. Timeout produces a typed `E_TIMEOUT` in `manifest.json` and `Session::log`; no silent truncation of the MP4.
- **Exponential backoff:** `delay = min(cap, base · 2^(attempt-1))` with bounded jitter from a deterministic PRNG seeded by the idempotency key (so tests are reproducible). Retry only transient errors (`E_TIMEOUT`, provider 429/5xx, I/O contention); never retry `E_SCHEMA`, `E_BOUNDS`, `E_CORE_MUTATION`, `E_ASSET_MISSING` or `E_POLICY`.
- **Retries vs repair budget:** queue-level retries (transient failures) are distinct from `ai-qa`'s bounded LLM repair retries (max 2 per `qa_policy`, document 07). Both are recorded separately in `manifest.json`.

## 4. Checkpoints & crash recovery

Each stage writes an **atomic checkpoint** (write temp sibling → fsync → rename) in a job work directory under the configured write root:

```text
<write_root>/jobs/<job_id>/
  checkpoint.json           # last completed stage, attempt, timings, digests
  signals.json              # canonical Signals (document 03)
  ai_edl.json               # canonical AI-EDL v1 (document 02)
  dry_run.json              # command plan + before/after digests
  project_after_apply.fcproj  # snapshot saved with file.saveAs / atomic write
  render.mp4 + render.report  # file.exportMedia output
  QA_REPORT.json            # document 07
  manifest.json             # artifact manifest (hashes, statuses, approval)
```

- On startup, `ai-queue::recover` reads `checkpoint.json`, verifies each artifact's sha256, calls `automation::long_job::remove_partial` for stale partials, and resumes from the **earliest stage whose inputs are missing or invalid** — never from a half-written MP4.
- Project snapshots use the same save mechanism as `file.save` (temporary sibling + rename) so a crash mid-save cannot corrupt the project; `Session::recovery_candidates` handles native auto-save recovery alongside it.
- If the checkpoint's `source_project.sha256` no longer matches the loaded project, abort with `E_STALE_PROJECT` and require a fresh dry-run (document 02 §7).
- **Simulated mid-render kill test (Phase 9 exit gate):** start a synthetic long export, kill the daemon process mid-encode, restart from checkpoint, assert (a) resume begins at `Rendering` with valid `project_after_apply.fcproj`, (b) no duplicate B-roll/caption ops applied, (c) final `manifest.json` reports one `apply` and one successful `render`, (d) `QA_REPORT.json` present.

## 5. Resource quotas & concurrency

| Resource | Policy |
|---|---|
| Parallel encodes | 1 by default (`ExportQueue` is sequential); raise only with measured CPU/GPU/VRAM headroom |
| AI provider concurrency | Configurable cap + per-stage timeout; no unbounded fan-out over windows |
| Media decode chunks | Bounded byte budget per chunk (mirror `MAX_AUDIO_CHUNK_BYTES` in `crates/engine/src/transcript.rs`) |
| Disk | Work-directory retention limit; `remove_partial` cleans stale partials; large corpora stay outside Git |
| OS/UI responsiveness | Never run AI work on the UI frame thread; `Session::pump_jobs(budget)` yields; background job priority handled by `crates/platform` on macOS (ADR 0002) |

## 6. Headless invocation patterns (verified entry points)

```sh
# Build the existing CLI first (needed by .mcp.json too)
cargo build --release -p filmcraft-cli -p filmcraft

# Headless MCP server (in-process Session, no window)
target/release/filmcraft-cli mcp --headless
target/release/filmcraft-cli mcp --project /abs/path/project.fcproj

# Inspect capabilities and command parameter docs before composing calls
target/release/filmcraft-cli commands
```

Batch jobs use `apps/ai-daemon` (Rust-only, L6) driving `ai-queue` over an in-process `Session::new(Arc::new(FsServices))`, optionally exposing scoped MCP tools once #4289 confinement is enforced (document 01 §5). Existing `.mcp.json` entries (`filmcraft` bridge, `filmcraft-headless` demo) are **not modified** by the AI layer.

## 7. `manifest.json` (artifact manifest)

```json
{
  "kind": "ai-job-manifest",
  "schema_version": "1.0.0",
  "job_id": "job_20261231_001",
  "idempotency_key": "<sha256>",
  "attempt": 1,
  "status": "ready_for_approval",
  "source_project": { "name": "project.fcproj", "sha256": "<hex>" },
  "stages": [
    { "stage": "signals", "status": "done", "duration_ms": 1820, "checkpoint": "signals.json", "sha256": "<hex>" },
    { "stage": "apply", "status": "done", "undo_label": "AI-EDL: ...", "dry_run_digest": "<hex>" },
    { "stage": "render", "status": "done", "export_command": "file.exportMedia", "sha256": "<hex>" },
    { "stage": "qa", "status": "done", "report": "QA_REPORT.json", "repair_retries_used": 0 }
  ],
  "artifacts": ["signals.json", "ai_edl.json", "dry_run.json", "project_after_apply.fcproj", "render.mp4", "QA_REPORT.json"],
  "approval": { "required": true, "state": "pending", "decided_by": null, "decided_at": null },
  "errors": []
}
```

Timestamps use `chrono` (rule 12). `duration_ms` in a manifest is telemetry only — **never** used for edit math.

## 8. Phase 9 test matrix

| Test | Assertion |
|---|---|
| `idempotent_enqueue_returns_same_manifest` | Two enqueues with same key → one job, no duplicate render |
| `transient_error_backoff_is_bounded` | Repeated `E_TIMEOUT` stops at configured max attempts; delay nondecreasing |
| `non_retryable_error_never_retries` | `E_SCHEMA`/`E_ASSET_MISSING` → `Failed` after 1 attempt |
| `checkpoint_resume_after_kill` | Simulated mid-render kill → resumes from `Rendering`, single `apply`, valid final artifacts |
| `stale_project_aborts_with_E_STALE_PROJECT` | Mutate project between checkpoint and resume → explicit error, no stale apply |
| `approval_required_before_publish` | `ReadyForApproval` cannot transition to `Published` without approval event |
| `partial_files_cleaned` | Stale `.part` files removed by `long_job::remove_partial` on resume |
