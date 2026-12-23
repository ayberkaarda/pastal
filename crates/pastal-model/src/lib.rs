//! Pieces, fabric rules, orders, markers and cut plans; no I/O.

mod pattern;

pub use pattern::{
    DrillHole, Grain, InnerLine, LineKind, Notch, NotchKind, PatternPiece, Quantity,
};
