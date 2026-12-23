//! Geometry of pattern pieces and markers, without any I/O.
//!
//! The fabric lies along the x axis: x runs with the warp and measures marker
//! length, y runs across the fabric width. Every coordinate that leaves this
//! crate is a whole number of micrometres.

mod clean;
mod flatten;
mod outline;
mod point;
mod pose;
mod predicates;
mod simplify;
mod units;
pub mod validator;

pub use clean::{CleanError, CleanOptions, CleanReport, Cleaned, RawPath, clean};
pub use flatten::{Arc, FlattenError, Nurbs, RawPoint};
pub use outline::{Bounds, Outline, OutlineError};
pub use point::{MAX_COORDINATE, Point};
pub use pose::{Pose, Rotation};
pub use simplify::simplify_outward;
pub use units::{Um, UnitError};
