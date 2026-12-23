//! What the screens show. Lengths are in millimetres, angles in degrees,
//! shares in per cent, and points are `[x, y]`.

use std::collections::{BTreeMap, BTreeSet};

use pastal_geom::{
    Outline, Point, Um,
    validator::{Edge, Marker, MarkerSpec, PieceId, Placement, Violation},
};
use pastal_io::dxf::{UnitProblem, UnitQuestion};
use pastal_model::{
    Answer, FabricForm, LayerUse, LineKind, Nap, PatternPiece, Quantity, Question, Spreading, Unit,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ProjectError;

/// Largest length that a screen may send.
const MAX_MM: f64 = 200_000.0;

pub(crate) fn from_mm(field: &'static str, mm: f64) -> Result<Um, ProjectError> {
    length(field, mm, -MAX_MM, MAX_MM)
}

/// Checks a length from the user.
pub(crate) fn length(field: &'static str, mm: f64, min: f64, max: f64) -> Result<Um, ProjectError> {
    // The comparison is false for values that are not numbers.
    if (min..=max).contains(&mm) {
        Ok(Um((mm * 1_000.0).round() as i64))
    } else {
        Err(ProjectError::Input { field, min, max })
    }
}

/// Checks a whole number.
pub(crate) fn whole(
    field: &'static str,
    value: u32,
    min: u32,
    max: u32,
) -> Result<u32, ProjectError> {
    if (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(ProjectError::Input {
            field,
            min: min.into(),
            max: max.into(),
        })
    }
}

/// Checks a percentage and returns it in hundredths of a per cent.
pub(crate) fn percent(field: &'static str, value: f64, max: f64) -> Result<u16, ProjectError> {
    if (0.0..=max).contains(&value) {
        Ok((value * 100.0).round() as u16)
    } else {
        Err(ProjectError::Input {
            field,
            min: 0.0,
            max,
        })
    }
}

pub(crate) fn point(p: Point) -> [f64; 2] {
    [p.x.to_mm(), p.y.to_mm()]
}

fn outline(outline: &Outline) -> Vec<[f64; 2]> {
    outline.points().iter().copied().map(point).collect()
}

macro_rules! mirrored_enum {
    ($(#[$doc:meta])* $name:ident = $model:ident { $($(#[$variant_doc:meta])* $variant:ident),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
        #[serde(rename_all = "snake_case")]
        #[ts(export)]
        pub enum $name { $($(#[$variant_doc])* $variant),* }

        impl From<$model> for $name {
            fn from(value: $model) -> Self {
                match value { $($model::$variant => Self::$variant),* }
            }
        }

        impl From<$name> for $model {
            fn from(value: $name) -> Self {
                match value { $($name::$variant => Self::$variant),* }
            }
        }
    };
}

mirrored_enum!(
    /// A unit of length in a pattern file.
    UnitName = Unit {
        /// Millimetres.
        Millimetre,
        /// Centimetres.
        Centimetre,
        /// Inches.
        Inch,
    }
);
mirrored_enum!(
    /// What is done with the lines on an unknown layer.
    LayerUseName = LayerUse {
        /// Marks that are not cut.
        Marks,
        /// Cut inside the piece.
        Cutouts,
        /// Not used.
        Ignore,
    }
);
mirrored_enum!(
    /// The form of the cloth on the roll.
    FormName = FabricForm {
        /// One layer in its full width.
        OpenWidth,
        /// A knitted tube.
        Tubular,
    }
);
mirrored_enum!(
    /// Direction of the surface of the cloth.
    NapName = Nap {
        /// Pieces may lie both ways.
        None,
        /// All pieces lie the same way.
        OneWay,
        /// All pieces of one garment lie the same way.
        PerGarment,
    }
);
mirrored_enum!(
    /// How the plies lie on each other.
    SpreadingName = Spreading {
        /// Every ply with the right side up.
        FaceUp,
        /// Right side on right side.
        FaceToFace,
    }
);
mirrored_enum!(
    /// The meaning of a line inside a piece.
    LineName = LineKind {
        /// A mark.
        Internal,
        /// Cut inside the piece.
        Cutout,
        /// Where to stitch.
        Sew,
        /// Along a stripe.
        Stripe,
        /// Along a bar of a check.
        Plaid,
    }
);

/// How far an order has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Stage {
    /// Decisions about the patterns are missing.
    Patterns,
    /// Quantities are missing.
    Cloth,
    /// There is no plan, or it is out of date.
    Plan,
    /// A marker of the chosen plan breaks a rule.
    Marker,
    /// All markers of the chosen plan are valid.
    Ready,
}

/// An order in the list on the first screen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct OrderCard {
    /// Identifies the order.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The pattern file.
    pub file_name: String,
    /// Ordered garments.
    pub garments: u32,
    /// How far it has come.
    pub stage: Option<Stage>,
    /// Missing decisions.
    pub open_questions: u32,
    /// Violations on the markers of the chosen plan.
    pub violations: u32,
    /// Pieces on these markers.
    pub placed: u32,
    /// Files were made from all of these markers.
    pub exported: bool,
    /// Milliseconds since 1970.
    #[ts(type = "number")]
    pub saved_at: i64,
    /// The program ended without closing this order.
    pub interrupted: bool,
    /// Why the file cannot be used, as the code of an error.
    pub problem: Option<String>,
}

/// An earlier state of an order.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct CheckpointView {
    /// Identifies the state.
    #[ts(type = "number")]
    pub id: i64,
    /// Milliseconds since 1970.
    #[ts(type = "number")]
    pub saved_at: i64,
}

/// Why the unit is not certain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum UnitDoubt {
    /// The file does not state a unit.
    Missing,
    /// It states two different ones.
    Contradiction,
    /// The stated unit gives an impossible size.
    Implausible,
}

/// The question for the unit of a file.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct UnitQuestionView {
    /// Why it is asked.
    pub doubt: UnitDoubt,
    /// The block with the largest piece.
    pub block: String,
    /// The size of that piece under each unit.
    pub choices: Vec<UnitChoiceView>,
}

