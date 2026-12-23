//! Everything that can go wrong, with stable names for the translation.

use std::{collections::BTreeMap, io};

use pastal_geom::OutlineError;
use pastal_io::{
    dxf::DxfError,
    output::{HpglError, PdfError},
};
use pastal_model::OrderError;
use pastal_planner::PlanError;
use pastal_solver::SolveError;
use pastal_store::StoreError;
use thiserror::Error;

use crate::jobs::NestError;

/// Why something could not be done.
#[derive(Debug, Error)]
pub enum ProjectError {
    /// The pattern file cannot be read.
    #[error(transparent)]
    Import(#[from] DxfError),
    /// The file has no usable piece.
    #[error("the file has no usable piece")]
    NoPieces,
    /// A value is outside its range.
    #[error("{field} has to be between {min} and {max}")]
    Input {
        /// Which value.
        field: &'static str,
        /// The smallest accepted value.
        min: f64,
        /// The largest accepted value.
        max: f64,
    },
    /// The answer does not belong to the question.
    #[error("this answer does not fit")]
    Answer,
    /// Decisions about the patterns are missing.
    #[error("{0} decisions about the patterns are missing")]
    OpenQuestions(usize),
    /// There is no such piece, plan, marker or placement.
    #[error("there is no such item")]
    Unknown,
    /// The project was changed while a job was running.
    #[error("the order was changed in the meantime")]
    Changed,
    /// The plan belongs to an earlier state of the order.
    #[error("the plan is out of date")]
    Outdated,
    /// The marker breaks a rule, so nothing may be made from it.
    #[error("the marker breaks {0} rules")]
    NotValid(usize),
    /// The file for a printer or plotter cannot be made.
    #[error(transparent)]
    Print(#[from] PdfError),
    /// The finished plotter file cannot be read back.
    #[error(transparent)]
    Plot(#[from] HpglError),
    /// A locked piece was to be moved.
    #[error("the piece is locked")]
    Locked,
    /// No marker can be made.
    #[error(transparent)]
    Nest(#[from] NestError),
    /// No plan can be made.
    #[error("no plan can be made: {0}")]
    Plan(PlanError<()>),
    /// A piece cannot be turned.
    #[error(transparent)]
    Outline(#[from] OutlineError),
    /// The project file cannot be used.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The folder of the projects cannot be used.
    #[error(transparent)]
    Folder(#[from] io::Error),
    /// Another window of the program is open.
    #[error("the program is already running")]
    AlreadyOpen,
}

impl From<PlanError<NestError>> for ProjectError {
    fn from(error: PlanError<NestError>) -> Self {
        match error {
            PlanError::Marker(error) => Self::Nest(error),
            PlanError::Empty => Self::Plan(PlanError::Empty),
            PlanError::Limits => Self::Plan(PlanError::Limits),
            PlanError::TableTooShort(size) => Self::Plan(PlanError::TableTooShort(size)),
            PlanError::Impossible => Self::Plan(PlanError::Impossible),
            PlanError::Model(text) => Self::Plan(PlanError::Model(text)),
        }
    }
}

impl ProjectError {
    /// A stable name. Every name has a text in the translation files.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Import(error) => match error {
                DxfError::NotDxf => "import_not_dxf",
                DxfError::Binary => "import_binary",
                DxfError::Dwg => "import_dwg",
                DxfError::BadGroupCode { .. } => "import_bad_group_code",
                DxfError::TooLarge => "import_too_large",
            },
            Self::NoPieces => "import_no_pieces",
            Self::Input { .. } => "input_range",
            Self::Answer => "answer_does_not_fit",
            Self::OpenQuestions(_) => "open_questions",
            Self::Unknown => "unknown_item",
            Self::Changed => "changed_meanwhile",
            Self::Outdated => "plan_outdated",
            Self::NotValid(_) => "marker_not_valid",
            Self::Print(_) | Self::Plot(_) => "output_failed",
            Self::Locked => "piece_locked",
            Self::Nest(NestError::Order(error)) => match error {
                OrderError::Shrinkage => "order_shrinkage",
                OrderError::Outline { .. } => "order_outline",
                OrderError::UnknownSize(_) => "order_unknown_size",
                OrderError::Unpaired { .. } => "order_unpaired",
                OrderError::OddCount { .. } => "order_odd_count",
                OrderError::TooLarge => "order_too_large",
                OrderError::Spec(_) => "order_contradiction",
            },
            Self::Nest(NestError::Solve(error)) => match error {
                SolveError::Empty => "nest_empty",
                SolveError::DoesNotFit { .. } => "nest_does_not_fit",
                SolveError::NoCommonDirection { .. } => "nest_no_common_direction",
                SolveError::NoMatch { .. } => "nest_no_match",
                SolveError::Locked => "nest_locked",
                SolveError::Shape => "nest_shape",
                SolveError::Cancelled => "cancelled",
                SolveError::Invalid(_) => "nest_invalid",
            },
            Self::Plan(error) => match error {
                PlanError::Empty => "plan_empty",
                PlanError::Limits => "plan_limits",
                PlanError::TableTooShort(_) => "plan_table_too_short",
                PlanError::Impossible => "plan_impossible",
                PlanError::Model(_) | PlanError::Marker(()) => "plan_model",
            },
            Self::Outline(_) => "outline",
            Self::Store(error) => match error {
                StoreError::Newer { .. } => "file_newer",
                StoreError::NotAProject => "file_not_a_project",
                StoreError::Damaged(_) => "file_damaged",
                StoreError::Database(_) | StoreError::File(_) => "file_io",
            },
            Self::Folder(_) => "file_io",
            Self::AlreadyOpen => "already_open",
        }
    }

    /// Values for the translated text. Pieces are given by their number.
    #[must_use]
    pub fn details(&self) -> BTreeMap<String, String> {
        let mut details = BTreeMap::new();
        let mut add = |key: &str, value: String| {
            details.insert(key.to_owned(), value);
        };
        match self {
            Self::Import(DxfError::BadGroupCode { line }) => add("line", line.to_string()),
            Self::Input { field, min, max } => {
                add("field", (*field).to_owned());
                add("min", min.to_string());
                add("max", max.to_string());
            }
            Self::OpenQuestions(count) | Self::NotValid(count) => {
                add("count", count.to_string());
            }
            Self::Print(error) => add("reason", error.to_string()),
            Self::Plot(error) => add("reason", error.to_string()),
            Self::Nest(NestError::Order(error)) => match error {
                OrderError::Outline { piece, .. } | OrderError::Unpaired { piece } => {
                    add("piece", piece.to_string());
                }
                OrderError::OddCount { piece, size } => {
                    add("piece", piece.to_string());
                    add("size", size.clone());
                }
                OrderError::UnknownSize(size) => add("size", size.clone()),
                _ => {}
            },
            Self::Nest(NestError::Solve(
                SolveError::DoesNotFit { piece } | SolveError::NoMatch { piece },
            )) => add("piece", piece.0.to_string()),
            Self::Plan(PlanError::TableTooShort(size)) => add("size", size.clone()),
            Self::Store(StoreError::Newer { found }) => add("found", found.to_string()),
            Self::Store(error) => add("reason", error.to_string()),
            Self::Folder(error) => add("reason", error.to_string()),
            _ => {}
        }
        details
    }
}
