//! From patterns, cloth and size ratio to what a marker has to satisfy.

use std::collections::BTreeMap;

use pastal_geom::{
    Outline, OutlineError, Point, Pose, Rotation, Um,
    validator::{
        self, MarkerSpec, OrientationRule, PieceId, RequiredCopy, Rules, SpecError, StripeRule,
    },
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Fabric, Nap, PatternPiece, Spreading};

/// Outlines that differ by less than this are the same shape.
const SAME_SHAPE: Um = Um(100);

/// What the user decides for a piece.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PieceRules {
    /// The piece may also lie across the grain, for example a facing.
    pub any_quarter_turn: bool,
    /// Allowed deviation from the grain, in thousandths of a degree.
    pub max_tilt: i32,
    /// Where the pattern of the cloth has to meet the piece.
    pub stripe: Option<StripeRule>,
    /// The lowest quality of cloth that this piece accepts.
    pub min_quality: u8,
}

/// A piece together with the decisions about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StylePiece {
    /// The piece from the pattern file, as it should be after the wash.
    pub pattern: PatternPiece,
    /// The decisions.
    pub rules: PieceRules,
}

/// Everything that a marker is made from.
#[derive(Debug, Clone, Copy)]
pub struct MarkerOrder<'a> {
    /// The pieces of all sizes. Their position is their [`PieceId`].
    pub pieces: &'a [StylePiece],
    /// Garments per size: in one ply when the cloth lies face up, in two plies
    /// when it lies face to face.
    pub ratio: &'a BTreeMap<String, u32>,
    /// The cloth.
    pub fabric: &'a Fabric,
    /// How it is spread.
    pub spreading: Spreading,
    /// The distance that the knife needs between two pieces.
    pub min_gap: Um,
}

/// Why there can be no marker for an order.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OrderError {
    /// The shrinkage is above the limit.
    #[error("the shrinkage is out of range")]
    Shrinkage,
    /// The enlarged piece cannot be used.
    #[error("piece {piece}: {source}")]
    Outline {
        /// Position in the list of pieces.
        piece: usize,
        /// The reason.
        source: OutlineError,
    },
    /// No piece has this size.
    #[error("there are no pieces in size {0}")]
    UnknownSize(String),
    /// Face to face, half of the copies come out mirrored, but this piece is
    /// not needed equally often in both shapes.
    #[error("piece {piece} cannot be cut face to face without waste")]
    Unpaired {
        /// Position in the list of pieces.
        piece: usize,
    },
    /// Face to face, this piece comes out in pairs, but an odd number is
    /// needed.
    #[error("piece {piece} needs an even number of garments of size {size}")]
    OddCount {
        /// Position in the list of pieces.
        piece: usize,
        /// The size with the odd number of garments.
        size: String,
    },
    /// Too many pieces to be counted.
    #[error("the order is too large")]
    TooLarge,
    /// The parts contradict each other.
    #[error(transparent)]
    Spec(#[from] SpecError),
}

/// How the copies of one piece are spread over the garments.
struct Copies {
    /// Placed copies per garment, or per two garments if `shared`.
    drawn: u32,
    mirrored: u32,
    side: Side,
    shared: bool,
}

#[derive(Clone, Copy)]
enum Side {
    AsNeeded,
    Free,
}