/// One possible unit.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct UnitChoiceView {
    /// The unit.
    pub unit: UnitName,
    /// Length of the largest piece.
    pub length: f64,
    /// Width of the largest piece.
    pub width: f64,
}

impl From<UnitQuestion> for UnitQuestionView {
    fn from(question: UnitQuestion) -> Self {
        Self {
            doubt: match question.problem {
                UnitProblem::Missing => UnitDoubt::Missing,
                UnitProblem::Contradiction { .. } => UnitDoubt::Contradiction,
                UnitProblem::Implausible { .. } => UnitDoubt::Implausible,
            },
            block: question.block,
            choices: question
                .choices
                .into_iter()
                .map(|choice| UnitChoiceView {
                    unit: choice.unit.into(),
                    length: choice.length_mm,
                    width: choice.width_mm,
                })
                .collect(),
        }
    }
}

/// A whole order, without its markers.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct OrderView {
    /// Identifies the order.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The pattern file.
    pub file_name: String,
    /// The unit that the user chose, if the file left it open.
    pub unit: Option<UnitName>,
    /// How far it has come.
    pub stage: Stage,
    /// Missing decisions.
    pub open_questions: u32,
    /// Counts the changes of the pieces. The drawings have to be fetched again
    /// when it changes.
    pub drawings: u32,
    /// The pieces in all sizes. Their position is their number.
    pub pieces: Vec<PieceView>,
    /// Layers that the format does not define.
    pub layers: Vec<LayerView>,
    /// What the import repaired or assumed.
    pub notes: Vec<NoteView>,
    /// What the import could not use.
    pub left_out: Vec<LeftOutView>,
    /// Sizes that can be ordered. A single empty name means that the patterns
    /// have no sizes.
    pub sizes: Vec<String>,
    /// The cloth.
    pub cloth: Cloth,
    /// Ordered garments.
    pub order: Vec<Quantities>,
    /// What the cutting room can do.
    pub room: Room,
    /// The plans, once they were made.
    pub plans: Option<PlansView>,
}

