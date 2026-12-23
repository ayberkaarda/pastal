//! Everything that is saved for one order.

use std::collections::{BTreeMap, BTreeSet};

use pastal_geom::{
    Point, Um,
    validator::{Marker, PieceId},
};
use serde::{Deserialize, Serialize};

use crate::{
    Fabric, FabricForm, Limits, MarkerOrder, Nap, OrderLine, Planned, Quantity, Ratio, Shrinkage,
    Spreading, StylePiece, Unit,
};

/// Where the pieces came from. The file itself is stored next to the project,
/// so that it can be read again with another unit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// The name of the file, without its folder.
    pub file_name: String,
    /// The unit that the user chose, if the file left it open.
    pub unit: Option<Unit>,
    /// Layers that the format does not define.
    pub layers: Vec<UnknownLayer>,
}

/// A layer of the file whose meaning is not known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnknownLayer {
    /// Its name.
    pub name: String,
    /// The elements on it, in all pieces.
    pub elements: usize,
    /// What the user decided.
    pub decision: Option<LayerUse>,
}

/// What is done with the lines on an unknown layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerUse {
    /// They are marks and are not cut.
    Marks,
    /// They are cut inside the piece.
    Cutouts,
    /// They are not used.
    Ignore,
}

/// Something about a piece that only the user can decide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Question {
    /// The file has no grain line for the piece.
    Grain,
    /// The cut line had a gap.
    Gap {
        /// Where, in the coordinates of the piece.
        at: Point,
        /// How wide.
        gap: Um,
    },
    /// The file does not say how often the piece is needed.
    Quantity,
}

/// A decision of the user about a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    /// The grain line has this angle in the drawing, in thousandths of a
    /// degree.
    Grain(i32),
    /// The gap was closed in the right way.
    GapIsRight,
    /// The piece is needed this often per garment.
    Quantity(Quantity),
    /// The piece is not used.
    LeaveOut,
}

/// A piece of the project. Its position in the list is its [`PieceId`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectPiece {
    /// The piece and its rules.
    pub piece: StylePiece,
    /// Whether it is cut.
    pub included: bool,
    /// What the user still has to decide.
    pub open: Vec<Question>,
    /// What the user decided.
    pub answered: Vec<(Question, Answer)>,
}

/// Something that the import wants the user to know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// The piece it belongs to, if it belongs to one.
    pub piece: Option<PieceId>,
    /// Names the kind of note for the translation.
    pub kind: String,
    /// Values for the translated text.
    pub values: BTreeMap<String, String>,
}

/// A part of the file that is not used as a piece.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    /// Its name in the file.
    pub block: String,
    /// Names the reason for the translation.
    pub reason: String,
}

/// What the cutting room can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuttingRoom {
    /// Plies that the knife can cut at once.
    pub max_plies: u32,
    /// Length of the table.
    pub max_length: Um,
    /// Garments in one marker, at most.
    pub max_garments: u32,
    /// Accepted shortage, in hundredths of a per cent.
    pub under: u16,
    /// Accepted surplus, in hundredths of a per cent.
    pub over: u16,
    /// Cloth that is lost at the ends of every ply.
    pub end_loss: Um,
    /// The work for one lay, expressed as a length of cloth.
    pub lay_cost: Um,
}

impl Default for CuttingRoom {
    fn default() -> Self {
        Self {
            max_plies: 100,
            max_length: Um::from_mm(6_000),
            max_garments: 4,
            under: 0,
            over: 300,
            end_loss: Um::from_mm(40),
            lay_cost: Um::from_mm(5_000),
        }
    }
}

/// The plans of an order and the one that the user chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanSet {
    /// The plans, the best one first.
    pub planned: Planned,
    /// Position of the chosen plan.
    pub chosen: usize,
    /// Whether the patterns, the cloth or the order changed since.
    pub outdated: bool,
}

/// How a marker was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolverRun {
    /// Start of the random numbers.
    pub seed: u64,
    /// Searches that ran in parallel.
    pub restarts: u32,
    /// Moves per search. `None` for a run that was limited by time and cannot
    /// be repeated.
    pub moves: Option<u64>,
    /// Milliseconds that were spent.
    pub spent_ms: u64,
    /// The version of the search.
    pub engine_version: String,
}

