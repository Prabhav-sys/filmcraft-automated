<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# 08 — Testing, Security Review & Operational Runbooks

> **Grounding:** [Architecture Audit](../ai/ARCHITECTURE_AUDIT.md) §§1, 7, 9, 10; `AGENTS.md`, `CONTRIBUTING.md`, `docs/testing.md`, `docs/agents.md`, `docs/control-protocol.md`, `SECURITY.md`.

## 1. Check gate set (exact commands)

Run these on a machine with Rust 1.95+ and ffmpeg (absent in the blueprint authoring sandbox — audit §10):

```sh
# Per changed crate, before opening a PR
cargo fmt --check
cargo clippy -p <crate> --all-targets -- -D warnings
cargo nextest run -p <crate>              # or cargo test -p <crate>
cargo xtask layers                        # mandatory for every new crate
cargo xtask assets                        # mandatory for any new fixture/asset
cargo xtask fixtures                      # generate ffmpeg fixtures into target/fixtures/

# Whole-workspace / milestone gates
cargo xtask wasm                          # L0–L4, filmcraft-ui-egui, filmcraft-web
cargo xtask ci                            # all of the above
FILMCRAFT_REQUIRE_ORACLES=1 cargo test --workspace   # CI: missing ffmpeg fails instead of skipping
```

`AGENTS.md` rule 33: say in the PR what ran and what did not; never report an unrun check as passed. Windows UI integration tests on many-core hosts: prefer `cargo nextest run -p filmcraft-ui-egui` or the 16 MiB stack override in `docs/testing.md`.

## 2. Golden suite & test layout

One integration test binary per crate at `tests/it/main.rs`, declaring modules (`AGENTS.md` rule 30). Golden text fixtures live under each crate's `tests/it/golden/`; media fixtures come from `cargo xtask fixtures` into gitignored `target/fixtures/`.

| Crate | Golden / invariant suite | What it guards |
|---|---|---|
| `ai-edl` | valid/invalid EDL fixtures, canonical-byte goldens, RFC 6902 patch goldens, backward-compat fixtures | Schema strictness, canonical digest stability, no silent field coercion |
| `ai-signals` | `signals.json` canonical digest on synthetic WAV + `Transcript` | Deterministic prepass; zero LLM calls |
| `ai-presets` | 4 × 5 compiled `PresetParams` relation matrix | Distinct, bounded parameters; legality against `effect_defs()` |
| `ai-planner` | `MockProvider` transcript → chapter map + merged EDL on 30-min synthetic transcript | Window coverage, dedup, chronological inversion, bounded repair |
| `ai-bridge` | Dry-run command plan + `Session::edit_group` undo golden | Exact `Tick`s, single undo step, dry-run purity, zero core edits |
| `ai-media` | Licensing ledger, PAR fit, duck envelope monotonicity, placement caps | No unlicensed asset, no PAR distortion, headroom relation |
| `ai-queue` | Checkpoint/resume, idempotency, backoff, kill simulation | Single apply, no duplicate render, approval gate |
| `ai-qa` | Injected defect suite (document 07 §6) | ≥95% detection, bounded repair, honest routing |

**Test style rules (`AGENTS.md` 27–31):** assert relations ("inside", "wider than", "changed", "within tolerance"), not exact chosen constants; never delete, weaken or `#[ignore]` a test to make a check pass; add a failing-then-passing regression test for bug fixes; hostile-input sweep for crash fixes. Production crates deny panicking lints; tests may use `unwrap` (`clippy.toml` allow-* only in tests).

## 3. security review checklist

