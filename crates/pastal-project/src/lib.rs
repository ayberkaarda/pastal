//! The work on one order, without a window: reading patterns, decisions,
//! cloth, planning, nesting, editing, and saving.
//!
//! The desktop shell only passes calls on. Everything that a screen shows comes
//! from [`view`], in millimetres.

mod editor;
mod error;
mod import;
mod jobs;
mod library;
mod output;
mod session;
pub mod view;

pub use editor::{Direction, Edit};
pub use error::ProjectError;
pub use jobs::{NestError, PlanJob, PlanResult, SearchJob, SearchResult};
pub use library::{Created, Library};
pub use output::{Printed, report_file};
pub use session::Session;
