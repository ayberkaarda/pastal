//! Pieces, fabric rules, orders, markers and cut plans; no I/O.

mod fabric;
mod order;
mod pattern;
mod plan;
mod project;
mod unit;

pub use fabric::{Fabric, FabricForm, Nap, Shrinkage, Spreading};
pub use order::{MarkerOrder, OrderError, PieceRules, StylePiece, looks_the_same_mirrored};
pub use pattern::{
    DrillHole, Grain, InnerLine, LineKind, Notch, NotchKind, PatternPiece, Quantity,
};
pub use plan::{Lay, Limits, OrderLine, Plan, Planned, Ratio};
pub use project::{
    Answer, CuttingRoom, LayMarker, LayerUse, LeftOut, Note, PlanSet, Project, ProjectPiece,
    Question, SolverRun, Source, UnknownLayer,
};
pub use unit::Unit;
