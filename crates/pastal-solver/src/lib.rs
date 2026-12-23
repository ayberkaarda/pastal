//! Finds short markers.
//!
//! The input is the same [`MarkerSpec`] that the validator judges by, and every
//! result has passed the validator: [`solve`] returns nothing else.

// Indices in this crate come from the tables that they are used with.
#![allow(clippy::indexing_slicing)]

mod lattice;
mod layout;
mod problem;
mod search;
mod watch;

use std::{
    collections::BTreeSet,
    sync::{Mutex, PoisonError, atomic::AtomicBool},
};

use pastal_geom::{
    Um,
    validator::{Marker, MarkerSpec, PieceId, ValidMarker, Violation, validate},
};
use rayon::prelude::*;
use thiserror::Error;

pub use watch::Budget;

use layout::Spot;
use problem::Problem;
use search::{Found, Search};
use watch::Watch;

/// Names the behaviour of the search. It is stored with every result, because
/// a seed is only worth something together with the version that used it.
pub const ENGINE_VERSION: &str = "1";

/// The searches compare their markers this many times.
const ROUNDS: u32 = 10;

/// How to search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Start of the random numbers.
    pub seed: u64,
    /// Searches that run in parallel. Between rounds the worse ones continue
    /// from the markers of the better ones.
    pub restarts: u32,
    /// How long each of them runs.
    pub budget: Budget,
}

/// Why there is no marker.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum SolveError {
    /// There is nothing to place.
    #[error("the marker has no pieces")]
    Empty,
    /// A piece is wider than the fabric in every allowed direction.
    #[error("piece {} is wider than the fabric in every allowed direction", piece.0)]
    DoesNotFit {
        /// The piece.
        piece: PieceId,
    },
    /// The pieces of a garment have no direction in common.
    #[error("the pieces of garment {garment} cannot all lie in the same direction")]
    NoCommonDirection {
        /// The garment.
        garment: u32,
    },
    /// The pattern of the fabric cannot meet a piece inside the usable width.
    #[error("piece {} cannot lie on the pattern of the fabric", piece.0)]
    NoMatch {
        /// The piece, or the first one of those that have to match.
        piece: PieceId,
    },
    /// Two locked pieces overlap, or a locked piece breaks a rule.
    #[error("the locked pieces do not follow the rules")]
    Locked,
    /// An outline is too thin for single-precision numbers.
    #[error("an outline cannot be used by the collision engine")]
    Shape,
    /// The run was cancelled before the first complete marker.
    #[error("the search was cancelled")]
    Cancelled,
    /// The validator refused the result. This is a defect of the solver.
    #[error("the search returned an invalid marker: {0:?}")]
    Invalid(Vec<Violation>),
}

/// Where a search begins.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Start {
    /// The marker to improve. It may break rules, and pieces may be missing.
    pub marker: Option<Marker>,
    /// Pieces of that marker that have to stay where they are.
    pub locked: BTreeSet<(PieceId, u32)>,
}

/// Searches for a short marker.
///
/// Like [`solve_from`] without anything to start from.
///
/// # Errors
///
/// See [`solve_from`].
pub fn solve(
    spec: &MarkerSpec,
    options: Options,
    cancel: &AtomicBool,
    improved: &(dyn Fn(&Marker) + Sync),
) -> Result<ValidMarker, SolveError> {
    solve_from(spec, &Start::default(), options, cancel, improved)
}

/// Searches for a short marker, beginning with an existing one.
///
/// `improved` is called with every better marker, from several threads but one
/// call at a time. Those markers are not validated yet.
///
/// # Errors
///
/// Fails if a piece cannot lie on the fabric at all, and if `cancel` was set
/// before the first complete marker. A later cancellation returns the best
/// marker so far.
pub fn solve_from(
    spec: &MarkerSpec,
    start: &Start,
    options: Options,
    cancel: &AtomicBool,
    improved: &(dyn Fn(&Marker) + Sync),
) -> Result<ValidMarker, SolveError> {
    let problem = Problem::new(spec, start)?;
    if problem.items.is_empty() {
        return Err(SolveError::Empty);
    }
    let best = Mutex::new(f32::INFINITY);
    let listener = |length: f32, spots: &[Spot]| {
        let mut best = best.lock().unwrap_or_else(PoisonError::into_inner);
        if length < *best {
            *best = length;
            improved(&to_marker(spec, &problem, spots));
        }
    };
    let watch = Watch::new(options.budget, cancel, &listener);
    let mut searches = (0..options.restarts.max(1))
        .into_par_iter()
        .map(|restart| {
            let mut search = Search::new(&problem, options.seed, restart.into(), &watch)?;
            let found = search.start()?;
            Ok((search, found))
        })
        .collect::<Result<Vec<_>, SolveError>>()?;
    for round in 1..=ROUNDS {
        // Every further round would wait for free threads first.
        if watch.cancelled() {
            break;
        }
        let share = f64::from(round) / f64::from(ROUNDS);
        searches
            .par_iter_mut()
            .for_each(|(search, found)| search.improve(found, share));
        follow_the_best(searches.iter_mut().map(|(_, found)| found).collect());
    }
    let best = searches
        .into_iter()
        .map(|(_, found)| to_marker(spec, &problem, &found.spots))
        .min_by_key(|marker| marker.length)
        .ok_or(SolveError::Empty)?;
    validate(spec, best).map_err(SolveError::Invalid)
}

/// After each round the worse half continues from the markers of the better
/// half. Ties are decided by the number of the search, so the result does not
/// depend on which thread was faster.
fn follow_the_best(mut found: Vec<&mut Found>) {
    // The sort is stable.
    found.sort_by(|a, b| a.length.total_cmp(&b.length));
    let half = found.len().div_ceil(2);
    let (better, worse) = found.split_at_mut(half);
    for (from, to) in better.iter().zip(worse) {
        to.clone_from(from);
    }
}

/// The marker is as long as its original outlines need, not the simplified
/// ones that were searched with.
fn to_marker(spec: &MarkerSpec, problem: &Problem, spots: &[Spot]) -> Marker {
    let placements: Vec<_> = spots
        .iter()
        .enumerate()
        .map(|(item, s)| problem.placement(item, s.direction, s.x, s.y))
        .collect();
    let length = placements
        .iter()
        .filter_map(|p| {
            let outline = &spec.pieces().get(&p.piece)?.outline;
            outline.points().iter().map(|q| p.pose.apply(*q).x).max()
        })
        .max()
        .unwrap_or(Um::ZERO);
    Marker { length, placements }
}
