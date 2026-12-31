//! Strict Rust types for AI-EDL v1 (blueprint 02 §2–§3).
//!
//! All time values are [`filmcraft_time::Tick`] (254 016 000 000 ticks/second).
//! No millisecond or floating-point timestamps exist in this contract.

use std::collections::BTreeSet;

use filmcraft_time::Tick;
use serde::{Deserialize, Serialize};

/// Constant marker: only `"ai-edl"` deserialises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdlKind {
    #[serde(rename = "ai-edl")]
    AiEdl,
}

/// Constant version marker: only `"1.0.0"` deserialises; unknown versions are `E_SCHEMA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SchemaV1 {
    #[serde(rename = "1.0.0")]
    V1,
}

/// Operation identifier matching `^op_[0-9]{1,9}$`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OpId(pub String);

impl OpId {
    pub fn is_valid(&self) -> bool {
        let rest = self.0.strip_prefix("op_");
        match rest {
            Some(digits) => !digits.is_empty() && digits.len() <= 9 && digits.bytes().all(|b| b.is_ascii_digit()),
            None => false,
        }
    }
}

/// Logical track alias (`"V1"`, `"A1"`, `"C1"`, or a numeric id as text).
/// Path separators and `..` are rejected so an op can never encode a filesystem path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TrackAlias(pub String);

impl TrackAlias {
    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
            && self.0.len() <= 64
            && !self.0.contains("..")
            && self.0.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
    }
}

/// Lowercase 64-digit hex SHA-256 digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Sha256Hex(pub String);