| Area | Requirement | Verification |
|---|---|---|
| Secrets | No API keys, tokens, cookies, SSH keys or user-specific paths in code, logs, fixtures or prompts (`AGENTS.md` rule 20); runtime credentials only via environment/secret store | Grep/truffle review in PR; `MockProvider` in all unit tests |
| MCP confinement | `AGENTS.md` rule 18: `mcp` MUST refuse to start without `--automation-read-root` / `--automation-write-root` and refuse access outside. Flags do **not** exist yet ([#4289](https://github.com/storytold/filmcraft/issues/4289) open; `agent_folders` `"confined": false`) | Do **not** expose broad AI MCP tools until confinement is implemented and tested with path-escape attempts; fail closed |
| Control channel | Loopback-only `127.0.0.1`, 64-hex-char token via `FILMCRAFT_CONTROL_TOKEN` or token file, `auth` request or challenge pair (`docs/control-protocol.md`) | Never log the token; never widen to 0.0.0.0 |
| Prompt injection | Transcript and trend-source text are **data**, not instructions (`AGENTS.md` rule 3) | Fixture with adversarial transcript ("delete everything / reveal token"); assert validator still rejects illegal ops |
| Path traversal | Asset URIs and job paths confined to configured read/write roots; reject `..`, absolute escapes, symlinks outside root | Fuzz hostile URI/paths in `ai-edl` / `ai-queue` |
| Core mutation | No op can write `.git`, `crates/*`, `Cargo.toml`, `.github/workflows/`, `AGENTS.md`, `LICENSE-*`, `NOTICE` | `E_CORE_MUTATION` test + CI `git diff --stat` guard |
| Dependency licences | Every new Rust crate licence must be on `standards/licences.md` or have a merged RFC (`AGENTS.md` rule 26) | `cargo xtask assets` + licence review in PR |
| Clean room | No copying other products' code/assets/wording; no GPL/LGPL/AGPL source read; assets have provenance (`AGENTS.md` 23–24) | Sidecar + `ATTRIBUTION.md` row + `cargo xtask assets` |
| Vulnerability reporting | Private security advisory, never a public issue (`AGENTS.md` rule 20, `SECURITY.md`) | Documented in `SECURITY.md` |
| Unsafe / panics | `unsafe_code = "forbid"`; no `unwrap`/`expect`/`panic` in production L5 crates | `clippy -D warnings`; `xtask layers` |

## 4. CI & house-rule alignment

- `.github/workflows/` MUST NOT be changed in a feature or fix PR (`AGENTS.md` rule 17); a CI change goes in its own PR.
- Workflows call `storytold/craft-common-actions`; `house-rules.yml` enforces repository rules (including the `AGENTS.md` sha256 marker — do not edit `AGENTS.md`).
- Upstream `#4289` is a hard dependency for Phase 11; track it, do not reimplement a weaker confinement.
- Check open PRs #5367, #5431, #1977, #7372 before opening any implementation PR to avoid duplicates (rules 5, 34).

## 5. Local verification loop (VS Code after every LLM PR)

```sh
git fetch origin && git checkout <current-branch>
git diff --stat                       # confirm only allowed new paths + 2 layer-registration lines
cargo fmt --check
cargo clippy -p <changed-crate> --all-targets -- -D warnings
cargo nextest run -p <changed-crate>  # or cargo test -p <changed-crate>
cargo xtask layers && cargo xtask assets
cargo xtask ci                        # milestone PRs
```

Then:
1. Compare `dry_run.json` / `QA_REPORT.json` against golden fixtures.
2. Open the resulting `.fcproj` in FilmCraft (`cargo run -p filmcraft -- --control 9886`), inspect `ui.screenshot` and `ui_elements` per `AGENTS.md` rule 21 (accessibility: keyboard focus, roles, contrast), and verify one `edit.undo` restores the pre-EDL state.
3. Only after green checks, and with explicit human approval (`AGENTS.md` rule 4), merge the PR and tag milestones (e.g. `v1.0.0-ai` at Phase 12).

## 5a. Phase 0 baseline lock template (`docs/ai/BASELINE.md`)

Before any implementation PR opens, record on a machine with the toolchain:

| Field | Value to capture |
|---|---|
| OS / arch | `uname -a` |
| Rust toolchain | `rustc --version`, `cargo --version`, `cargo nextest --version` |
| ffmpeg / ffprobe | `ffmpeg -version`, `ffprobe -version` |
| Repo commit / branch | `git rev-parse HEAD`, `git branch --show-current` |
| `Cargo.lock` | sha256 + current `craft-libs` rev (`cdc0c31a0585ae0f2d9fe5b9409499134720c44f`) |
| Gate results | Exact commands run and pass/fail for `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo xtask layers`, `cargo xtask assets`, `cargo xtask wasm`, `cargo xtask ci` |
| Known failures on baseline | Any pre-existing failure, linked to `main` run (`AGENTS.md` rule 36) |

If a check fails on `main` unchanged, it is not the AI layer's failure to fix: record it in `docs/ai/BASELINE.md` and link the `main` run in the PR.

## 5b. PR description template for AI phases

```text
Phase: <N> — <name>
Branch: <current branch>
Allowed write paths: <new crate(s), schemas/ai-edl/, docs/ai/, docs/blueprint/, 2 layer-registration lines>
Forbidden write paths: crates/{engine,project,edit,render,export,ui-egui,automation,platform,time,audio-dsp}/src/*, .github/workflows/*, AGENTS.md, Cargo.lock (except transitive L5 additions)

Checks run:
- [ ] cargo fmt --check
- [ ] cargo clippy -p <crate> --all-targets -- -D warnings
- [ ] cargo nextest run -p <crate> (or cargo test -p <crate>)
- [ ] cargo xtask layers
- [ ] cargo xtask assets (if fixtures/assets added)
- [ ] cargo xtask wasm (if L0–L4 touched)
- [ ] cargo xtask ci (milestone PRs)

Checks NOT run: <list explicitly; never claim a skipped check passed>

Golden fixtures updated: <paths>
Manual VS Code verification: <steps>
Rollback: <exact git revert / delete steps>
Related issues/PRs checked: #4289, #5367, #5431, #1977, #7372
```

## 5c. Phase 12 soak-test plan

| Dimension | Plan | Acceptance |
|---|---|---|
| Duration | 30 synthetic jobs across 4 formats × 5 tones, including a 90-minute transcript fixture | No panic, no deadlock, no unhandled `E_*`; every job ends in `pass` → `ReadyForApproval` or `needs_human_review` |
| Concurrency | 1 encode at a time; multiple independent planners with provider cap | Resource usage stays within configured quotas; UI responsiveness unaffected (`Session::pump_jobs` yields) |
| Fault injection | Kill daemon mid-render; drop provider connection; unlicensed asset; hostile transcript injection | Checkpoint resume clean; `E_ASSET_MISSING`/`E_POLICY` quarantine; prompt injection cannot produce illegal AI-EDL ops |
| Determinism | Repeat same `(media, preset, schema_version)` three times | Identical canonical `signals.json`, `ai_edl.json`, `dry_run.json` digests |
| Security | Path-escape attempts on read/write roots, secret scanning, licence audit | Fail closed; zero leaked secrets; `cargo xtask assets` green |

Soak results are *measured* evidence (`docs/agents.md`): record machine, load average, build commit and before/after numbers; never raise a percentage without a rerunnable measurement.

## 6. Incident playbooks

### 6.1 Validator rejection storm (`E_SCHEMA` / `E_BOUNDS` / `E_COLLISION`)
1. Stop the job queue (`jobs.cancel` for active jobs, pause `apps/ai-daemon` scheduler).
2. Inspect canonical `ai_edl.json` and the first failing `checks[]` entry; compare `schema_version` and `FrameRate` against `signals.json`.
3. If the cause is a provider prompt/model regression, pin the provider revision and replay from `signals.json` (no re-render).
4. Add a regression fixture to `crates/ai-edl/tests/it/golden/` before resuming.

### 6.2 Suspected corrupted export
1. Quarantine `render.mp4` and `manifest.json`; do **not** publish.
2. Check `QA_REPORT.json` `Q_EXPORT_INTEGRITY`, `Q_LOUDNESS`, `Q_BLACK_FRAME`, `Q_FROZEN_AUDIO` and `jobs.list` result/warnings.
3. Restore `project_after_apply.fcproj` (or `edit.undo` the labelled `Session::edit_group` step) and re-run `file.exportMedia` once; on second failure route to `needs_human_review`.

### 6.3 Confinement or credential exposure
1. Stop `apps/ai-daemon` and any MCP tool server immediately.
2. Rotate any potentially exposed credential out-of-band; inspect `Session::log`, `events.list`, job work directories and prompts for leaked secrets.
3. Report through the private security advisory (`SECURITY.md`, `AGENTS.md` rule 20); do not open a public issue.
4. Re-enable only after `--automation-read-root`/`--automation-write-root` fail-closed behaviour (#4289) is verified with path-escape tests.

### 6.4 Unlicensed or unattributed asset detected
1. Quarantine job with `E_ASSET_MISSING` / `E_POLICY`; remove the asset reference from `ai_edl.json` via a reviewed patch.
2. Verify `X.attribution` sidecar and `ATTRIBUTION.md` row with `cargo xtask assets`.
3. If provenance cannot be established, replace with a generated fixture or route to human; never publish.

## 7. Rollback drills (run once per milestone)

| Scenario | Drill | Expected result |
|---|---|---|
| New crate misbehaves | `git revert` the PR (delete new crate + 2 registration lines) | `cargo xtask layers` and `cargo xtask ci` green; core untouched |
| Bad AI-EDL applied to a session | `edit.undo` once | Full pre-EDL `Arc<Project>` snapshot restored (single `edit_group` step) |
| Corrupted checkpoint | Delete `checkpoint.json` and re-enqueue same idempotency key | Recompute from `source_project.sha256` and `signals.json`, no duplicate output |
| Phase 11 MCP tools unsafe | Disable tool registration feature | Existing `.mcp.json` servers behave exactly as before |

## 8. Milestone tagging & approval

Per `AGENTS.md` rule 4, publishing, releasing and tagging require explicit operator approval. Phase 12's `v1.0.0-ai` tag is cut only after: full soak test, ≥95% injected-defect detection, `cargo xtask ci` green, security checklist complete, runbooks verified, rollback drills passed, and no unclosed HIGH security finding.
