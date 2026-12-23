//! Lengths in whole micrometres.

use std::{
    fmt,
    ops::{Add, Neg, Sub},
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A length or coordinate in micrometres.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Um(pub i64);

/// A value that is not a usable length.
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum UnitError {
    /// The value is NaN or infinite.
    #[error("the length is not a finite number")]
    NotFinite,
    /// The value does not fit the supported range of one kilometre.
    #[error("the length {0} mm is out of range")]
    OutOfRange(f64),
}

impl Um {
    /// Zero length.
    pub const ZERO: Self = Self(0);

    /// Whole millimetres.
    #[must_use]
    pub const fn from_mm(mm: i32) -> Self {
        Self(mm as i64 * 1_000)
    }

    /// Rounds a number of millimetres to the nearest micrometre.
    ///
    /// # Errors
    ///
    /// Fails for values that are not finite or exceed one kilometre.
    pub fn from_mm_f64(mm: f64) -> Result<Self, UnitError> {
        if !mm.is_finite() {
            return Err(UnitError::NotFinite);
        }
        let um = (mm * 1_000.0).round();
        if um.abs() > crate::MAX_COORDINATE as f64 {
            return Err(UnitError::OutOfRange(mm));
        }
        Ok(Self(um as i64))
    }

    /// The length in millimetres, for display and for solvers.
    #[must_use]
    pub fn to_mm(self) -> f64 {
        self.0 as f64 / 1_000.0
    }

    /// The absolute length.
    #[must_use]
    pub const fn abs(self) -> Self {
        Self(self.0.saturating_abs())
    }
}

impl fmt::Display for Um {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.3} mm", self.to_mm())
    }
}

impl Add for Um {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

impl Sub for Um {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl Neg for Um {
    type Output = Self;
    fn neg(self) -> Self {
        Self(self.0.saturating_neg())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn millimetres_round_to_the_nearest_micrometre() {
        assert_eq!(Um::from_mm_f64(1.000_4), Ok(Um(1_000)));
        assert_eq!(Um::from_mm_f64(-1.000_6), Ok(Um(-1_001)));
        assert_eq!(Um::from_mm(25).to_mm(), 25.0);
        assert_eq!(Um(1_234_567).to_string(), "1234.567 mm");
    }

    #[test]
    fn unusable_lengths_are_errors() {
        assert_eq!(Um::from_mm_f64(f64::NAN), Err(UnitError::NotFinite));
        assert_eq!(Um::from_mm_f64(f64::INFINITY), Err(UnitError::NotFinite));
        assert_eq!(Um::from_mm_f64(1e7), Err(UnitError::OutOfRange(1e7)));
    }
}
