//! Orders, limits of the cutting room, and cut plans.

use std::collections::BTreeMap;

use pastal_geom::Um;
use serde::{Deserialize, Serialize};

use crate::Spreading;

/// Garments per size.
pub type Ratio = BTreeMap<String, u32>;

/// Garments of one size and colour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderLine {
    /// The size.
    pub size: String,
    /// The colour of the cloth.
    pub colour: String,
    /// How many are ordered.
    pub quantity: u32,
}

/// What the cutting room can do, and what the customer accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Plies that the knife can cut at once.
    pub max_plies: u32,
    /// Length of the table.
    pub max_length: Um,
    /// Garments in one marker, at most.
    pub max_garments: u32,
    /// Accepted shortage per size and colour, in hundredths of a per cent.
    pub under: u16,
    /// Accepted surplus per size and colour, in hundredths of a per cent.
    pub over: u16,
    /// Cloth that is lost at the ends of every ply.
    pub end_loss: Um,
    /// The work for one lay, expressed as a length of cloth.
    pub lay_cost: Um,
    /// How the layers lie on each other. Face to face, plies come in twos and
    /// the ratio counts garments per two plies.
    pub layers: Spreading,
    /// Every size has to appear a multiple of this many times in a ratio.
    pub ratio_step: u32,
}

impl Limits {
    /// Plies that belong together.
    #[must_use]
    pub fn plies_per_unit(&self) -> u32 {
        match self.layers {
            Spreading::FaceUp => 1,
            Spreading::FaceToFace => 2,
        }
    }
}

/// One stack of plies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lay {
    /// Garments per size.
    pub ratio: Ratio,
    /// The length of its marker.
    pub marker_length: Um,
    /// Plies per colour.
    pub plies: BTreeMap<String, u32>,
}

/// A way to cut the order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// The lays.
    pub lays: Vec<Lay>,
    /// Cloth that is needed, with the losses at the ends.
    pub fabric: Um,
    /// The part of it that is lost at the ends.
    pub end_loss: Um,
    /// Garments by size and colour.
    pub garments: Vec<OrderLine>,
}

impl Plan {
    /// The cloth, with every lay counted as this much more cloth.
    #[must_use]
    pub fn cost(&self, lay_cost: Um) -> i64 {
        self.fabric.0 + lay_cost.0 * self.lays.len() as i64
    }
}

/// The best plan and its alternatives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Planned {
    /// The best plan first. Each other plan needs less cloth or fewer lays
    /// than the best one. There are at most three, and fewer if the order
    /// leaves no choice.
    pub plans: Vec<Plan>,
    /// Whether every possible ratio was considered.
    pub all_ratios: bool,
    /// Whether the plans were proven to be the best ones for the lengths of
    /// the markers. With many sizes they are found by a search instead.
    pub proven: bool,
    /// Whether planning ended because nothing changed any more. Otherwise the
    /// budget for nesting was spent.
    pub stable: bool,
    /// How many markers were nested.
    pub nested: usize,
}