/// The marker for one ratio. Lays with the same ratio share it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayMarker {
    /// Garments per size.
    pub ratio: Ratio,
    /// The layout. It may break rules while the user works on it.
    pub marker: Marker,
    /// Pieces that the search must not move.
    pub locked: BTreeSet<(PieceId, u32)>,
    /// The search that found it.
    pub run: Option<SolverRun>,
    /// Whether a file for a printer or plotter was made from this layout.
    pub exported: bool,
}

/// One order with its patterns, cloth, plan and markers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// The name that the user sees.
    pub name: String,
    /// The pattern file.
    pub source: Source,
    /// The pieces in all sizes.
    pub pieces: Vec<ProjectPiece>,
    /// What the import repaired or assumed.
    pub notes: Vec<Note>,
    /// What the import could not use.
    pub left_out: Vec<LeftOut>,
    /// The cloth.
    pub fabric: Fabric,
    /// How it is spread.
    pub spreading: Spreading,
    /// The distance that the knife needs between two pieces.
    pub min_gap: Um,
    /// Garments by size and colour.
    pub order: Vec<OrderLine>,
    /// What the cutting room can do.
    pub room: CuttingRoom,
    /// The plans, once they were made.
    pub plans: Option<PlanSet>,
    /// One marker per ratio, for the lays of all plans.
    pub markers: Vec<LayMarker>,
}

impl Project {
    /// An order without pieces, on plain cloth.
    #[must_use]
    pub fn new(name: String) -> Self {
        Self {
            name,
            source: Source::default(),
            pieces: Vec::new(),
            notes: Vec::new(),
            left_out: Vec::new(),
            fabric: Fabric {
                form: FabricForm::OpenWidth,
                width: Um::from_mm(1_500),
                selvedge: Um::from_mm(20),
                nap: Nap::None,
                shrinkage: Shrinkage::default(),
                repeat_x: None,
                repeat_y: None,
                flaws: Vec::new(),
            },
            spreading: Spreading::FaceUp,
            min_gap: Um::from_mm(2),
            order: Vec::new(),
            room: CuttingRoom::default(),
            plans: None,
            markers: Vec::new(),
        }
    }

    /// The pieces as the marker order wants them. Pieces that are not used
    /// keep their place, so that a [`PieceId`] always means the same piece,
    /// but they are needed zero times.
    #[must_use]
    pub fn style_pieces(&self) -> Vec<StylePiece> {
        self.pieces
            .iter()
            .map(|entry| {
                let mut piece = entry.piece.clone();
                if !entry.included {
                    piece.pattern.quantity = Quantity {
                        as_drawn: 0,
                        mirrored: 0,
                    };
                }
                piece
            })
            .collect()
    }

    /// A marker with this ratio on the cloth of the order.
    #[must_use]
    pub fn marker_order<'a>(
        &'a self,
        pieces: &'a [StylePiece],
        ratio: &'a Ratio,
    ) -> MarkerOrder<'a> {
        MarkerOrder {
            pieces,
            ratio,
            fabric: &self.fabric,
            spreading: self.spreading,
            min_gap: self.min_gap,
        }
    }

    /// The limits for planning. `ratio_step` is two if some piece only comes
    /// in pairs.
    #[must_use]
    pub fn limits(&self, ratio_step: u32) -> Limits {
        Limits {
            max_plies: self.room.max_plies,
            max_length: self.room.max_length,
            max_garments: self.room.max_garments,
            under: self.room.under,
            over: self.room.over,
            end_loss: self.room.end_loss,
            lay_cost: self.room.lay_cost,
            layers: self.fabric.layers(self.spreading),
            ratio_step,
        }
    }

    /// How many decisions about the patterns are missing.
    #[must_use]
    pub fn open_questions(&self) -> usize {
        let layers = self.source.layers.iter();
        let pieces = self.pieces.iter().filter(|p| p.included);
        layers.filter(|l| l.decision.is_none()).count()
            + pieces.map(|p| p.open.len()).sum::<usize>()
    }

    /// The sizes of the pieces that are cut, in the order of the file. If no
    /// piece has a size, the only size has an empty name.
    #[must_use]
    pub fn sizes(&self) -> Vec<String> {
        let mut sizes: Vec<String> = Vec::new();
        for entry in self.pieces.iter().filter(|p| p.included) {
            if let Some(size) = &entry.piece.pattern.size
                && !sizes.contains(size)
            {
                sizes.push(size.clone());
            }
        }
        if sizes.is_empty() && !self.pieces.is_empty() {
            sizes.push(String::new());
        }
        sizes
    }
}