/// A piece.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PieceView {
    /// Its name.
    pub name: String,
    /// Its size.
    pub size: Option<String>,
    /// The cloth in the file.
    pub material: Option<String>,
    /// Copies per garment in the drawn shape.
    pub as_drawn: u32,
    /// Copies per garment in the mirrored shape.
    pub mirrored: u32,
    /// Whether it is cut.
    pub included: bool,
    /// Extent along the grain.
    pub length: f64,
    /// Extent across the grain.
    pub width: f64,
    /// What the user may change.
    pub rules: RulesView,
    /// Missing decisions.
    pub open: Vec<QuestionView>,
    /// Decisions that were made.
    pub answered: Vec<QuestionView>,
}

/// The drawing of a piece.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ShapeView {
    /// The cut line.
    pub outline: Vec<[f64; 2]>,
    /// Lines inside.
    pub lines: Vec<LineView>,
    /// Notches: base point and end of the cut.
    pub notches: Vec<[[f64; 2]; 2]>,
    /// Centres of drill holes.
    pub holes: Vec<[f64; 2]>,
}

impl From<&PatternPiece> for ShapeView {
    fn from(piece: &PatternPiece) -> Self {
        let notches = piece.notches.iter().map(|notch| {
            let direction = notch.direction.map_or(0.0, |d| {
                (f64::from(d.millidegrees()) / 1_000.0).to_radians()
            });
            let depth = notch.direction.map_or(0.0, |_| notch.depth.to_mm());
            let [x, y] = point(notch.at);
            [
                [x, y],
                [x + depth * direction.cos(), y + depth * direction.sin()],
            ]
        });
        Self {
            outline: outline(&piece.outline),
            lines: piece
                .lines
                .iter()
                .map(|line| LineView {
                    kind: line.kind.into(),
                    points: line.points.iter().copied().map(point).collect(),
                    closed: line.closed,
                })
                .collect(),
            notches: notches.collect(),
            holes: piece.drill_holes.iter().map(|h| point(h.at)).collect(),
        }
    }
}

/// A line inside a piece.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LineView {
    /// Its meaning.
    pub kind: LineName,
    /// Its points.
    pub points: Vec<[f64; 2]>,
    /// Whether the last point is connected to the first one.
    pub closed: bool,
}

/// How a piece may lie.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RulesView {
    /// It may also lie across the grain.
    pub any_quarter_turn: bool,
    /// Allowed deviation from the grain in degrees.
    pub max_tilt: f64,
    /// It has to meet the pattern of the cloth.
    pub matched: bool,
    /// It may lie on a flaw, for example because it is hidden.
    pub accepts_flaws: bool,
}

/// A decision about a piece, made or missing.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct QuestionView {
    /// Its number within the piece, for taking an answer back.
    pub number: u32,
    /// What is asked.
    pub kind: QuestionKind,
    /// The place of a gap.
    pub at: Option<[f64; 2]>,
    /// The width of a gap.
    pub gap: Option<f64>,
    /// The answer, if there is one.
    pub answer: Option<PieceAnswer>,
}

/// What is asked about a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum QuestionKind {
    /// Where the grain runs.
    Grain,
    /// Whether a gap in the cut line was closed in the right way.
    Gap,
    /// How often the piece is needed.
    Quantity,
}

impl From<Question> for QuestionKind {
    fn from(question: Question) -> Self {
        match question {
            Question::Grain => Self::Grain,
            Question::Gap { .. } => Self::Gap,
            Question::Quantity => Self::Quantity,
        }
    }
}

/// The answer to a question about a piece.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum PieceAnswer {
    /// The grain line has this angle in the drawing.
    Grain {
        /// Zero is along x.
        degrees: f64,
    },
    /// The gap was closed in the right way.
    GapIsRight,
    /// Copies per garment.
    Quantity {
        /// In the drawn shape.
        as_drawn: u32,
        /// In the mirrored shape.
        mirrored: u32,
    },
    /// The piece is not used.
    LeaveOut,
}

