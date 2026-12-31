//! Typed failure taxonomy for AI-EDL v1 (blueprint 02 §7).

use std::fmt;

use serde::{Deserialize, Serialize};

/// Stable error codes used by the validator and the repair budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EdlCode {
    /// Malformed JSON, unknown field, bad enum/interp, wrong type.
    ESchema,
    /// Negative, non-finite, out-of-duration ticks or unresolved track alias.
    EBounds,
    /// Overlapping non-blend ranges or duplicate keyframes/ops.
    ECollision,
    /// Unresolved B-roll URI, caption style or font path.
    EAssetMissing,
    /// Attempt to edit a forbidden path or core crate.
    ECoreMutation,
    /// Locked track, brand-safety, unlicensed asset or unapproved publish.
    EPolicy,
    /// `source_project.sha256` differs from the current session.
    EStaleProject,
    /// Post-render QA assertion failed.
    EQa,
}

impl EdlCode {
    /// Whether a bounded LLM repair is permitted for this code (blueprint 02 §7).
    pub fn repairable(self) -> bool {
        matches!(self, Self::ESchema | Self::EBounds | Self::ECollision | Self::EQa)
    }

    /// Maximum repair attempts for this code.
    pub fn retry_budget(self) -> u8 {
        match self {
            Self::ESchema | Self::EBounds | Self::ECollision => 1,
            Self::EQa => 2,
            _ => 0,
        }
    }
}

impl fmt::Display for EdlCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::ESchema => "E_SCHEMA",
            Self::EBounds => "E_BOUNDS",
            Self::ECollision => "E_COLLISION",
            Self::EAssetMissing => "E_ASSET_MISSING",
            Self::ECoreMutation => "E_CORE_MUTATION",
            Self::EPolicy => "E_POLICY",
            Self::EStaleProject => "E_STALE_PROJECT",
            Self::EQa => "E_QA",
        };
        f.write_str(s)
    }
}

/// One structured validation finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub code: EdlCode,
    /// JSON Pointer to the offending value (RFC 6901).
    pub path: String,
    /// Offending operation id, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub op_id: Option<String>,
    pub message: String,
    pub repairable: bool,
    pub retry_budget_remaining: u8,
}

impl ValidationIssue {
    pub fn new(code: EdlCode, path: impl Into<String>, op_id: Option<String>, message: impl Into<String>) -> Self {
        Self {
            code,
            path: path.into(),
            op_id,
            message: message.into(),
            repairable: code.repairable(),
            retry_budget_remaining: code.retry_budget(),
        }
    }
}

impl fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {}: {}", self.code, self.path, self.message)
    }
}

/// Library error type; no panicking paths.
#[derive(Debug)]
pub enum EdlError {
    Json(serde_json::Error),
    Validation(Vec<ValidationIssue>),
    Patch(String),
    Canonical(String),
}

impl fmt::Display for EdlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "invalid AI-EDL JSON: {e}"),
            Self::Validation(issues) => match issues.first() {
                Some(first) => write!(f, "AI-EDL validation failed with {} issue(s); first: {first}", issues.len()),
                None => f.write_str("AI-EDL validation failed"),
            },
            Self::Patch(m) => write!(f, "invalid RFC 6902 patch: {m}"),
            Self::Canonical(m) => write!(f, "unsupported canonical form: {m}"),
        }
    }
}

impl std::error::Error for EdlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(e) => Some(e),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for EdlError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

/// Convenience result alias.
pub type Result<T> = std::result::Result<T, EdlError>;

impl EdlError {
    /// All issues, if this is a validation error.
    pub fn issues(&self) -> Vec<ValidationIssue> {
        match self {
            Self::Validation(issues) => issues.clone(),
            Self::Json(e) => vec![ValidationIssue::new(EdlCode::ESchema, "", None, e.to_string())],
            Self::Patch(m) => vec![ValidationIssue::new(EdlCode::ESchema, "", None, m.clone())],
            Self::Canonical(m) => vec![ValidationIssue::new(EdlCode::ESchema, "", None, m.clone())],
        }
    }

    /// Primary error code used by the repair router.
    pub fn code(&self) -> EdlCode {
        match self {
            Self::Json(_) | Self::Patch(_) | Self::Canonical(_) => EdlCode::ESchema,
            Self::Validation(issues) => issues.first().map_or(EdlCode::ESchema, |i| i.code),
        }
    }
}
