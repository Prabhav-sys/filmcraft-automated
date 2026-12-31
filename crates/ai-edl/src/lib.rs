// Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI-EDL v1 blueprint; no upstream source file was modified.
//! # filmcraft-ai-edl
//!
//! AI-EDL v1: the strict, versioned contract between LLM proposal and deterministic
//! FilmCraft execution. All times are exact integer [`filmcraft_time::Tick`]s
//! (`254_016_000_000` ticks/second); there are no millisecond or floating-point
//! timestamps in this crate.
//!
//! This is an *agent intent* document, deliberately distinct from the CMX 3600 EDL
//! in `crates/interchange/src/edl.rs`. It is never written into `.fcproj`, so
//! reverting the AI layer requires no project migration.
//!
//! ```text
//! parse_and_validate(json) -> AiEdlV1 -> canonical_json / diff / apply_repair_patch
//! ```
//!
//! Pure Rust, no I/O, no panics in library paths.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable))]

pub mod canonical;
pub mod diff;
pub mod error;
pub mod types;
pub mod validate;

#[cfg(test)]
mod tests;

pub use canonical::{apply_repair_patch, canonical_bytes, canonical_json, canonical_value, PatchOp};
pub use diff::{apply_diff, contract_intact, diff, operation_at};
pub use error::{EdlCode, EdlError, Result, ValidationIssue};
pub use types::{
    AiEdlV1, Aspect, AudioDuck, AudioGain, CaptionBlock, DeleteRange, EdlKind, Format, GainMode, Interpolation, OpId, Operation, Profile, QaPolicy,
};
pub use types::{SchemaV1, Sha256Hex, SourceMedia, SourceProject, Split, Tone, TrackAlias, ZoomKeyframe};
pub use validate::{parse_and_validate, validate};

/// Re-export for callers working in exact ticks.
pub use filmcraft_time::Tick;
