//! What the reader found, what it repaired and what it could not use.

use std::collections::BTreeMap;

use pastal_geom::{CleanError, Point, Um};
use pastal_model::PatternPiece;
pub use pastal_model::Unit;
use thiserror::Error;

use super::EntityError;

/// Why a file cannot be read at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DxfError {
    /// The file does not start like a DXF file.
    #[error("this is not a DXF file")]
    NotDxf,
    /// The binary form of DXF.
    #[error("binary DXF files are not supported; export the pattern as ASCII DXF")]
    Binary,
    /// A DWG file, often renamed.
    #[error("this is a DWG file; export the pattern as ASCII DXF")]
    Dwg,
    /// A line that has to hold a group code holds something else.
    #[error("line {line} is not a group code")]
    BadGroupCode {
        /// Line number, counted from one.
        line: u32,
    },
    /// The file is over one of the limits.
    #[error("the file is too large")]
    TooLarge,
}

/// How the unit was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitSource {
    /// The file states it.
    File,
    /// The user answered a [`UnitQuestion`].
    User,
}

/// What the user decided about a file. It overrides what the file says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answers {
    /// The unit of all lengths.
    pub unit: Option<Unit>,
    /// The meaning of lines on layers that the format does not define. Lines
    /// on other unknown layers are not used.
    pub layers: BTreeMap<String, UnknownLines>,
}

/// The meaning of lines on an unknown layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnknownLines {
    /// Marks inside the piece. They are not cut.
    Marks,
    /// Cut inside the piece.
    Cutouts,
}

/// Why the unit has to be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitProblem {
    /// The file does not state a unit.
    Missing,
    /// The pattern text and the file header disagree.
    Contradiction {
        /// The unit in the pattern text.
        text: Unit,
        /// The unit in the file header.
        header: Unit,
    },
    /// The largest piece would have an impossible size.
    Implausible {
        /// The stated unit.
        stated: Unit,
    },
}

/// The size of the largest piece under one unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitChoice {
    /// The unit.
    pub unit: Unit,
    /// Extent along x in millimetres.
    pub length_mm: f64,
    /// Extent along y in millimetres.
    pub width_mm: f64,
}

/// A question that only the user can answer.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitQuestion {
    /// Why it is asked.
    pub problem: UnitProblem,
    /// The block with the largest piece.
    pub block: String,
    /// The size of that piece under every unit.
    pub choices: Vec<UnitChoice>,
}

/// How the text of the file was decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// UTF-8 or plain ASCII.
    Utf8,
    /// The code page that the file names.
    CodePage(&'static str),
    /// The file names no code page, so the Turkish one was used.
    AssumedTurkish,
}

/// Facts about the whole file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    /// The name of the style.
    pub style: Option<String>,
    /// The size that the pattern was drawn in.
    pub sample_size: Option<String>,
    /// The program that wrote the file.
    pub author: Option<String>,
    /// The unit of all lengths in the file.
    pub unit: Unit,
    /// Who stated the unit.
    pub unit_source: UnitSource,
    /// How the text was decoded.
    pub encoding: Encoding,
    /// Texts about the whole style that the program does not use.
    pub notes: Vec<String>,
}

/// Something the user should know about.
#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    /// The block it belongs to; `None` for the whole file.
    pub block: Option<String>,
    /// Line number in the file, counted from one.
    pub line: u32,
    /// What it is.
    pub kind: WarningKind,
}