impl From<Answer> for PieceAnswer {
    fn from(answer: Answer) -> Self {
        match answer {
            Answer::Grain(angle) => Self::Grain {
                degrees: f64::from(angle) / 1_000.0,
            },
            Answer::GapIsRight => Self::GapIsRight,
            Answer::Quantity(Quantity { as_drawn, mirrored }) => {
                Self::Quantity { as_drawn, mirrored }
            }
            Answer::LeaveOut => Self::LeaveOut,
        }
    }
}

impl TryFrom<PieceAnswer> for Answer {
    type Error = ProjectError;

    fn try_from(answer: PieceAnswer) -> Result<Self, ProjectError> {
        Ok(match answer {
            PieceAnswer::Grain { degrees } => {
                if !(-360.0..=360.0).contains(&degrees) {
                    return Err(ProjectError::Input {
                        field: "degrees",
                        min: -360.0,
                        max: 360.0,
                    });
                }
                Self::Grain((degrees * 1_000.0).round() as i32)
            }
            PieceAnswer::GapIsRight => Self::GapIsRight,
            PieceAnswer::Quantity { as_drawn, mirrored } => {
                let total = as_drawn.saturating_add(mirrored);
                if !(1..=100).contains(&total) {
                    return Err(ProjectError::Input {
                        field: "quantity",
                        min: 1.0,
                        max: 100.0,
                    });
                }
                Self::Quantity(Quantity { as_drawn, mirrored })
            }
            PieceAnswer::LeaveOut => Self::LeaveOut,
        })
    }
}

/// An unknown layer.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LayerView {
    /// Its name.
    pub name: String,
    /// Elements on it.
    pub elements: u32,
    /// The decision, if there is one.
    pub decision: Option<LayerUseName>,
}

/// A remark of the import.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct NoteView {
    /// The number of the piece it belongs to.
    pub piece: Option<u32>,
    /// Names the text in the translation files.
    pub kind: String,
    /// Values for the text.
    pub values: BTreeMap<String, String>,
}

/// A block that is not used as a piece.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LeftOutView {
    /// Its name in the file.
    pub block: String,
    /// Names the reason in the translation files.
    pub reason: String,
}

/// The cloth and how it is spread.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Cloth {
    /// The form on the roll.
    pub form: FormName,
    /// Full width.
    pub width: f64,
    /// Part that cannot be used on each side.
    pub selvedge: f64,
    /// Direction of the surface.
    pub nap: NapName,
    /// Pattern repeat along the cloth.
    pub repeat_x: Option<f64>,
    /// Pattern repeat across the cloth.
    pub repeat_y: Option<f64>,
    /// Shrinkage along the cloth in per cent.
    pub shrinkage_length: f64,
    /// Shrinkage across the cloth in per cent.
    pub shrinkage_width: f64,
    /// How the plies lie on each other.
    pub spreading: SpreadingName,
    /// The distance that the knife needs between two pieces.
    pub min_gap: f64,
    /// Areas with flaws.
    pub flaws: Vec<FlawArea>,
}

/// An area with a flaw. Coordinates start where the usable width starts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FlawArea {
    /// Start along the cloth.
    pub x: f64,
    /// Start across the cloth.
    pub y: f64,
    /// Extent along the cloth.
    pub length: f64,
    /// Extent across the cloth.
    pub width: f64,
}

/// Garments of one size and colour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Quantities {
    /// The size.
    pub size: String,
    /// The colour.
    pub colour: String,
    /// How many.
    pub quantity: u32,
}

/// What the cutting room can do.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Room {
    /// Plies that the knife can cut at once.
    pub max_plies: u32,
    /// Length of the table.
    pub max_length: f64,
    /// Garments in one marker, at most.
    pub max_garments: u32,
    /// Accepted shortage in per cent.
    pub under: f64,
    /// Accepted surplus in per cent.
    pub over: f64,
    /// Cloth that is lost at both ends of every ply.
    pub end_loss: f64,
    /// The work for one lay, as a length of cloth.
    pub lay_cost: f64,
}

