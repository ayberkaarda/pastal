//! Reads garment patterns from DXF files (AAMA and ASTM D6673 conventions).
//!
//! The reader is strict about reporting and tolerant about everything else:
//! whatever is not used ends up in the report, with its line number in the
//! file. The layer map is described in `docs/formats/dxf.md`.

mod document;
mod entity;
mod import;
mod piece;
mod report;
mod tags;
mod text;

pub use entity::EntityError;
pub use import::{ImportOutcome, import_dxf};
pub use report::{
    Answers, DxfError, Encoding, FileInfo, ImportReport, RejectReason, Rejected, Unit, UnitChoice,
    UnitProblem, UnitQuestion, UnitSource, UnknownLines, Warning, WarningKind,
};

/// Largest accepted file in bytes.
pub const MAX_BYTES: usize = 64 << 20;
/// Largest number of entities in a file, vertices included.
pub const MAX_ENTITIES: usize = 1_000_000;
/// Largest number of points in a file after curves were flattened.
pub const MAX_POINTS: usize = 4_000_000;
/// Largest number of points of one cut line.
pub const MAX_OUTLINE_POINTS: usize = 20_000;
/// Largest number of separate lines, notches, holes and texts of one piece.
pub const MAX_PARTS: usize = 5_000;
/// Largest distance between a curve and its segments in millimetres.
const CHORD_ERROR: f64 = 0.05;