impl MarkerOrder<'_> {
    /// What the marker has to satisfy.
    ///
    /// A piece without a size belongs to every garment.
    ///
    /// # Errors
    ///
    /// Names the first piece or size that makes the marker impossible.
    pub fn spec(&self) -> Result<MarkerSpec, OrderError> {
        if !self.fabric.shrinkage.is_valid() {
            return Err(OrderError::Shrinkage);
        }
        // Consecutive numbers for the garments of each size.
        let mut garments = BTreeMap::new();
        let mut total = 0u32;
        for (size, count) in self.ratio {
            let fits = |p: &StylePiece| p.pattern.size.as_ref().is_none_or(|s| s == size);
            if *count > 0 && !self.pieces.iter().any(fits) {
                return Err(OrderError::UnknownSize(size.clone()));
            }
            garments.insert(size.as_str(), (total, *count));
            // Every size starts at an even number, so that pairs stay in a size.
            total = total
                .checked_add(*count)
                .and_then(|n| n.checked_next_multiple_of(2))
                .ok_or(OrderError::TooLarge)?;
        }

        let mut prepared = Vec::new();
        for (index, piece) in self.pieces.iter().enumerate() {
            let pattern = self
                .fabric
                .shrinkage
                .enlarge(&piece.pattern)
                .map_err(|source| OrderError::Outline {
                    piece: index,
                    source,
                })?;
            let copies = self.copies(index, &pattern)?;
            prepared.push((piece, pattern, copies));
        }
        // A piece that serves two garments ties their directions together.
        let paired = prepared.iter().any(|(_, _, copies)| copies.shared);

        let mut pieces = BTreeMap::new();
        for (index, (piece, pattern, copies)) in prepared.into_iter().enumerate() {
            let sizes: Vec<_> = garments
                .iter()
                .filter(|(size, _)| pattern.size.as_deref().is_none_or(|s| s == **size))
                .map(|(size, range)| (*size, *range))
                .collect();
            let mut required = Vec::new();
            for (size, (first, count)) in sizes {
                if copies.shared && count % 2 == 1 {
                    return Err(OrderError::OddCount {
                        piece: index,
                        size: size.to_owned(),
                    });
                }
                let step = if copies.shared { 2 } else { 1 };
                for garment in (first..first + count).step_by(step) {
                    for i in 0..copies.drawn + copies.mirrored {
                        required.push(RequiredCopy {
                            copy: u32::try_from(required.len())
                                .map_err(|_| OrderError::TooLarge)?,
                            garment: if paired { garment / 2 } else { garment },
                            mirrored: match copies.side {
                                Side::AsNeeded => Some(i >= copies.drawn),
                                Side::Free => None,
                            },
                        });
                    }
                }
            }
            let id = PieceId(u32::try_from(index).map_err(|_| OrderError::TooLarge)?);
            let stripe = piece.rules.stripe.map(|rule| StripeRule {
                reference: self.fabric.shrinkage.before_wash(rule.reference),
                ..rule
            });
            pieces.insert(
                id,
                validator::Piece {
                    outline: pattern.outline,
                    copies: required,
                    orientation: self.orientation(piece.rules),
                    stripe,
                    min_quality: piece.rules.min_quality,
                },
            );
        }
        let fabric = validator::Fabric {
            usable_width: self.fabric.usable_width(),
            repeat_x: self.fabric.repeat_x,
            repeat_y: self.fabric.repeat_y,
            flaws: self.fabric.flaws.clone(),
        };
        let rules = Rules {
            min_gap: self.min_gap,
            one_direction_per_garment: self.fabric.nap == Nap::PerGarment,
            ..Rules::default()
        };
        Ok(MarkerSpec::new(pieces, fabric, rules)?)
    }

    fn orientation(&self, rules: PieceRules) -> OrientationRule {
        let turned = rules.any_quarter_turn;
        let both_ways = self.fabric.nap != Nap::OneWay;
        OrientationRule {
            quarter_turns: [true, turned && both_ways, both_ways, turned && both_ways],
            max_tilt: rules.max_tilt,
        }
    }

    fn copies(&self, index: usize, pattern: &PatternPiece) -> Result<Copies, OrderError> {
        let (drawn, mirrored) = (pattern.quantity.as_drawn, pattern.quantity.mirrored);
        let total = drawn.checked_add(mirrored).ok_or(OrderError::TooLarge)?;
        if self.fabric.layers(self.spreading) == Spreading::FaceUp {
            return Ok(Copies {
                drawn,
                mirrored,
                side: Side::AsNeeded,
                shared: false,
            });
        }
        // Two layers give one piece in each shape.
        let free = |drawn, shared| Copies {
            drawn,
            mirrored: 0,
            side: Side::Free,
            shared,
        };
        if drawn == mirrored {
            Ok(free(drawn, false))
        } else if !looks_the_same_mirrored(&pattern.outline, self.fabric.nap == Nap::None) {
            Err(OrderError::Unpaired { piece: index })
        } else if total % 2 == 0 {
            Ok(free(total / 2, false))
        } else {
            Ok(free(total, true))
        }
    }
}

/// Whether the mirrored piece can replace the piece itself. If the piece may
/// be turned round, it is enough that both match after a half turn.
#[must_use]
pub fn looks_the_same_mirrored(outline: &Outline, may_turn: bool) -> bool {
    let turns = [Rotation::R0, Rotation::R180];
    turns.iter().take(1 + usize::from(may_turn)).any(|turn| {
        let pose = Pose {
            mirrored: true,
            rotation: *turn,
            position: Point::default(),
        };
        let Ok(mirrored) = pose.apply_to(outline) else {
            return false;
        };
        let offset = {
            let (a, b) = (outline.bounds().min, mirrored.bounds().min);
            Point {
                x: a.x - b.x,
                y: a.y - b.y,
            }
        };
        let Ok(mirrored) = (Pose {
            position: offset,
            ..Pose::default()
        })
        .apply_to(&mirrored) else {
            return false;
        };
        let covers = |a: &Outline, b: &Outline| {
            a.points()
                .iter()
                .all(|p| b.distance_to_edge(*p) <= SAME_SHAPE)
        };
        covers(outline, &mirrored) && covers(&mirrored, outline)
    })
}