/// The plans of an order.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PlansView {
    /// The best plan first.
    pub plans: Vec<PlanView>,
    /// The number of the chosen plan.
    pub chosen: u32,
    /// The patterns, the cloth or the order changed since.
    pub outdated: bool,
    /// Every possible ratio was considered.
    pub all_ratios: bool,
    /// The plans were proven to be the best ones.
    pub proven: bool,
    /// Ratios that were nested.
    pub nested: u32,
}

/// One plan.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PlanView {
    /// Its lays.
    pub lays: Vec<LayView>,
    /// Cloth in total.
    pub cloth: f64,
    /// The part of it that is lost at the ends of the plies.
    pub end_loss: f64,
    /// Plies in total.
    pub plies: u32,
    /// Plies of the highest lay.
    pub highest: u32,
    /// Garments that are cut.
    pub garments: Vec<Quantities>,
}

/// One lay.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LayView {
    /// The number of its marker. Lays with the same ratio share a marker.
    pub marker: u32,
    /// Garments per size.
    pub ratio: Vec<SizeCount>,
    /// Plies per colour.
    pub plies: Vec<ColourPlies>,
    /// Length of the marker.
    pub length: f64,
    /// The marker is longer than the table.
    pub too_long: bool,
    /// Used share of the cloth in per cent.
    pub efficiency: f64,
    /// Violations on the marker.
    pub violations: u32,
    /// Cloth for this lay.
    pub cloth: f64,
    /// A file for a printer or plotter was made from the marker as it is.
    pub exported: bool,
}

/// Garments of one size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SizeCount {
    /// The size.
    pub size: String,
    /// How many.
    pub count: u32,
}

/// Plies of one colour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ColourPlies {
    /// The colour.
    pub colour: String,
    /// How many.
    pub plies: u32,
}

/// The shapes on a marker, enlarged by the shrinkage. They only change with
/// the patterns and the cloth.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MarkerShapes {
    /// The pieces that are needed.
    pub pieces: Vec<MarkerPiece>,
}

/// A piece on a marker.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MarkerPiece {
    /// Its number.
    pub piece: u32,
    /// Its name.
    pub name: String,
    /// Its size.
    pub size: Option<String>,
    /// The drawing.
    pub shape: ShapeView,
    /// Directions that are allowed, in degrees.
    pub directions: Vec<f64>,
    /// Allowed deviation from them in degrees.
    pub max_tilt: f64,
    /// The point that meets the pattern of the cloth.
    pub reference: Option<[f64; 2]>,
}

/// A marker.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MarkerView {
    /// Its number.
    pub marker: u32,
    /// Garments per size.
    pub ratio: Vec<SizeCount>,
    /// Its length.
    pub length: f64,
    /// The width that pieces may lie on.
    pub width: f64,
    /// Used share of the cloth in per cent.
    pub efficiency: f64,
    /// The pieces on it.
    pub placements: Vec<PlacementView>,
    /// Everything that is wrong. Empty if the marker is valid.
    pub violations: Vec<ViolationView>,
    /// A change can be taken back.
    pub can_undo: bool,
    /// A change can be repeated.
    pub can_redo: bool,
    /// The search that found it, unless it was edited since.
    pub run: Option<RunView>,
}

/// A placed piece. Points are mirrored at the x axis first if `mirrored` is
/// set, then turned counterclockwise, then moved.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PlacementView {
    /// The number of the piece.
    pub piece: u32,
    /// Which copy.
    pub copy: u32,
    /// The garment it belongs to.
    pub garment: Option<u32>,
    /// Upside down.
    pub mirrored: bool,
    /// Angle in degrees.
    pub degrees: f64,
    /// Along the cloth.
    pub x: f64,
    /// Across the cloth.
    pub y: f64,
    /// The search must not move it.
    pub locked: bool,
}

