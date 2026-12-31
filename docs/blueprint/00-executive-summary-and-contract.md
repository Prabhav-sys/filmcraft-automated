<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# 00 — Executive Summary, Contract, Licensing & Phase Gates

> **Audience:** maintainer, operator, and LLM coding agents working on `filmcraft-automated`.
> **Grounding:** [Architecture Audit](../ai/ARCHITECTURE_AUDIT.md), baseline `fe83bce`, 2026-12-31.
> **Nature:** specification. No core crate is modified by this document set.

## 1. Vision in one paragraph

FilmCraft is already an engine-first, headless-capable Rust video editor: every action is a `CommandSpec` dispatched through `Session::execute`, undo is copy-on-write `Arc<Project>` snapshots, and time is exact integer `Tick`s at 254 016 000 000 ticks/second. That makes it unusually well suited to agentic automation — *provided* the AI never touches the core directly. The vision is a **decision/execution split**: LLMs propose structured intent in a versioned, strictly validated **AI-EDL v1**; deterministic Rust code validates, diffs, dry-runs, applies and QA-checks that intent through the existing command boundary. The editor remains the source of truth, the human remains the approver, and upstream FilmCraft merges remain clean.

## 2. Why this design wins (and what already exists)

| Property | Mechanism in this repository |
|---|---|
| Determinism | `Session::execute` (`crates/engine/src/lib.rs:1135`), `Session::edit_group` (1411), `Sequence::check` (`crates/project/src/sequence.rs:362`), exact `Tick` (`crates/time/src/lib.rs`) |
| Reversibility | `History` limit 200 (`crates/engine/src/lib.rs:437`); AI-EDL is never written into `.fcproj`, so a revert is deleting new files |
| Headless parity | `filmcraft-cli mcp --headless`/`--demo`/`--project`; `command_list`, `command_run`, `command_batch`, `render_frame`, `render_preview` in `crates/automation/src/server.rs` |
| Existing intelligence to reuse | `filmcraft_edit::transcript::{find_pauses, find_fillers, filler_ranges, ripple_delete_ranges, caption_blocks}`, `transcript.removeFillers`, `transcript.removePauses`, `transcript.createCaptions`, `filmcraft_audio_dsp::{loudness, ducking}`, `craft_asr::transcribe::Transcriber` |
| Upgradeability | New L5 crates depend downward on L4 `filmcraft-engine`; core crates are never edited |

