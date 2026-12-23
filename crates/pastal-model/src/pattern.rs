//! Pattern pieces as they are used in the whole program.

use pastal_geom::{Outline, Point, Rotation, Um};
use serde::{Deserialize, Serialize};

/// How often a piece is needed for one garment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quantity {
    /// Copies in the drawn shape.
    pub as_drawn: u32,
    /// Copies in the mirrored shape.
    pub mirrored: u32,
}

/// Where the direction of the grain line comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grain {
    /// The pattern has a grain line.
    Drawn,
    /// The pattern has none. The x axis is used until the user confirms it.
    Assumed,
}

/// The shape of a notch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotchKind {
    /// A slit without width, or a symmetrical V if it has a width.
    SlitOrV,
    /// A slit with a bar at its end.
    T,
    /// A rectangle.
    Castle,
    /// A V with one side perpendicular to the outline.
    Check,
    /// A rectangle that ends in a half circle.
    U,
}

/// A small cut that shows how pieces are matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notch {
    /// The shape.
    pub kind: NotchKind,
    /// The base point.
    pub at: Point,
    /// The direction of the cut, if the pattern states one.
    pub direction: Option<Rotation>,
    /// How far the cut goes into the piece.
    pub depth: Um,
    /// The width of the cut.
    pub width: Um,
}

/// A hole that marks a position inside a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrillHole {
    /// The centre.
    pub at: Point,
    /// The diameter; zero if the pattern does not state one.
    pub diameter: Um,
}

/// The meaning of a line inside a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineKind {
    /// A mark, for example for a pocket. Not cut.
    Internal,
    /// Cut inside the piece.
    Cutout,
    /// Where to stitch.
    Sew,
    /// Runs along a stripe of the fabric.
    Stripe,
    /// Runs along a bar of a check.
    Plaid,
}

/// A line inside a piece.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InnerLine {
    /// The meaning.
    pub kind: LineKind,
    /// The points; curves are already flattened.
    pub points: Vec<Point>,
    /// Whether the last point is connected to the first one.
    pub closed: bool,
}

/// One piece in one size. The grain line runs along x.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternPiece {
    /// The name in the pattern file.
    pub name: String,
    /// The size, if the file states one.
    pub size: Option<String>,
    /// The fabric that the piece is cut from, if the file states one.
    pub material: Option<String>,
    /// Copies per garment.
    pub quantity: Quantity,
    /// The cut line.
    pub outline: Outline,
    /// Whether the direction was drawn or assumed.
    pub grain: Grain,
    /// Notches on the outline.
    pub notches: Vec<Notch>,
    /// Drill holes.
    pub drill_holes: Vec<DrillHole>,
    /// Lines inside the piece.
    pub lines: Vec<InnerLine>,
    /// Points that have to meet a stripe. Only y counts.
    pub stripe_points: Vec<Point>,
    /// Points that have to meet a bar of a check. Only x counts.
    pub plaid_points: Vec<Point>,
    /// All texts that have no meaning for the program.
    pub notes: Vec<String>,
}