/// A marker that a running search found.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SearchPreview {
    /// The number of the marker.
    pub marker: u32,
    /// Its length.
    pub length: f64,
    /// Used share of the cloth in per cent.
    pub efficiency: f64,
    /// The pieces on it.
    pub placements: Vec<PlacementView>,
}

/// The search that found a marker.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RunView {
    /// Start of the random numbers, as text because of its size.
    pub seed: String,
    /// It was limited by moves, so that it can be repeated exactly.
    pub reproducible: bool,
    /// Seconds that were spent.
    pub seconds: f64,
}

/// Something that is wrong with a marker.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ViolationView {
    /// What it is.
    pub kind: ViolationKind,
    /// The placements that take part.
    pub placements: Vec<u32>,
    /// The number of a missing piece.
    pub missing: Option<u32>,
    /// The side over which a piece leaves the cloth.
    pub edge: Option<EdgeName>,
    /// How far a piece leaves the cloth, how close two pieces are, or how far
    /// the pattern is missed along the cloth.
    pub distance: Option<f64>,
    /// How far the pattern is missed across the cloth.
    pub across: Option<f64>,
    /// Shared area in square millimetres.
    pub area: Option<f64>,
    /// The number of the flaw.
    pub flaw: Option<u32>,
}

/// Kinds of violations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ViolationKind {
    /// The piece is not part of the order.
    Unexpected,
    /// The copy was placed twice.
    Repeated,
    /// A copy is missing.
    Missing,
    /// The piece lies the wrong way round.
    WrongSide,
    /// The angle is not allowed.
    Orientation,
    /// The pieces of one garment face different directions.
    MixedDirection,
    /// The position is far outside.
    Unmeasurable,
    /// The piece leaves the cloth.
    Outside,
    /// Two pieces overlap.
    Overlap,
    /// Two pieces are too close.
    Gap,
    /// The pattern of the cloth is not met.
    Stripe,
    /// The piece lies on a flaw.
    Flaw,
}

/// A side of the cloth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EdgeName {
    /// Before the start.
    Start,
    /// After the end.
    End,
    /// Below y = 0.
    Lower,
    /// Beyond the usable width.
    Upper,
}

impl From<&Violation> for ViolationView {
    fn from(violation: &Violation) -> Self {
        let blank = |kind, placements: &[usize]| Self {
            kind,
            placements: placements.iter().map(|p| number(*p)).collect(),
            missing: None,
            edge: None,
            distance: None,
            across: None,
            area: None,
            flaw: None,
        };
        use ViolationKind as Kind;
        match *violation {
            Violation::Unexpected { placement } => blank(Kind::Unexpected, &[placement]),
            Violation::Repeated { placement } => blank(Kind::Repeated, &[placement]),
            Violation::Missing { piece, .. } => Self {
                missing: Some(piece.0),
                ..blank(Kind::Missing, &[])
            },
            Violation::WrongSide { placement } => blank(Kind::WrongSide, &[placement]),
            Violation::Orientation { placement } => blank(Kind::Orientation, &[placement]),
            Violation::MixedDirection { placement, .. } => {
                blank(Kind::MixedDirection, &[placement])
            }
            Violation::Unmeasurable { placement } => blank(Kind::Unmeasurable, &[placement]),
            Violation::Outside {
                placement,
                edge,
                by,
            } => Self {
                edge: Some(match edge {
                    Edge::Start => EdgeName::Start,
                    Edge::End => EdgeName::End,
                    Edge::Lower => EdgeName::Lower,
                    Edge::Upper => EdgeName::Upper,
                }),
                distance: Some(by.to_mm()),
                ..blank(Kind::Outside, &[placement])
            },
            Violation::Overlap { a, b, area_mm2 } => Self {
                area: Some(area_mm2),
                ..blank(Kind::Overlap, &[a, b])
            },
            Violation::Gap { a, b, distance } => Self {
                distance: Some(distance.to_mm()),
                ..blank(Kind::Gap, &[a, b])
            },
            Violation::Stripe {
                placement,
                off_x,
                off_y,
            } => Self {
                distance: Some(off_x.to_mm()),
                across: Some(off_y.to_mm()),
                ..blank(Kind::Stripe, &[placement])
            },
            Violation::Flaw { placement, flaw } => Self {
                flaw: Some(number(flaw)),
                ..blank(Kind::Flaw, &[placement])
            },
        }
    }
}

