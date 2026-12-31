<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# AI Layer Change Log

Append-only progress log for the AI/automation extension. Each change gets its own section (never rewrite a previous entry); per `AGENTS.md` rule 19, parallel PRs should add a fragment file instead of editing this log when they land concurrently.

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

## 2026-12-31 — Phase 2 (partial): AI-EDL v1 JSON Schema and golden fixtures

- **Branch:** `arena/58161310-filmcraft-automated` (from `14bd005` on `main`).
- **Added:** `schemas/ai-edl/v1.schema.json` (extracted verbatim from `docs/blueprint/02` §3), `schemas/ai-edl/README.md`, `schemas/ai-edl/fixtures/valid/` (3 documents), `schemas/ai-edl/fixtures/invalid/` (18 documents, one broken rule each).
- **Core edits:** none. No `Cargo.toml`, `Cargo.lock`, `xtask`, `.github/workflows/`, crate source or asset changed. No `crates/ai-edl` yet.
- **Checks run:** schema passes the draft 2020-12 meta-schema; all 3 valid fixtures are accepted; all 18 invalid fixtures are rejected, each by the keyword named in `schemas/ai-edl/README.md`. Checked with the Python `jsonschema` package in a scratch directory outside the repo (the checker is not committed, since the blueprint forbids introducing a Python runtime).
- **Checks NOT run:** `cargo fmt --check`, `cargo clippy`, `cargo nextest`, `cargo xtask layers`, `cargo xtask ci`. The authoring sandbox has no Rust toolchain: `rustc`/`cargo` are absent, and `static.rust-lang.org` and `crates.io` are unreachable. Phase 0 baseline lock is still open.
- **Still open for Phase 2:** the `crates/ai-edl` Rust validator, canonical serializer, RFC 6902 diff, `LAYERS` registration and the `docs/architecture.md` §1 row.
- **Manual verification steps:** on a machine with Rust ≥ 1.95 and an MSVC/system linker, run `cargo fmt --check && cargo xtask layers && cargo xtask ci`, then record results in `docs/ai/BASELINE.md`.