**Honest inventory:** Phase 4's deterministic pre-pass is ~70% already implemented as library functions and commands. Phase 11's MCP tool surface is ~80% implemented, but folder confinement (`--automation-read-root`, `--automation-write-root`) is **missing** (upstream #4289 open, `AGENTS.md` rule 18). A blueprint that claimed to build these from scratch would waste effort and conflict with existing behaviour.

## 3. ROI model (measured vs estimated)

Per `docs/agents.md` "Reporting progress honestly", numbers must be labelled *measured* or *estimated*.

| Lever | Basis | Claim |
|---|---|---|
| Dead-air / filler removal | *Measured* existing commands `transcript.removePauses`, `transcript.removeFillers` | Deterministic, zero LLM calls, undoable in one step |
| Caption creation | *Measured* `transcript.createCaptions` + `CaptionRules` | Deterministic from existing word-level `Transcript` |
| Loudness compliance | *Measured* `audio_dsp::loudness::{measure, normalize_gain_db_peak_limited}` + `file.exportMedia.loudnessLufs` | BS.1770 / R128 integrated loudness and true peak available today |
| Creative hook / pacing / B-roll selection | *Estimated* | Requires LLM proposal + human review; no measured throughput or retention gain exists yet |
| "100× automation" | *Estimated / aspirational* | Means 100× more assisted variants per operator hour, not 100× render speed or unattended publishing |

**Do not** publish retention, watch-time or cost-reduction percentages without a reproducible benchmark on real fixtures. A designer-facing metric with evidence is: *share of an EDL's operations produced by deterministic passes vs LLM proposals*, plus *validator rejection rate before execution* and *QA pass rate after one bounded repair*.

## 4. Reconciled Do / Don't contract

The originating master blueprint's Part 0 contract is embedded here **as amended by `AGENTS.md`** (which overrides tool defaults per its rule 1). The full conflict table is in the audit §9; the binding rules follow.

### DO (mandatory)

1. **Branch & approval:** work only on the assigned feature branch; never commit directly to `main`. Ask before any step a new commit cannot undo: publishing, releasing, using a secret, spending money, force-pushing anything but your own PR branch, deleting a branch/tag, merging, approving, or closing/relabelling what you did not open (`AGENTS.md` rule 4).
2. **Isolation:** all new code under `crates/ai-*`, `schemas/ai-edl/`, `apps/ai-daemon/`, `docs/ai/`, `docs/blueprint/`. Register new crates with exactly one line in `xtask/src/main.rs::LAYERS` and one row in `docs/architecture.md` §1.
3. **Respect repository law:** `AGENTS.md`, `CLAUDE.md` (`@AGENTS.md`), `.mcp.json`, `docs/architecture.md`, `docs/testing.md`, `docs/agents.md`.
4. **Licensing notices:** preserve `LICENSE-APACHE`, `LICENSE-MIT`, `NOTICE`, `ATTRIBUTION.md` unchanged; every new file carries an Apache 2.0 §4(b) prominent creation notice; assets carry `X.attribution` sidecars plus an `ATTRIBUTION.md` row checked by `cargo xtask assets`.
5. **Strict validation:** every LLM output is validated by typed Rust `serde` + explicit invariants before it can reach `Session::execute` (document 02). No `unwrap`/`expect`/`panic` in production paths; `unsafe_code = "forbid"`; clippy `cognitive_complexity = "deny"` (threshold 30), `too_many_arguments = "deny"`, `wildcard_imports = "deny"`.
6. **Tests & rollback:** unit tests, integration tests (`tests/it/main.rs`), golden-fixture diffs and rollback notes in every PR. Tests assert relations, not arbitrary chosen values (`AGENTS.md` rules 27–28).
7. **Minimal, reversible changes:** prefer new crates/adapters over core edits; dry-run before apply; report honestly what ran and what did not (rule 33).
8. **Fail closed on secrets and paths:** no API keys, tokens, cookies, SSH keys or user-specific paths in code, logs, fixtures or prompts (rule 20); MCP confinement gate before broad tool exposure (rule 18, #4289).

### DO NOT (forbidden)

1. Do **not** refactor, rename or rewrite `crates/engine`, `crates/project`, `crates/edit`, `crates/render`, `crates/export`, `crates/ui-egui`, `crates/automation`, `crates/platform`, `crates/time`, `crates/audio-dsp` "for cleanliness".
2. Do **not** let an LLM edit binary project files, raw GPU buffers, `.git` history, `.github/workflows/` (rule 17) or `AGENTS.md` (do not edit this copy).
3. Do **not** hardcode credentials or widen MCP folder confinement without human approval; do **not** treat `agent_folders` (`"confined": false`) as a security boundary.
4. Do **not** merge a PR that fails the repository gates: `cargo fmt --check`, `cargo clippy -p <crate> --all-targets -- -D warnings`, `cargo nextest run -p <crate>` (or `cargo test -p <crate>`), `cargo xtask layers`, `cargo xtask assets`; `cargo xtask wasm` for L0–L4; `cargo xtask ci` for milestones.
5. Do **not** couple trend-scraping or LLM calls into the real-time render loop (`render::render_sequence`, `gpu::GpuCompositor`, `ui-egui` frame workers).
6. Do **not** ship silent-failure fallbacks that swallow errors and produce corrupted MP4s; return typed `Result`, surface errors in `Session::log`, and route unrepairable jobs to `needs_human_review`.
7. Do **not** add a dependency whose licence is not on `standards/licences.md` without a merged RFC (rule 26); do **not** copy another product's code, assets or wording or read GPL/LGPL/AGPL source (rule 23).
8. Do **not** delete, weaken, `#[ignore]` or skip tests to make a check pass (rule 31).
9. Do **not** open a duplicate of an equal or better PR — check #5367, #5431, #1977, #7372 and #4289 first (rules 5, 34).

## 5. Twelve-phase gate map (adapted to repository reality)

| Phase | New isolated scope | Exit gate | Rollback |
|---|---|---|---|
| 0 — Baseline lock | `docs/ai/BASELINE.md` | Toolchain + `cargo xtask ci` baseline recorded; zero source edits | Delete doc |
| 1 — Audit | `docs/ai/ARCHITECTURE_AUDIT.md` | Every adapter seam cites verified path + symbol (done; §10 UNVERIFIED register open) | Delete doc |
| 2 — AI-EDL v1 | `schemas/ai-edl/v1.schema.json`, `crates/ai-edl`, layer registration | Valid/invalid fixtures, round-trip, canonical ordering, old-version rejection | Revert crate + 2 registration lines |
| 3 — Adapter & dry-run | `crates/ai-bridge` | Golden fixture: dry-run command plan matches expected `Session::execute` outcome; zero core edits | Revert crate |
| 4 — Deterministic prepass | `crates/ai-signals` | Pauses/fillers/loudness on sample WAV/MP4 fixture; 0 LLM calls; reuses `edit::transcript` & `audio-dsp` | Revert crate |
| 5 — Presets & tones | `crates/ai-presets` | Identical transcript → measurably distinct preset parameters (relations, not magic numbers) | Revert crate |
| 6 — Long-form planner | `crates/ai-planner` | Synthetic 30-min transcript → merged AI-EDL with 0 schema/overlap violations | Revert crate |
| 7 — B-roll & ducking | `crates/ai-media` | Verified voice headroom via `ducking::duck_keyframes`; 0 unlicensed asset slots | Revert crate + assets |
| 8 — Trend agent | `apps/ai-daemon` (or `crates/ai-trend`) | Schema-valid daily brief with mock provider tests + human approval queue | Revert crate |
| 9 — Batch runner | `crates/ai-queue`, `apps/ai-daemon` | Simulated mid-render kill resumes from last checkpoint | Revert crate |
| 10 — QA & repair | `crates/ai-qa` | Injected defect suite caught ≥95%; max 2 repair retries; no silent fallback | Revert crate |
| 11 — MCP / tool surface | New tools gated behind #4289 confinement | End-to-end smoke call → verified artifact bundle with confined roots | Disable tools / revert |
| 12 — Hardening | Docs, load/security tests, release tag (approval required) | Soak test, runbooks verified, approved tag cut | Do not tag |

**Milestone order note:** Phase 0 must close the UNVERIFIED build baseline *before* Phase 2 opens a code PR. Phase 11 depends on upstream #4289 (or an equivalent fail-closed implementation in our own daemon). Phases 8 and 12 require explicit human approval before any network publish or tag.

## 6. Licensing, attribution and clean room

- Dual-licensed `MIT OR Apache-2.0`; contributions carry the project licence (`CONTRIBUTING.md`).
- `LICENSE-APACHE` §4(b) requires modified files to carry prominent notices stating they were changed. New blueprint files carry a header comment stating creation date and that no upstream file was modified; future PRs touching an existing file must add a prominent modification notice in that file.
- `NOTICE` records the ArtCraft trademark carve-out (`docs/brand/LICENSE-brand.txt`); do not reuse brand marks in generated assets without permission.
- Every asset/fixture must be our own work or allowed by `standards/clean-room.md`, with provenance in a `.attribution` sidecar and `ATTRIBUTION.md` (`cargo xtask assets`). Prefer synthetic fixtures generated by `cargo xtask fixtures` into `target/fixtures/`; keep large corpora out of Git (`AGENTS.md` "Corpora and fixtures").
- Fonts belong in `storytold/craft-fonts`, not here (rule 25). New Rust dependencies require a licence check against `standards/licences.md` (rule 26); no Python runtime is introduced.

## 7. Definition of "done" for the programme

1. `cargo xtask ci` green on every milestone PR, with changed-crate checks named explicitly in the PR description.
2. `git diff --stat` shows zero edits to core crates beyond the two layer-registration lines.
3. All AI-EDL outputs are schema-valid and bounded before any `Session::execute`; dry-run diffs are golden-tested.
4. QA report is generated for every rendered artifact; failures route to `needs_human_review` with an audit trail, never to silent fallback.
5. MCP tools refuse to start or call without confined read/write roots (rule 18), and no secret appears in code, logs, fixtures or prompts.
