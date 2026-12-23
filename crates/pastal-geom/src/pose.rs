//! Where and how a piece lies on the fabric.

use serde::{Deserialize, Serialize};

use crate::{Outline, OutlineError, Point};

const FULL_TURN: i32 = 360_000;

/// A counter-clockwise rotation in thousandths of a degree, from 0 to 359,999.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(from = "i32", into = "i32")]
pub struct Rotation(i32);

impl Rotation {
    /// No rotation: the grain line runs with the warp.
    pub const R0: Self = Self(0);
    /// A quarter turn.
    pub const R90: Self = Self(90_000);
    /// A half turn.
    pub const R180: Self = Self(180_000);
    /// Three quarter turns.
    pub const R270: Self = Self(270_000);

    /// Creates a rotation; full turns are removed.
    #[must_use]
    pub const fn from_millidegrees(value: i32) -> Self {
        Self(value.rem_euclid(FULL_TURN))
    }

    /// The angle in thousandths of a degree.
    #[must_use]
    pub const fn millidegrees(self) -> i32 {
        self.0
    }

    /// The smallest angle between two rotations, in thousandths of a degree.
    #[must_use]
    pub const fn distance(self, other: Self) -> i32 {
        let d = (self.0 - other.0).rem_euclid(FULL_TURN);
        if d > FULL_TURN / 2 { FULL_TURN - d } else { d }
    }

    /// The closest multiple of a quarter turn.
    #[must_use]
    pub const fn nearest_quarter(self) -> Self {
        Self::from_millidegrees((self.0 + 45_000) / 90_000 * 90_000)
    }
}

impl From<i32> for Rotation {
    fn from(value: i32) -> Self {
        Self::from_millidegrees(value)
    }
}

impl From<Rotation> for i32 {
    fn from(value: Rotation) -> Self {
        value.0
    }
}

/// Mirroring about the grain line, then rotation, then translation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pose {
    /// Whether the piece is mirrored about its grain line (y changes sign).
    pub mirrored: bool,
    /// Rotation about the origin of the piece.
    pub rotation: Rotation,
    /// Where the origin of the piece ends up.
    pub position: Point,
}

impl Pose {
    /// Moves a point of the piece to the fabric.
    ///
    /// Quarter turns are exact. Other angles round once, by at most half a
    /// micrometre per coordinate.
    #[must_use]
    pub fn apply(&self, p: Point) -> Point {
        let (x, y) = (p.x.0, if self.mirrored { -p.y.0 } else { p.y.0 });
        let (x, y) = match self.rotation.0 {
            0 => (x, y),
            90_000 => (-y, x),
            180_000 => (-x, -y),
            270_000 => (y, -x),
            angle => {
                let (sin, cos) = (f64::from(angle) / 1_000.0).to_radians().sin_cos();
                let (x, y) = (x as f64, y as f64);
                (
                    (x * cos - y * sin).round() as i64,
                    (x * sin + y * cos).round() as i64,
                )
            }
        };
        Point::new(
            x.saturating_add(self.position.x.0),
            y.saturating_add(self.position.y.0),
        )
    }

    /// Moves a whole outline to the fabric.
    ///
    /// # Errors
    ///
    /// Fails if the result is out of range, or if rounding makes a very thin
    /// outline touch itself.
    pub fn apply_to(&self, outline: &Outline) -> Result<Outline, OutlineError> {
        Outline::new(outline.points().iter().map(|p| self.apply(*p)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotations_are_normalised() {
        assert_eq!(Rotation::from_millidegrees(-90_000), Rotation::R270);
        assert_eq!(Rotation::from_millidegrees(360_000), Rotation::R0);
        assert_eq!(Rotation::from(359_000).distance(Rotation::R0), 1_000);
        assert_eq!(Rotation::from(359_000).nearest_quarter(), Rotation::R0);
        assert_eq!(Rotation::from(134_000).nearest_quarter(), Rotation::R90);
    }

    #[test]
    fn mirroring_happens_before_rotation() {
        let pose = Pose {
            mirrored: true,
            rotation: Rotation::R90,
            position: Point::new(100, 200),
        };
        assert_eq!(pose.apply(Point::new(10, 3)), Point::new(103, 210));
    }
}
