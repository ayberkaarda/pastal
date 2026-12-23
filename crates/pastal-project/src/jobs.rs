//! Long work that runs outside the session: planning and nesting.
//!
//! A job owns a copy of everything it needs. The session accepts the result
//! only if nothing changed in the meantime.

use std::{
    collections::BTreeMap,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

use pastal_geom::{
    Um,
    validator::{Marker, MarkerSpec},
};
use pastal_model::{LayMarker, Limits, OrderError, Planned, Project, Ratio, SolverRun, StylePiece};
use pastal_planner::{Markers, plan};
use pastal_solver::{Budget, ENGINE_VERSION, Options, SolveError, Start, solve_from};
use thiserror::Error;

use crate::{
    ProjectError,
    view::{SearchPreview, number, placements},
};

/// Share of the cloth that a good marker uses. Only for first estimates.
const EXPECTED_EFFICIENCY: f64 = 0.82;
/// Moves per search and ratio while planning. Short, because many ratios are
/// tried; the chosen markers can be improved later.
const PLAN_MOVES: u64 = 300;
/// Ratios that are nested while planning.
const PLAN_MARKERS: usize = 16;

/// Why there is no marker.
#[derive(Debug, Error)]
pub enum NestError {
    /// The order contradicts the patterns or the cloth.
    #[error(transparent)]
    Order(#[from] OrderError),
    /// The search failed.
    #[error(transparent)]
    Solve(#[from] SolveError),
}

/// A search for one marker.
#[derive(Debug, Clone)]
pub struct SearchJob {
    pub(crate) revision: u64,
    pub(crate) index: usize,
    pub(crate) spec: MarkerSpec,
    pub(crate) start: Start,
    pub(crate) options: Options,
}

/// The marker that a search found.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub(crate) revision: u64,
    pub(crate) index: usize,
    pub(crate) marker: Marker,
    pub(crate) run: SolverRun,
}

impl SearchJob {
    /// Runs the search. `improved` is called with every better marker.
    /// Setting `cancel` ends it with the best marker so far.
    ///
    /// # Errors
    ///
    /// See [`solve_from`].
    pub fn run(
        &self,
        cancel: &AtomicBool,
        improved: &(dyn Fn(&Marker) + Sync),
    ) -> Result<SearchResult, ProjectError> {
        let (marker, run) = nest(&self.spec, &self.start, self.options, cancel, improved)?;
        Ok(SearchResult {
            revision: self.revision,
            index: self.index,
            marker,
            run,
        })
    }

    /// What the screen shows of a marker while the search runs.
    #[must_use]
    pub fn preview(&self, marker: &Marker) -> SearchPreview {
        SearchPreview {
            marker: number(self.index),
            length: marker.length.to_mm(),
            efficiency: efficiency(&self.spec, marker) * 100.0,
            placements: placements(&self.spec, marker, &self.start.locked),
        }
    }
}

/// Share of the cloth that is covered by pieces, whether the marker is valid
/// or not.
pub(crate) fn efficiency(spec: &MarkerSpec, marker: &Marker) -> f64 {
    let area: f64 = marker
        .placements
        .iter()
        .filter_map(|p| Some(spec.pieces().get(&p.piece)?.outline.area_mm2()))
        .sum();
    let cloth = marker.length.to_mm() * spec.fabric().usable_width.to_mm();
    if cloth > 0.0 { area / cloth } else { 0.0 }
}

fn nest(
    spec: &MarkerSpec,
    start: &Start,
    options: Options,
    cancel: &AtomicBool,
    improved: &(dyn Fn(&Marker) + Sync),
) -> Result<(Marker, SolverRun), NestError> {
    let begin = Instant::now();
    let found = solve_from(spec, start, options, cancel, improved)?;
    let run = SolverRun {
        seed: options.seed,
        restarts: options.restarts,
        moves: match options.budget {
            Budget::Moves(moves) => Some(moves),
            Budget::Time(_) => None,
        },
        spent_ms: millis(begin.elapsed()),
        engine_version: ENGINE_VERSION.to_owned(),
    };
    Ok((found.marker().clone(), run))
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// Planning for one order.
#[derive(Debug, Clone)]
pub struct PlanJob {
    pub(crate) revision: u64,
    pub(crate) project: Project,
    pub(crate) pieces: Vec<StylePiece>,
    pub(crate) restarts: u32,
}

/// The plans and the markers for all their ratios.
#[derive(Debug, Clone)]
pub struct PlanResult {
    pub(crate) revision: u64,
    pub(crate) planned: Planned,
    pub(crate) markers: Vec<LayMarker>,
}

impl PlanJob {
    /// Makes the plans. `progress` is called with the number of markers that
    /// were tried. Setting `cancel` ends the job without a result.
    ///
    /// # Errors
    ///
    /// Fails if the order cannot be cut with these patterns, on this cloth and
    /// within these limits.
    pub fn run(
        &self,
        cancel: &AtomicBool,
        progress: &dyn Fn(usize),
    ) -> Result<PlanResult, ProjectError> {
        let step = self.ratio_step()?;
        let limits: Limits = self.project.limits(step);
        let mut markers = Nesting {
            job: self,
            cancel,
            progress,
            per_garment: self.per_garment(step)?,
            found: BTreeMap::new(),
        };
        let planned = plan(&self.project.order, &limits, &mut markers, PLAN_MARKERS)?;
        let used = |ratio: &Ratio| {
            let lays = planned.plans.iter().flat_map(|plan| &plan.lays);
            lays.into_iter().any(|lay| lay.ratio == *ratio)
        };
        let markers = markers.found.into_values().filter(|m| used(&m.ratio));
        Ok(PlanResult {
            revision: self.revision,
            markers: markers.collect(),
            planned,
        })
    }

    fn spec(&self, ratio: &Ratio) -> Result<MarkerSpec, OrderError> {
        self.project.marker_order(&self.pieces, ratio).spec()
    }

    /// Two if face to face some piece serves two garments at once.
    fn ratio_step(&self) -> Result<u32, ProjectError> {
        for line in &self.project.order {
            match self.spec(&Ratio::from([(line.size.clone(), 1)])) {
                Err(OrderError::OddCount { .. }) => return Ok(2),
                Err(error) => return Err(NestError::Order(error).into()),
                Ok(_) => {}
            }
        }
        Ok(1)
    }

    /// Area in square millimetres and longest piece in millimetres per size.
    fn per_garment(&self, step: u32) -> Result<BTreeMap<String, (f64, f64)>, ProjectError> {
        let mut sizes = BTreeMap::new();
        for line in &self.project.order {
            if sizes.contains_key(&line.size) {
                continue;
            }
            let spec = self
                .spec(&Ratio::from([(line.size.clone(), step)]))
                .map_err(NestError::Order)?;
            let needed = || spec.pieces().values().filter(|p| !p.copies.is_empty());
            let area: f64 = needed()
                .map(|p| p.outline.area_mm2() * p.copies.len() as f64)
                .sum();
            let longest = needed().map(|p| {
                let bounds = p.outline.bounds();
                bounds.length().min(bounds.width()).to_mm()
            });
            let longest = longest.fold(0.0, f64::max);
            sizes.insert(line.size.clone(), (area / f64::from(step), longest));
        }
        Ok(sizes)
    }
}

struct Nesting<'a> {
    job: &'a PlanJob,
    cancel: &'a AtomicBool,
    progress: &'a dyn Fn(usize),
    per_garment: BTreeMap<String, (f64, f64)>,
    found: BTreeMap<Ratio, LayMarker>,
}

impl Markers for Nesting<'_> {
    type Error = NestError;

    fn estimate(&self, ratio: &Ratio) -> Um {
        let width = self.job.project.fabric.usable_width().to_mm();
        let mut area = 0.0;
        let mut longest = 0.0f64;
        for (size, count) in ratio.iter().filter(|(_, count)| **count > 0) {
            let (one, length) = self.per_garment.get(size).copied().unwrap_or_default();
            area += one * f64::from(*count);
            longest = longest.max(length);
        }
        let length = (area / width / EXPECTED_EFFICIENCY).max(longest).max(1.0);
        Um((length * 1_000.0).round() as i64)
    }

    fn nest(&mut self, ratio: &Ratio) -> Result<Um, NestError> {
        let spec = self.job.spec(ratio)?;
        // A marker that the user worked on is the place to start from.
        let mut earlier = self.job.project.markers.iter();
        let start = earlier
            .find(|m| m.ratio == *ratio)
            .map(|m| Start {
                marker: Some(m.marker.clone()),
                locked: m.locked.clone(),
            })
            .unwrap_or_default();
        let options = Options {
            seed: 1,
            restarts: self.job.restarts,
            budget: Budget::Moves(PLAN_MOVES),
        };
        let mut result = nest(&spec, &start, options, self.cancel, &|_| {});
        let mut locked = start.locked;
        if matches!(result, Err(NestError::Solve(SolveError::Locked))) {
            // The cloth or the patterns changed under the locked pieces.
            locked.clear();
            result = nest(&spec, &Start::default(), options, self.cancel, &|_| {});
        }
        let (marker, run) = result?;
        // A cancelled search still returns its best marker.
        if self.cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(SolveError::Cancelled.into());
        }
        let length = marker.length;
        self.found.insert(
            ratio.clone(),
            LayMarker {
                ratio: ratio.clone(),
                marker,
                locked,
                run: Some(run),
                exported: false,
            },
        );
        (self.progress)(self.found.len());
        Ok(length)
    }
}
