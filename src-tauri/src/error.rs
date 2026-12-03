//! A single, serialisable error type for every Tauri command.
//!
//! `code` is a stable machine-readable identifier the frontend can branch on;
//! `message` is a user-facing sentence; `hint` optionally says what to do next.

use crate::models::FieldIssue;
use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Field-level validation problems, for `INVALID_INPUT`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub issues: Vec<FieldIssue>,
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.to_string(), message: message.into(), hint: None, issues: Vec::new() }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn not_found(id: &str) -> Self {
        Self::new("NOT_FOUND", format!("No application with id \"{id}\" exists."))
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("INVALID_INPUT", message)
    }

    /// An `INVALID_INPUT` error carrying every issue; the message is the first
    /// error's.
    pub fn from_issues(issues: Vec<FieldIssue>) -> Self {
        let message = issues
            .iter()
            .find(|i| i.severity == crate::models::Severity::Error)
            .map(|i| i.message.clone())
            .unwrap_or_else(|| "Some fields need attention.".into());
        Self { issues, ..Self::invalid(message) }
    }

    pub fn busy() -> Self {
        Self::new("BUSY", "Another build is running.").with_hint("Wait for it to finish, or cancel it.")
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        Self::new("IO", err.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        Self::new("SERIALIZATION", err.to_string())
    }
}

impl From<tauri::Error> for AppError {
    fn from(err: tauri::Error) -> Self {
        Self::new("TAURI", err.to_string())
    }
}
