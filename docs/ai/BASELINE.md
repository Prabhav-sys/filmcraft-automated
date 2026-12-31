<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# Phase 0 — Build & Test Baseline Lock

> **Template status: UNFILLED — no checks recorded, none claimed as passed.**
> Fill this in on a developer machine with the Rust 1.95+ toolchain and ffmpeg before opening Phase 2 (`crates/ai-edl`).
> Template source: `docs/blueprint/08-testing-security-and-runbooks.md` §5a.

## Environment

| Field | Value |
|---|---|
| OS / arch | `PENDING` (`uname -a`) |
| `rustc --version` | `PENDING` (expected ≥ 1.95) |
| `cargo --version` | `PENDING` |
| `cargo nextest --version` | `PENDING` (expected ≥ 0.9.150, `.config/nextest.toml`) |
| `ffmpeg -version` / `ffprobe -version` | `PENDING` |
| Commit checked | `f2b67a299dfd6584b0391ffb8a8bad3a074e5472` (`main`, blueprint merged) |
| Branch | `PENDING` |
| `Cargo.lock` sha256 | `PENDING` (`sha256sum Cargo.lock`) |
| `craft-libs` rev | `cdc0c31a0585ae0f2d9fe5b9409499134720c44f` (from `Cargo.toml`) |
| `CRAFT_FONTS_DIR` | `PENDING` (unset or path) |

## Gate results (all `PENDING` — do not report as passed until run)

| Command | Result | Notes / log link |
|---|---|---|
| `cargo fmt --check` | `PENDING` | |
| `cargo clippy --workspace --all-targets -- -D warnings` | `PENDING` | |
| `cargo nextest run --workspace` | `PENDING` | doctests: `cargo test --doc` |
| `FILMCRAFT_REQUIRE_ORACLES=1 cargo test --workspace` | `PENDING` | CI oracle gate |
| `cargo xtask layers` | `PENDING` | |
| `cargo xtask assets` | `PENDING` | |
| `cargo xtask wasm` | `PENDING` | |
| `cargo xtask ci` | `PENDING` | |

**Known failures on untouched baseline:** `PENDING`. Per `AGENTS.md` rule 36, a failure that also happens on `main` is not the AI layer's failure to fix — record it here and link the `main` run in the PR.

## UNVERIFIED register closure (from `docs/ai/ARCHITECTURE_AUDIT.md` §10)

- [ ] Toolchain and full `cargo xtask ci` baseline recorded above.
- [ ] CI toolchain commit / `storytold/craft-common-actions` version noted.
- [ ] `craft_asr::transcribe::Transcriber` trait signatures checked against `craft-libs` at `cdc0c31a...` before writing any ASR adapter.
- [ ] `docs/ui-parity.md` Headless reach checked for any GUI-only workflow the AI layer plans to automation-drive.
- [ ] Open upstream AI PRs #5367, #5431, #1977, #7372 reviewed for prior art (`AGENTS.md` rules 5, 34).
- [ ] #4289 (`--automation-read-root` / `--automation-write-root`) status checked before Phase 11.

## Notes

No source file was modified for Phase 0. Once the gates are green and this file is filled, Phase 2 (`crates/ai-edl` + `schemas/ai-edl/v1.schema.json`) may open its PR using the template in `docs/blueprint/08-testing-security-and-runbooks.md` §5b.
