<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# FilmCraft AI Automation Blueprint (100× Extension)

A 9-part engineering specification for adding an agentic editing layer to FilmCraft **without editing the existing editor core**. Every path, symbol, command id and constraint is grounded in the read-only audit at [../ai/ARCHITECTURE_AUDIT.md](../ai/ARCHITECTURE_AUDIT.md) (baseline `fe83bce`, 2026-12-31).

## Reading order

| File | Contents |
|---|---|
| [00-executive-summary-and-contract.md](00-executive-summary-and-contract.md) | Vision, ROI model, reconciled Do/Don't contract, licensing & attribution, phase gates |
| [01-system-architecture-and-boundaries.md](01-system-architecture-and-boundaries.md) | Five planes mapped to L0–L6, crate isolation, layer registration, MCP alignment, cost controls |
| [02-edl-schema-and-compiler-spec.md](02-edl-schema-and-compiler-spec.md) | AI-EDL v1 JSON Schema (ticks), op semantics, command mapping, conflicts, failure taxonomy, diff |
| [03-audio-intelligence-and-prepass.md](03-audio-intelligence-and-prepass.md) | Deterministic signals: VAD/pauses, fillers, word alignment, BS.1770 loudness, duck envelopes |
| [04-presets-tones-and-longform-planner.md](04-presets-tones-and-longform-planner.md) | Format × tone matrices, compiled preset parameters, 15–90+ min chunking math, merge rules |
| [05-trend-agent-and-asset-pipeline.md](05-trend-agent-and-asset-pipeline.md) | Topic scoring, dedup, brand safety, licensing ledger, B-roll ranking, ducking, clean room |
| [06-batch-queue-and-headless-execution.md](06-batch-queue-and-headless-execution.md) | Job state machine, idempotency, backoff, checkpoints, crash recovery, quotas, manifest |
| [07-qa-gates-and-self-healing-loops.md](07-qa-gates-and-self-healing-loops.md) | Defect taxonomy, assertions, `QA_REPORT.json`, bounded RFC 6902 repair, defect suite |
| [08-testing-security-and-runbooks.md](08-testing-security-and-runbooks.md) | Golden suites, CI gates, security review, incident playbooks, rollback drills, VS Code loop |

## Status and honesty notes

- This is a **specification**, not an implementation. No workspace crate, `Cargo.toml`, `Cargo.lock`, `.github/workflows/` or core source file was modified to create it.
- Build and test commands were **not run** in the authoring sandbox (`cargo`, `rustc`, `ffmpeg` unavailable). `docs/ai/ARCHITECTURE_AUDIT.md` §10 lists every UNVERIFIED item; close those before opening implementation PRs.
- Several elements of the originating master roadmap required adaptation to `AGENTS.md` (tick time base, CMX 3600 EDL collision, Rust-only apps, layer registration, MCP root confinement #4289). All adaptations are tabulated in the audit §9 and in document 00 §4.
- Change history for the AI layer: [../ai/CHANGELOG_AI.md](../ai/CHANGELOG_AI.md).
