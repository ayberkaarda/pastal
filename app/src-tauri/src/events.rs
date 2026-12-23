//! What the shell tells the user interface without being asked.

use pastal_project::view::{MarkerView, OrderView, SearchPreview};
use serde::Serialize;
use serde_json::{Value, to_value};
use ts_rs::TS;

use crate::error::CommandError;

/// A pattern file is held over the window. The payload is a boolean.
pub const FILE_HOVER: &str = "file://hover";
/// A pattern file was dropped. The payload is a [`DroppedFile`].
pub const FILE_DROPPED: &str = "file://dropped";
/// Planning goes on. The payload is a [`PlanProgress`].
pub const PLAN_PROGRESS: &str = "plan://progress";
/// Planning ended. The payload is a [`PlanFinished`].
pub const PLAN_FINISHED: &str = "plan://finished";
/// A search goes on. The payload is a [`SearchProgress`].
pub const NESTING_PROGRESS: &str = "nesting://progress";
/// A search found a shorter marker. The payload is a [`SearchPreview`].
pub const NESTING_IMPROVED: &str = "nesting://improved";
/// A search ended. The payload is a [`SearchFinished`].
pub const NESTING_FINISHED: &str = "nesting://finished";
/// The order was saved or could not be saved. The payload is a [`Saved`].
pub const PROJECT_SAVED: &str = "project://saved";

/// A file that was dropped on the window.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct DroppedFile {
    /// Its name without the folder.
    pub file_name: String,
}

/// How far planning is.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct PlanProgress {
    /// Markers that were tried.
    pub tried: u32,
}

/// The end of planning.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct PlanFinished {
    /// The order with its plans.
    pub order: Option<OrderView>,
    /// Why there are no plans.
    pub error: Option<CommandError>,
}

/// How far a search is.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SearchProgress {
    /// The number of the marker.
    pub marker: u32,
    /// Seconds since the start.
    pub elapsed: f64,
    /// Seconds that were asked for.
    pub seconds: u32,
}

/// The end of a search.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SearchFinished {
    /// The marker. It is the old one if nothing shorter was found.
    pub marker: Option<MarkerView>,
    /// Why there is no marker.
    pub error: Option<CommandError>,
}

/// The result of saving.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Saved {
    /// Milliseconds since 1970.
    #[ts(type = "number")]
    pub at: i64,
    /// Why the order could not be saved. The changes are still in memory.
    pub error: Option<CommandError>,
}

/// Payloads of the events, for the shell.
#[derive(Debug, Clone)]
pub enum Event {
    /// See [`FILE_HOVER`].
    FileHover(bool),
    /// See [`FILE_DROPPED`].
    FileDropped(DroppedFile),
    /// See [`PLAN_PROGRESS`].
    PlanProgress(PlanProgress),
    /// See [`PLAN_FINISHED`].
    PlanFinished(Box<PlanFinished>),
    /// See [`NESTING_PROGRESS`].
    SearchProgress(SearchProgress),
    /// See [`NESTING_IMPROVED`].
    SearchImproved(SearchPreview),
    /// See [`NESTING_FINISHED`].
    SearchFinished(Box<SearchFinished>),
    /// See [`PROJECT_SAVED`].
    Saved(Saved),
}

impl Event {
    /// The name and the payload for the user interface.
    ///
    /// # Errors
    ///
    /// Fails if the payload cannot be written as JSON.
    pub fn to_message(&self) -> serde_json::Result<(&'static str, Value)> {
        Ok(match self {
            Self::FileHover(over) => (FILE_HOVER, to_value(over)?),
            Self::FileDropped(file) => (FILE_DROPPED, to_value(file)?),
            Self::PlanProgress(progress) => (PLAN_PROGRESS, to_value(progress)?),
            Self::PlanFinished(finished) => (PLAN_FINISHED, to_value(finished)?),
            Self::SearchProgress(progress) => (NESTING_PROGRESS, to_value(progress)?),
            Self::SearchImproved(preview) => (NESTING_IMPROVED, to_value(preview)?),
            Self::SearchFinished(finished) => (NESTING_FINISHED, to_value(finished)?),
            Self::Saved(saved) => (PROJECT_SAVED, to_value(saved)?),
        })
    }
}
