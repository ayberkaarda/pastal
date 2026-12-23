//! The cloth and how it is spread.

use pastal_geom::{Outline, OutlineError, Point, Um, validator::Flaw};
use serde::{Deserialize, Serialize};

use crate::PatternPiece;

/// How much the cloth gets shorter in the first wash, in hundredths of a per
/// cent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shrinkage {
    /// Along the warp.
    pub length: u16,
    /// Along the weft.
    pub width: u16,
}

impl Shrinkage {
    /// The largest value that is accepted: 50 %.
    pub const MAX: u16 = 5_000;

    /// Whether both values are in range.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.length <= Self::MAX && self.width <= Self::MAX
    }

    /// Where a point has to be cut so that it is right after the wash. The
    /// grain line of the piece runs along x, however the piece lies later.
    #[must_use]
    pub fn before_wash(self, p: Point) -> Point {
        let grow = |value: Um, percent: u16| {
            let rest = 10_000 - i128::from(percent.min(Self::MAX));
            let doubled = i128::from(value.0) * 20_000;
            // Rounds to the nearest micrometre, also below zero.
            let rounded = (doubled + rest).div_euclid(2 * rest);
            Um(i64::try_from(rounded).unwrap_or(value.0))
        };
        Point {
            x: grow(p.x, self.length),
            y: grow(p.y, self.width),
        }
    }

    /// The piece as it has to be cut, with all its marks.
    ///
    /// # Errors
    ///
    /// Fails if the larger outline leaves the supported range.
    pub fn enlarge(self, piece: &PatternPiece) -> Result<PatternPiece, OutlineError> {
        let mut piece = piece.clone();
        let points = piece.outline.points();
        piece.outline = Outline::new(points.iter().map(|p| self.before_wash(*p)).collect())?;
        let marks = piece
            .notches
            .iter_mut()
            .map(|n| &mut n.at)
            .chain(piece.drill_holes.iter_mut().map(|h| &mut h.at))
            .chain(piece.lines.iter_mut().flat_map(|l| &mut l.points))
            .chain(&mut piece.stripe_points)
            .chain(&mut piece.plaid_points);
        for point in marks {
            *point = self.before_wash(*point);
        }
        Ok(piece)
    }
}

/// Which way round the pieces may lie, because the surface looks different
/// from both ends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Nap {
    /// The cloth looks the same from both ends.
    #[default]
    None,
    /// Every piece faces the same way.
    OneWay,
    /// The pieces of one garment face the same way, garments may differ.
    PerGarment,
}

/// The form of the cloth on the roll.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FabricForm {
    /// Flat, with a selvedge on both sides.
    #[default]
    OpenWidth,
    /// Knitted as a tube. One ply is two layers that lie face to face.
    Tubular,
}

/// How the plies lie on each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spreading {
    /// All plies face the same way. Every placed piece gives the same piece in
    /// each ply.
    FaceUp,
    /// Every second ply is turned over. Two plies give a left and a right
    /// piece from one placed piece.
    FaceToFace,
}

/// The cloth.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fabric {
    /// The form on the roll.
    pub form: FabricForm,
    /// Full width; for a tube, the width of the flat tube.
    pub width: Um,
    /// Part that cannot be used on each side.
    pub selvedge: Um,
    /// Direction of the surface.
    pub nap: Nap,
    /// Shrinkage in the first wash.
    pub shrinkage: Shrinkage,
    /// Pattern repeat along the cloth.
    pub repeat_x: Option<Um>,
    /// Pattern repeat across the cloth.
    pub repeat_y: Option<Um>,
    /// Areas with flaws. Coordinates start where the usable width starts.
    pub flaws: Vec<Flaw>,
}

impl Fabric {
    /// The width that pieces may lie on.
    #[must_use]
    pub fn usable_width(&self) -> Um {
        self.width - self.selvedge - self.selvedge
    }

    /// How the layers lie on each other. A tube is always face to face.
    #[must_use]
    pub fn layers(&self, spreading: Spreading) -> Spreading {
        match self.form {
            FabricForm::OpenWidth => spreading,
            FabricForm::Tubular => Spreading::FaceToFace,
        }
    }
}