impl Sha256Hex {
    pub fn is_valid(&self) -> bool {
        self.0.len() == 64 && self.0.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    ShortRetention,
    LongEducational,
    PodcastMulticam,
    DocCinematic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aspect {
    #[serde(rename = "16:9")]
    Ratio16_9,
    #[serde(rename = "9:16")]
    Ratio9_16,
    #[serde(rename = "1:1")]
    Ratio1_1,
    #[serde(rename = "4:5")]
    Ratio4_5,
    #[serde(rename = "2.39:1")]
    Ratio2_39_1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Energetic,
    Calm,
    Authoritative,
    Conversational,
    Documentary,
}

/// Interpolation names accepted by `effects.setParam` / `effects.addKeyframe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Interpolation {
    #[serde(rename = "linear")]
    Linear,
    #[serde(rename = "bezier")]
    Bezier,
    #[serde(rename = "autoBezier")]
    AutoBezier,
    #[serde(rename = "continuousBezier")]
    ContinuousBezier,
    #[serde(rename = "hold")]
    Hold,
    #[serde(rename = "easeIn")]
    EaseIn,
    #[serde(rename = "easeOut")]
    EaseOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GainMode {
    Set,
    Adjust,
    NormalizeMax,
    NormalizeAll,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceProject {
    pub name: String,
    pub sha256: Sha256Hex,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceMedia {
    pub uri: String,
    pub duration_ticks: Tick,
    pub fps: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub format: Format,
    pub aspect: Aspect,
    pub tone: Tone,
}

fn default_lufs_tolerance() -> f64 {
    1.5
}

fn default_max_patch_ops() -> u32 {
    8
}

fn default_caption_coverage_min_ratio() -> f64 {
    0.97
}

fn default_sample_frames_per_minute() -> u32 {
    2
}

fn default_black_luma_relation_min() -> f64 {
    0.02
}

fn default_frozen_audio_variance_min() -> f64 {
    1e-8
}

fn default_duck_headroom_db() -> f64 {
    12.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QaPolicy {
    pub target_lufs: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_true_peak_dbtp: Option<f64>,
    pub max_retries: u8,
    pub require_captions: bool,
    #[serde(default = "default_lufs_tolerance")]
    pub lufs_tolerance: f64,
    #[serde(default = "default_max_patch_ops")]
    pub max_patch_ops: u32,
    #[serde(default = "default_caption_coverage_min_ratio")]
    pub caption_coverage_min_ratio: f64,
    #[serde(default = "default_sample_frames_per_minute")]
    pub sample_frames_per_minute: u32,
    #[serde(default = "default_black_luma_relation_min")]
    pub black_luma_relation_min: f64,
    #[serde(default = "default_frozen_audio_variance_min")]
    pub frozen_audio_variance_min: f64,
    #[serde(default = "default_duck_headroom_db")]
    pub duck_headroom_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Operation {
    DeleteRange(DeleteRange),
    Split(Split),
    CaptionBlock(CaptionBlock),
    ZoomKeyframe(ZoomKeyframe),
    AudioGain(AudioGain),
    AudioDuck(AudioDuck),
}

impl Operation {
    pub fn op_id(&self) -> &OpId {
        match self {
            Self::DeleteRange(o) => &o.op_id,
            Self::Split(o) => &o.op_id,
            Self::CaptionBlock(o) => &o.op_id,
            Self::ZoomKeyframe(o) => &o.op_id,
            Self::AudioGain(o) => &o.op_id,
            Self::AudioDuck(o) => &o.op_id,
        }
    }

    pub fn track(&self) -> &TrackAlias {
        match self {
            Self::DeleteRange(o) => &o.track,
            Self::Split(o) => &o.track,
            Self::CaptionBlock(o) => &o.track,
            Self::ZoomKeyframe(o) => &o.track,
            Self::AudioGain(o) => &o.track,
            Self::AudioDuck(o) => &o.track,
        }
    }

    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::DeleteRange(o) => o.reason.as_deref(),
            Self::Split(o) => o.reason.as_deref(),
            Self::CaptionBlock(o) => o.reason.as_deref(),
            Self::ZoomKeyframe(o) => o.reason.as_deref(),
            Self::AudioGain(o) => o.reason.as_deref(),
            Self::AudioDuck(o) => o.reason.as_deref(),
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::DeleteRange(_) => "delete_range",
            Self::Split(_) => "split",
            Self::CaptionBlock(_) => "caption_block",
            Self::ZoomKeyframe(_) => "zoom_keyframe",
            Self::AudioGain(_) => "audio_gain",
            Self::AudioDuck(_) => "audio_duck",
        }
    }

    /// Inclusive tick interval occupied by this operation, for collision checks.
    pub fn span(&self) -> Option<(Tick, Tick)> {
        match self {
            Self::DeleteRange(o) => Some((o.start_ticks, o.end_ticks)),
            Self::Split(o) => Some((o.at_ticks, o.at_ticks)),
            Self::CaptionBlock(o) => Some((o.start_ticks, o.end_ticks)),
            Self::ZoomKeyframe(o) => Some((o.at_ticks, o.at_ticks)),
            Self::AudioGain(_) => None,
            Self::AudioDuck(o) => Some((o.start_ticks, o.end_ticks)),
        }
    }

    /// Canonical sort key: `(track, start_ticks, op_kind, op_id)` (blueprint 02 §8).
    pub fn canonical_key(&self) -> (&TrackAlias, Tick, &'static str, &OpId) {
        let start = self.span().map_or(Tick::ZERO, |(s, _)| s);
        (self.track(), start, self.kind_name(), self.op_id())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteRange {
    pub op_id: OpId,
    pub track: TrackAlias,
    pub start_ticks: Tick,
    pub end_ticks: Tick,
    pub ripple: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Split {
    pub op_id: OpId,
    pub track: TrackAlias,
    pub at_ticks: Tick,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub all_tracks: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptionBlock {
    pub op_id: OpId,
    pub track: TrackAlias,
    pub start_ticks: Tick,
    pub end_ticks: Tick,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoomKeyframe {
    pub op_id: OpId,
    pub track: TrackAlias,
    pub at_ticks: Tick,
    pub scale: f64,
    pub interp: Interpolation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioGain {
    pub op_id: OpId,
    pub track: TrackAlias,
    pub db: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<GainMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioDuck {
    pub op_id: OpId,
    pub track: TrackAlias,
    pub start_ticks: Tick,
    pub end_ticks: Tick,
    pub target_db: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_ticks: Option<Tick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// The top-level AI-EDL v1 document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiEdlV1 {
    pub kind: EdlKind,
    pub schema_version: SchemaV1,
    pub job_id: String,
    pub source_project: SourceProject,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_media: Option<SourceMedia>,
    pub profile: Profile,
    #[serde(default)]
    pub operations: Vec<Operation>,
    pub qa_policy: QaPolicy,
}

impl AiEdlV1 {
    /// All distinct op ids in document order.
    pub fn op_ids(&self) -> Vec<&OpId> {
        self.operations.iter().map(Operation::op_id).collect()
    }

    /// Set of op ids, for patch guards.
    pub fn op_id_set(&self) -> BTreeSet<&OpId> {
        self.operations.iter().map(Operation::op_id).collect()
    }

    /// Sequence duration bound from `source_media`, when present.
    pub fn duration_bound(&self) -> Option<Tick> {
        self.source_media.as_ref().map(|m| m.duration_ticks)
    }
}
