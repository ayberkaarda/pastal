//! The error shape that every command returns to the user interface.

use std::collections::BTreeMap;

use pastal_project::ProjectError;
use serde::Serialize;
use ts_rs::TS;

/// A failed command. The interface translates `message_key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CommandError {
    /// Stable identifier for programs, for example `file_newer`.
    pub code: String,
    /// Key of the user-facing text in the translation files.
    pub message_key: String,
    /// Values that the translated text may show.
    pub details: BTreeMap<String, String>,
}

impl From<ProjectError> for CommandError {
    fn from(error: ProjectError) -> Self {
        let code = error.code();
        tracing::warn!(code, %error, "a command failed");
        Self {
            code: code.to_owned(),
            message_key: format!("error_{code}"),
            details: error.details(),
        }
    }
}