pub(crate) fn placements(
    spec: &MarkerSpec,
    marker: &Marker,
    locked: &BTreeSet<(PieceId, u32)>,
) -> Vec<PlacementView> {
    let garment = |piece: PieceId, copy: u32| {
        let copies = &spec.pieces().get(&piece)?.copies;
        Some(copies.iter().find(|c| c.copy == copy)?.garment)
    };
    let view = |p: &Placement| PlacementView {
        piece: p.piece.0,
        copy: p.copy,
        garment: garment(p.piece, p.copy),
        mirrored: p.pose.mirrored,
        degrees: f64::from(p.pose.rotation.millidegrees()) / 1_000.0,
        x: p.pose.position.x.to_mm(),
        y: p.pose.position.y.to_mm(),
        locked: locked.contains(&(p.piece, p.copy)),
    };
    marker.placements.iter().map(view).collect()
}

/// The result of the full check, with the measured values.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct CheckView {
    /// Everything that is wrong. Empty if the marker is valid.
    pub violations: Vec<ViolationView>,
    /// Pieces that are needed.
    pub needed: u32,
    /// Pieces that lie on the marker.
    pub placed: u32,
    /// Free cloth between the pieces and the sides.
    pub margin_lower: f64,
    /// Free cloth between the pieces and the other side.
    pub margin_upper: f64,
    /// The smallest distance between two pieces.
    pub smallest_gap: Option<f64>,
    /// The required distance.
    pub required_gap: f64,
    /// The largest deviation from the grain in degrees.
    pub largest_tilt: f64,
    /// Pieces that have to meet the pattern of the cloth.
    pub matched: u32,
    /// Flaws on the cloth.
    pub flaws: u32,
}

/// The paper of a PDF file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PaperName {
    /// Sheets that are glued together.
    A4,
    /// Larger sheets that are glued together.
    A3,
    /// One piece, as wide as the cloth.
    Roll,
}

/// The zero point of a plotter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum OriginName {
    /// In the corner.
    Corner,
    /// In the middle of the plot.
    Middle,
}

/// What a marker is printed with.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum OutputFormat {
    /// A PDF file.
    Pdf {
        /// The paper.
        paper: PaperName,
    },
    /// An HP-GL/2 file.
    Plotter {
        /// The pen, from 1 to 8.
        pen: u32,
        /// Centimetres per second, or the speed that the plotter is set to.
        speed: Option<u32>,
        /// The zero point.
        origin: OriginName,
        /// The paper moves on after this length, or not at all.
        frame: Option<f64>,
    },
}

/// The words on printed sheets.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct SheetTexts {
    /// Names the marker on every sheet.
    pub title: String,
    /// The heading above the square that is measured.
    pub square: String,
    /// What to do if it has the wrong size.
    pub hint: String,
    /// Names the neighbour above, for example "above".
    pub above: String,
    /// Names the neighbour on the right.
    pub right: String,
    /// The language as an IETF tag.
    pub language: String,
}

/// A finished file that was not saved yet.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct OutputView {
    /// The marker that it shows.
    pub marker: u32,
    /// Length of the marker.
    pub length: f64,
    /// Width of the marker.
    pub width: f64,
    /// Bytes in the file.
    pub bytes: u32,
    /// The sheets of a PDF file.
    pub sheets: Option<SheetsView>,
    /// What a plotter draws, read from the file.
    pub plot: Option<Vec<PlotView>>,
}