/// Kinds of warnings.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum WarningKind {
    /// The file stops before its end mark.
    #[error("the file ends too early; pieces may be missing")]
    Truncated,
    /// A code page was named that is not known.
    #[error("the code page {0} is not known; names may look wrong")]
    UnknownCodePage(String),
    /// No code page was named, and the text is not UTF-8.
    #[error("the file does not name its code page; Turkish was assumed")]
    AssumedCodePage,
    /// A section that DXF does not define.
    #[error("the section {0} is not known and was skipped")]
    UnknownSection(String),
    /// The file has a rule table for other sizes.
    #[error("the file refers to the grade rule table {0}; only the drawn size was read")]
    GradingNotApplied(String),
    /// Drawing elements that belong to no piece.
    #[error("{count} elements on layer {layer} belong to no piece")]
    OutsidePieces {
        /// The layer.
        layer: String,
        /// How many.
        count: usize,
    },
    /// A piece is placed that is not defined.
    #[error("the file places the piece {0}, but does not define it")]
    MissingBlock(String),
    /// A piece is placed in another size than it is defined.
    #[error("the file places the piece with a scale; the original size was read")]
    ScaledPlacement,
    /// Elements on a layer without a known meaning.
    #[error("{count} elements on the unknown layer {layer} were not used")]
    UnknownLayer {
        /// The layer.
        layer: String,
        /// How many.
        count: usize,
    },
    /// An element that cannot be used.
    #[error("a {entity} on layer {layer} was not used: {reason}")]
    ElementSkipped {
        /// The name of the element in the file.
        entity: String,
        /// The layer.
        layer: String,
        /// Why.
        reason: EntityError,
    },
    /// An element that has no meaning on its layer.
    #[error("a {entity} has no meaning on layer {layer} and was not used")]
    Meaningless {
        /// The name of the element in the file.
        entity: String,
        /// The layer.
        layer: String,
    },
    /// The piece has no name text.
    #[error("the piece has no name; the block name was used")]
    MissingName,
    /// Neither the piece nor the file states a size.
    #[error("the piece has no size")]
    MissingSize,
    /// The piece has no quantity text.
    #[error("the piece has no quantity; one was assumed")]
    MissingQuantity,
    /// The quantity text cannot be read.
    #[error("the quantity {0:?} cannot be read; one was assumed")]
    BadQuantity(String),
    /// The same text is given twice with different values.
    #[error("the text {key} is given twice; {ignored:?} was not used")]
    RepeatedText {
        /// The name of the value.
        key: &'static str,
        /// The value that was not used.
        ignored: String,
    },
    /// Another piece has the same name and size.
    #[error("another piece has the same name and size")]
    DuplicatePiece,
    /// The piece has no usable grain line.
    #[error("the piece has no grain line; the x axis was assumed")]
    MissingGrain,
    /// The piece has more than one grain line.
    #[error("the piece has {0} grain lines; the first one was used")]
    SeveralGrainLines(usize),
    /// A gap in the cut line was closed.
    #[error("a gap of {gap} in the cut line was closed")]
    GapClosed {
        /// Where, in the coordinates of the piece.
        at: Point,
        /// How wide it was.
        gap: Um,
    },
    /// Repeated points were removed from the cut line.
    #[error("{0} repeated points were removed from the cut line")]
    RepeatedPoints(usize),
    /// A notch is not on the cut line.
    #[error("a notch is {distance} away from the cut line")]
    NotchOffOutline {
        /// Where.
        at: Point,
        /// How far away.
        distance: Um,
    },
    /// A half piece was completed along its mirror line.
    #[error("the piece was drawn as a half and was completed along the mirror line")]
    Unfolded,
}

/// A block that did not become a piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Rejected {
    /// The name of the block.
    pub block: String,
    /// Line number in the file, counted from one.
    pub line: u32,
    /// Why.
    pub reason: RejectReason,
}

/// Why a block is not usable as a piece.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum RejectReason {
    /// The file ends inside the block.
    #[error("the file ends inside this piece")]
    Incomplete,
    /// There is nothing on the layer of the cut line.
    #[error("the piece has no cut line")]
    NoOutline,
    /// A part of the cut line cannot be read.
    #[error("a part of the cut line cannot be read (line {line}): {reason}")]
    DamagedOutline {
        /// Line number in the file.
        line: u32,
        /// Why.
        reason: EntityError,
    },
    /// The cut line is not a single closed line.
    #[error(transparent)]
    Outline(CleanError),
    /// The mirror line does not lie on the cut line.
    #[error("the mirror line does not lie on the cut line")]
    MirrorLine,
    /// The block contains other blocks.
    #[error("the piece contains other blocks, which the format does not allow")]
    NestedBlock,
    /// The piece is over one of the limits.
    #[error("the piece has too many points or parts")]
    TooComplex,
}

/// The result of an import.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportReport {
    /// Facts about the file.
    pub file: FileInfo,
    /// Usable pieces in file order.
    pub pieces: Vec<PatternPiece>,
    /// The block of every piece, in the same order.
    pub blocks: Vec<String>,
    /// Everything that was assumed, repaired or left out.
    pub warnings: Vec<Warning>,
    /// Blocks that did not become a piece.
    pub rejected: Vec<Rejected>,
}
