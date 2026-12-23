//! Points on the micrometre grid.

use serde::{Deserialize, Serialize};

use crate::Um;

/// Largest supported absolute coordinate: one kilometre.
///
/// Products of two coordinate differences then stay below 2^63, and `f64`
/// represents every coordinate exactly.
pub const MAX_COORDINATE: i64 = 1_000_000_000;

/// A point in micrometres. `x` runs along the fabric, `y` across it.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Point {
    /// Position along the fabric.
    pub x: Um,
    /// Position across the fabric.
    pub y: Um,
}

impl Point {
    /// Creates a point from micrometres.
    #[must_use]
    pub const fn new(x: i64, y: i64) -> Self {
        Self { x: Um(x), y: Um(y) }
    }

    /// Creates a point from whole millimetres.
    #[must_use]
    pub const fn from_mm(x: i32, y: i32) -> Self {
        Self {
            x: Um::from_mm(x),
            y: Um::from_mm(y),
        }
    }

    pub(crate) const fn in_range(self) -> bool {
        self.x.0.unsigned_abs() <= MAX_COORDINATE as u64
            && self.y.0.unsigned_abs() <= MAX_COORDINATE as u64
    }
}