/// How a marker is divided into sheets. Page 0 of the file has the square to
/// measure; the sheet in row r and column c is page `1 + r * columns + c`.
/// Rows start at the upper side of the cloth, where y is the largest.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SheetsView {
    /// Sheets along the cloth.
    pub columns: u32,
    /// Sheets across the cloth.
    pub rows: u32,
    /// Width of the paper.
    pub paper_width: f64,
    /// Height of the paper.
    pub paper_height: f64,
    /// Border that is not printed on.
    pub margin: f64,
    /// Part that neighbours share.
    pub overlap: f64,
}

/// A frame of a plotter file.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PlotView {
    /// The lines.
    pub lines: Vec<Vec<[f64; 2]>>,
    /// The texts.
    pub labels: Vec<PlotLabel>,
}

/// A text in a plotter file.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PlotLabel {
    /// Its middle.
    pub at: [f64; 2],
    /// Its direction, counterclockwise.
    pub degrees: f64,
    /// The height of its letters.
    pub height: f64,
    /// The text.
    pub text: String,
}

/// A picture of a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PageImage {
    /// Pixels in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// A PNG file in Base64.
    pub png: String,
}

/// How much cloth the chosen plan needs, and for what. Lengths are in
/// millimetres and areas in square millimetres.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ReportView {
    /// All cloth, with the losses at the ends.
    pub cloth: f64,
    /// The part of it that is lost at the ends of the plies.
    pub end_loss: f64,
    /// The width that pieces may lie on.
    pub width: f64,
    /// Plies in total.
    pub plies: u32,
    /// Garments that were ordered.
    pub ordered: u32,
    /// Garments that are cut.
    pub cut: u32,
    /// Cloth for one garment that is cut.
    pub per_garment: f64,
    /// Every colour.
    pub colours: Vec<ColourReport>,
    /// The lays of the plan.
    pub lays: Vec<LayView>,
    /// Area of all pieces.
    pub pieces_area: f64,
    /// Area between the pieces.
    pub gaps_area: f64,
    /// Area of the ends.
    pub ends_area: f64,
    /// The part of the usable cloth that is not in a piece, in per cent.
    pub waste: f64,
    /// Pieces that are cut.
    pub piece_count: u32,
    /// What is cut, by pattern piece.
    pub pieces: Vec<PieceReport>,
    /// How much more cloth the other plans need. Less, if negative.
    pub others: Vec<OtherPlan>,
}

/// The cloth of one colour.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ColourReport {
    /// The colour.
    pub colour: String,
    /// Garments that were ordered.
    pub ordered: u32,
    /// Garments that are cut.
    pub cut: u32,
    /// Plies.
    pub plies: u32,
    /// Cloth.
    pub cloth: f64,
}

/// How often a pattern piece is cut.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PieceReport {
    /// Its number.
    pub piece: u32,
    /// Its name.
    pub name: String,
    /// Its size.
    pub size: Option<String>,
    /// How often it is cut.
    pub count: u32,
    /// Its area, enlarged by the shrinkage.
    pub area: f64,
}

/// A plan that was not chosen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct OtherPlan {
    /// Its number.
    pub plan: u32,
    /// How many lays it has.
    pub lays: u32,
    /// Its cloth minus the cloth of the chosen plan.
    pub difference: f64,
}

/// The report as the user reads it: every number is already written in the
/// format of the language.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct ReportText {
    /// The headline.
    pub title: String,
    /// Lines below the headline.
    pub facts: Vec<String>,
    /// The tables.
    pub tables: Vec<ReportTable>,
    /// The language as an IETF tag.
    pub language: String,
}

/// A table of the report.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct ReportTable {
    /// Its heading.
    pub title: String,
    /// The heads of the columns. All columns but the first hold numbers.
    pub head: Vec<String>,
    /// The rows.
    pub rows: Vec<ReportRow>,
}

/// A row of a table.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct ReportRow {
    /// One text per column.
    pub cells: Vec<String>,
    /// It adds up the rows above.
    pub total: bool,
}

/// The file format of the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ReportFormat {
    /// For people.
    Pdf,
    /// For spreadsheets.
    Csv,
}

/// Numbers in a view. No list is longer than the limits of the import.
pub(crate) fn number(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}
