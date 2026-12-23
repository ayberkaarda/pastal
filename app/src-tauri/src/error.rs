//! The error shape that every command returns to the user interface.

use std::collections::BTreeMap;

use serde::Serialize;
use ts_rs::TS;

/// A failed command. The interface translates `message_key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CommandError {
    /// Stable identifier for programs, for example `project.newer_version`.
    pub code: String,
    /// Key of the user-facing text in the translation files.
    pub message_key: String,
    /// Values that the translated text may show.
    pub details: BTreeMap<String, String>,
}
