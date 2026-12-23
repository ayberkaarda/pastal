//! Pieces, fabric rules, orders, markers and cut plans; no I/O.

mod fabric;
mod order;
mod pattern;

pub use fabric::{Fabric, FabricForm, Nap, Shrinkage, Spreading};
pub use order::{MarkerOrder, OrderError, PieceRules, StylePiece, looks_the_same_mirrored};
pub use pattern::{
    DrillHole, Grain, InnerLine, LineKind, Notch, NotchKind, PatternPiece, Quantity,
};
