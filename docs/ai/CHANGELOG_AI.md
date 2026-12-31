<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# AI Layer Change Log

Append-only progress log for the AI/automation extension. Each change gets its own section (never rewrite a previous entry); per `AGENTS.md` rule 19, parallel PRs should add a fragment file instead of editing this log when they land concurrently.

## 2026-12-31 — Phase 2: `crates/ai-edl` (AI-EDL v1 crate)

- **Branch:** `arena/885f1e96-filmcraft-automated`, based on `origin/main` (`14bd005`, Phase 0 baseline green).
- **Added:** `crates/ai-edl/` (`filmcraft-ai-edl`, L5): strict typed `AiEdlV1` on `filmcraft_time::Tick`, semantic validator with `E_*` taxonomy, canonical serializer, RFC 6902 repair-patch guards, operation-level diff, unit tests and `tests/it/` golden suite (11 fixtures).
- **Registration:** one line in `xtask/src/main.rs::LAYERS`, one row in `docs/architecture.md` §1.
- **Core edits:** none other than the two registration entries.
- **Checks run in authoring sandbox:** JSON syntax and structural golden-fixture validation; source review.
- **Checks NOT run:** `cargo fmt --check`, `cargo clippy -p filmcraft-ai-edl --all-targets -- -D warnings`, `cargo nextest run -p filmcraft-ai-edl`, `cargo xtask layers`, `cargo xtask ci` — Rust toolchain unavailable here; run these on the Phase 0 baseline machine before merging.

## 2026-12-31 — Phase 0 baseline template & AI-EDL v1 schema (docs/schemas only)

- **Branch:** `arena/885f1e96-filmcraft-automated` (from `f2b67a2` on `main`, after PR #3 merged).
- **Added:** `docs/ai/BASELINE.md` (unfilled Phase 0 gate template), `schemas/ai-edl/v1.schema.json` (JSON Schema draft 2020-12 for AI-EDL v1), `schemas/ai-edl/examples/valid_full.json` (canonical tick-based example fixture).
- **Core edits:** none. No Rust crate, `Cargo.toml`, `Cargo.lock`, workflow or `AGENTS.md` modified.
- **Checks run:** JSON syntax + structural validation of schema and example against declared op definitions, required fields and interpolation enum; Apache-2.0 §4(b) notice check on all `docs/ai/` files. No failures.
- **Checks NOT run:** all Rust/ffmpeg gates — toolchain unavailable in this sandbox; `docs/ai/BASELINE.md` remains explicitly unfilled.
- **Next:** run the Phase 0 commands from `docs/blueprint/08-testing-security-and-runbooks.md` §5a on a developer machine, fill `docs/ai/BASELINE.md`, then open the Phase 2 `crates/ai-edl` PR.

## 2026-12-31 — Blueprint & Phase 1 audit (docs only)

- **Branch:** `arena/6f06595e-filmcraft-automated` (from `fe83bce` on `main`).
- **Added:** `docs/ai/ARCHITECTURE_AUDIT.md`, `docs/ai/CHANGELOG_AI.md`, `docs/blueprint/README.md`, `docs/blueprint/00-*.md` … `docs/blueprint/08-*.md`.
- **Core edits:** none. No `Cargo.toml`, `.mcp.json`, `AGENTS.md`, crate source, workflow or asset changed.
- **Checks run:** repository inspection and upstream issue/PR state lookup (`gh api`, `gh search prs`).
- **Checks NOT run:** `cargo fmt --check`, `cargo clippy`, `cargo nextest`, `cargo xtask ci` — Rust toolchain and ffmpeg are absent in the authoring sandbox. Phase 0 baseline lock remains open.
- **Key findings:** exact `Tick` time base (`254_016_000_000`/s); CMX 3600 EDL already in `crates/interchange/src/edl.rs`; most deterministic audio/text prepass primitives already in `filmcraft-edit::transcript` and `filmcraft-audio-dsp`; `Session::execute` + `Session::edit_group` is the adapter seam; MCP root-confinement flags do not exist yet ([#4289](https://github.com/storytold/filmcraft/issues/4289), open); new L5 crates require registration in `xtask/src/main.rs::LAYERS` and `docs/architecture.md` §1.
- **Manual VS Code verification steps (pending toolchain):**
  1. `git diff --stat` — confirm only `docs/ai/` and `docs/blueprint/` appear.
  2. `cargo fmt --check && cargo xtask layers && cargo xtask ci` — confirm baseline green before Phase 2.
  3. Inspect `docs/ai/ARCHITECTURE_AUDIT.md` §9 conflict table with a maintainer before creating any implementation PR.
