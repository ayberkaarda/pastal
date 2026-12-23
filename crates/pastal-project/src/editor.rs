//! Moving pieces by hand.
//!
//! A marker may break rules while the user works on it. Every violation is
//! shown, and nothing can be exported until there is none.

use std::collections::{BTreeMap, BTreeSet};

use pastal_geom::{
    Bounds, Point, Pose, Rotation, Um,
    validator::{Marker, MarkerSpec, PieceId, Placement, Violation, validate, violations_of},
};
use pastal_model::{LayMarker, SolverRun};
use serde::Deserialize;
use ts_rs::TS;

use crate::{ProjectError, view::from_mm};

/// Largest distance that a dropped piece moves by itself to get free.
const SNAP: Um = Um(12_000);
/// How finely a contact is searched.
const CONTACT: Um = Um(20);
/// Step of a sliding piece. No piece is narrower than this.
const SLIDE_STEP: Um = Um(5_000);
/// Far outside of every marker.
const FAR: i64 = 500_000_000;

/// One change of a marker. Placements are given by their number, lengths in
/// millimetres and angles in degrees.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum Edit {
    /// Puts a piece somewhere. A small conflict with a neighbour is solved by
    /// moving the piece until it touches.
    Move {
        /// The placement.
        placement: u32,
        /// Position along the cloth.
        x: f64,
        /// Position across the cloth.
        y: f64,
    },
    /// Moves a piece by exactly this much.
    Nudge {
        /// The placement.
        placement: u32,
        /// Along the cloth.
        dx: f64,
        /// Across the cloth.
        dy: f64,
    },
    /// Moves a piece until it touches another one or the edge.
    Slide {
        /// The placement.
        placement: u32,
        /// Where to.
        direction: Direction,
    },
    /// Turns a piece around its middle.
    Rotate {
        /// The placement.
        placement: u32,
        /// The new angle.
        degrees: f64,
    },
    /// Puts a piece back where it last broke no rule.
    PutBack {
        /// The placement.
        placement: u32,
    },
    /// Locks or frees pieces.
    Lock {
        /// The placements.
        placements: Vec<u32>,
        /// Whether they are locked.
        locked: bool,
    },
    /// Takes the last change back.
    Undo,
    /// Repeats a change that was taken back.
    Redo,
}

/// A side of the cloth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Direction {
    /// Towards the start.
    Left,
    /// Towards the end.
    Right,
    /// Towards larger y.
    Up,
    /// Towards smaller y.
    Down,
}

/// A state to go back to.
#[derive(Debug, Clone, PartialEq)]
struct State {
    marker: Marker,
    locked: BTreeSet<(PieceId, u32)>,
    run: Option<SolverRun>,
}

/// One marker under work.
#[derive(Debug, Clone)]
pub(crate) struct Editor {
    pub spec: MarkerSpec,
    pub violations: Vec<Violation>,
    /// Where each piece last broke no rule.
    resting: BTreeMap<(PieceId, u32), Pose>,
    undo: Vec<State>,
    redo: Vec<State>,
}

impl Editor {
    pub fn new(spec: MarkerSpec, marker: &Marker) -> Self {
        let mut editor = Self {
            spec,
            violations: Vec::new(),
            resting: BTreeMap::new(),
            undo: Vec::new(),
            redo: Vec::new(),
        };
        editor.judge(marker);
        editor
    }

    /// Judges the marker again after the patterns or the cloth changed.
    pub fn set_spec(&mut self, spec: MarkerSpec, marker: &Marker) {
        self.spec = spec;
        self.resting.clear();
        self.judge(marker);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn judge(&mut self, marker: &Marker) {
        self.violations = validate(&self.spec, marker.clone())
            .err()
            .unwrap_or_default();
        for (index, p) in marker.placements.iter().enumerate() {
            if !self.violations.iter().any(|v| v.concerns(index)) {
                self.resting.insert((p.piece, p.copy), p.pose);
            }
        }
    }

    /// Replaces the marker, for example after a search.
    pub fn replace(&mut self, entry: &mut LayMarker, marker: Marker, run: Option<SolverRun>) {
        self.remember(entry);
        entry.marker = marker;
        entry.run = run;
        self.judge(&entry.marker);
    }

    fn remember(&mut self, entry: &LayMarker) {
        self.undo.push(state(entry));
        self.redo.clear();
    }

    /// The violations that a piece would have at another place.
    pub fn probe(
        &self,
        marker: &Marker,
        placement: u32,
        x: f64,
        y: f64,
        degrees: f64,
    ) -> Result<Vec<Violation>, ProjectError> {
        let index = find(marker, placement)?;
        let mut marker = marker.clone();
        let pose = &mut marker.placements[index].pose;
        pose.position = Point {
            x: from_mm("x", x)?,
            y: from_mm("y", y)?,
        };
        pose.rotation = angle(degrees)?;
        marker.length = Um(marker.length.0.max(FAR));
        Ok(violations_of(&self.spec, &marker, index))
    }

    pub fn apply(&mut self, entry: &mut LayMarker, edit: &Edit) -> Result<(), ProjectError> {
        match edit {
            Edit::Undo => {
                if let Some(earlier) = self.undo.pop() {
                    self.redo.push(state(entry));
                    restore(entry, earlier);
                    self.judge(&entry.marker);
                }
                return Ok(());
            }
            Edit::Redo => {
                if let Some(later) = self.redo.pop() {
                    self.undo.push(state(entry));
                    restore(entry, later);
                    self.judge(&entry.marker);
                }
                return Ok(());
            }
            Edit::Lock { placements, locked } => {
                let keys = placements
                    .iter()
                    .map(|p| Ok(key(&entry.marker.placements[find(&entry.marker, *p)?])))
                    .collect::<Result<Vec<_>, ProjectError>>()?;
                self.remember(entry);
                for key in keys {
                    if *locked {
                        entry.locked.insert(key);
                    } else {
                        entry.locked.remove(&key);
                    }
                }
                return Ok(());
            }
            _ => {}
        }
        let (Edit::Move { placement, .. }
        | Edit::Nudge { placement, .. }
        | Edit::Slide { placement, .. }
        | Edit::Rotate { placement, .. }
        | Edit::PutBack { placement }) = edit
        else {
            return Ok(());
        };
        let index = find(&entry.marker, *placement)?;
        let current = entry.marker.placements[index];
        if entry.locked.contains(&key(&current)) {
            return Err(ProjectError::Locked);
        }
        let mut pose = current.pose;
        match edit {
            Edit::Move { x, y, .. } => {
                pose.position = Point {
                    x: from_mm("x", *x)?,
                    y: from_mm("y", *y)?,
                };
                pose = Surroundings::new(&self.spec, &entry.marker, index).snap(pose);
            }
            Edit::Nudge { dx, dy, .. } => {
                pose.position.x = pose.position.x + from_mm("dx", *dx)?;
                pose.position.y = pose.position.y + from_mm("dy", *dy)?;
            }
            Edit::Slide { direction, .. } => {
                pose = Surroundings::new(&self.spec, &entry.marker, index).slide(pose, *direction);
            }
            Edit::Rotate { degrees, .. } => {
                let before = self.middle(&current, pose)?;
                pose.rotation = angle(*degrees)?;
                let after = self.middle(&current, pose)?;
                pose.position.x = pose.position.x + before.x - after.x;
                pose.position.y = pose.position.y + before.y - after.y;
            }
            _ => {
                let resting = self.resting.get(&key(&current));
                pose = *resting.ok_or(ProjectError::Unknown)?;
            }
        }
        // Refuses positions that are too far away to be measured.
        self.bounds(&current, pose)?;
        if pose == current.pose {
            return Ok(());
        }
        self.remember(entry);
        entry.marker.placements[index].pose = pose;
        entry.marker.length = self.used_length(&entry.marker);
        entry.run = None;
        self.judge(&entry.marker);
        Ok(())
    }

    fn bounds(&self, placement: &Placement, pose: Pose) -> Result<Bounds, ProjectError> {
        let piece = self.spec.pieces().get(&placement.piece);
        let piece = piece.ok_or(ProjectError::Unknown)?;
        Ok(pose.apply_to(&piece.outline)?.bounds())
    }

    fn middle(&self, placement: &Placement, pose: Pose) -> Result<Point, ProjectError> {
        let bounds = self.bounds(placement, pose)?;
        Ok(Point {
            x: Um(bounds.min.x.0.midpoint(bounds.max.x.0)),
            y: Um(bounds.min.y.0.midpoint(bounds.max.y.0)),
        })
    }

    /// The marker ends where its last piece ends.
    fn used_length(&self, marker: &Marker) -> Um {
        let ends = marker
            .placements
            .iter()
            .filter_map(|p| Some(self.bounds(p, p.pose).ok()?.max.x));
        ends.max().unwrap_or(Um::ZERO).max(Um::ZERO)
    }
}

fn state(entry: &LayMarker) -> State {
    State {
        marker: entry.marker.clone(),
        locked: entry.locked.clone(),
        run: entry.run.clone(),
    }
}

fn restore(entry: &mut LayMarker, state: State) {
    entry.marker = state.marker;
    entry.locked = state.locked;
    entry.run = state.run;
}

fn key(placement: &Placement) -> (PieceId, u32) {
    (placement.piece, placement.copy)
}

fn find(marker: &Marker, placement: u32) -> Result<usize, ProjectError> {
    let index = usize::try_from(placement).map_err(|_| ProjectError::Unknown)?;
    if index < marker.placements.len() {
        Ok(index)
    } else {
        Err(ProjectError::Unknown)
    }
}

fn angle(degrees: f64) -> Result<Rotation, ProjectError> {
    if !(-360.0..=360.0).contains(&degrees) {
        return Err(ProjectError::Input {
            field: "degrees",
            min: -360.0,
            max: 360.0,
        });
    }
    let thousandths = (degrees * 1_000.0).round() as i32;
    Ok(Rotation::from_millidegrees(thousandths))
}

/// The pieces that a moving piece can meet.
struct Surroundings<'a> {
    spec: &'a MarkerSpec,
    /// The moving piece is the last placement.
    marker: Marker,
    boxes: Vec<Bounds>,
    end: Um,
}

impl<'a> Surroundings<'a> {
    fn new(spec: &'a MarkerSpec, marker: &Marker, index: usize) -> Self {
        let mut placements = Vec::new();
        let mut boxes = Vec::new();
        for (i, p) in marker.placements.iter().enumerate() {
            let outline = spec.pieces().get(&p.piece).map(|piece| &piece.outline);
            if let Some(Ok(outline)) = outline.map(|o| p.pose.apply_to(o))
                && i != index
            {
                placements.push(*p);
                boxes.push(outline.bounds());
            }
        }
        placements.push(marker.placements[index]);
        Self {
            spec,
            marker: Marker {
                length: Um(FAR),
                placements,
            },
            boxes,
            end: marker.length,
        }
    }

    /// What is wrong with a position, apart from rules that no small movement
    /// can satisfy.
    fn conflicts(&self, pose: Pose) -> Vec<Violation> {
        let Some(moving) = self.marker.placements.last() else {
            return Vec::new();
        };
        let garment = |p: &Placement| {
            let piece = self.spec.pieces().get(&p.piece)?;
            Some((
                piece.copies.iter().find(|c| c.copy == p.copy)?.garment,
                piece.stripe,
            ))
        };
        let own = garment(moving);
        let bounds = self
            .spec
            .pieces()
            .get(&moving.piece)
            .and_then(|piece| pose.apply_to(&piece.outline).ok())
            .map(|outline| outline.bounds());
        let Some(bounds) = bounds else {
            return vec![Violation::Unmeasurable { placement: 0 }];
        };
        let gap = self.spec.rules().min_gap;
        // Neighbours, and the pieces that share the pattern of the cloth.
        let mut placements: Vec<Placement> = Vec::new();
        for (p, other) in self.marker.placements.iter().zip(&self.boxes) {
            let near = other.min.x <= bounds.max.x + gap
                && bounds.min.x <= other.max.x + gap
                && other.min.y <= bounds.max.y + gap
                && bounds.min.y <= other.max.y + gap;
            let partner = own.is_some_and(|(_, stripe)| stripe.is_some())
                && garment(p).is_some_and(|(g, stripe)| {
                    stripe.is_some() && own.is_some_and(|(own, _)| own == g)
                });
            if near || partner {
                placements.push(*p);
            }
        }
        placements.push(Placement { pose, ..*moving });
        let index = placements.len() - 1;
        let marker = Marker {
            length: self.marker.length,
            placements,
        };
        let mut conflicts = violations_of(self.spec, &marker, index);
        conflicts.retain(|v| {
            matches!(
                v,
                Violation::Outside { .. }
                    | Violation::Overlap { .. }
                    | Violation::Gap { .. }
                    | Violation::Stripe { .. }
                    | Violation::Unmeasurable { .. }
            )
        });
        conflicts
    }

    fn is_free(&self, pose: Pose) -> bool {
        self.conflicts(pose).is_empty()
    }

    /// The nearest free position, or the position itself if there is none
    /// close by.
    fn snap(&self, target: Pose) -> Pose {
        let conflicts = self.conflicts(target);
        if conflicts.is_empty() {
            return target;
        }
        let onto_pattern = conflicts.iter().find_map(|v| match v {
            Violation::Stripe { off_x, off_y, .. } => Some((*off_x, *off_y)),
            _ => None,
        });
        if let Some((x, y)) = onto_pattern {
            let candidates = [(x, y), (-x, y), (x, -y), (-x, -y)].map(|(x, y)| moved(target, x, y));
            let on_pattern = |pose: &Pose| {
                let conflicts = self.conflicts(*pose);
                !conflicts
                    .iter()
                    .any(|v| matches!(v, Violation::Stripe { .. }))
            };
            // Any other movement would leave the pattern again.
            return candidates.into_iter().find(on_pattern).unwrap_or(target);
        }
        let mut best: Option<(Um, Pose)> = None;
        for (dx, dy) in directions() {
            let at = |distance: Um| {
                let along = |part: f64| Um((distance.0 as f64 * part).round() as i64);
                moved(target, along(dx), along(dy))
            };
            let limit = best.map_or(SNAP, |(distance, _)| distance);
            let mut blocked = Um::ZERO;
            let mut free = None;
            let mut distance = Um(500);
            while distance < limit {
                if self.is_free(at(distance)) {
                    free = Some(distance);
                    break;
                }
                blocked = distance;
                distance = Um(distance.0 * 2);
            }
            if free.is_none() && best.is_none() && self.is_free(at(limit)) {
                free = Some(limit);
            }
            let Some(mut free) = free else { continue };
            while free - blocked > CONTACT {
                let middle = Um(blocked.0.midpoint(free.0));
                if self.is_free(at(middle)) {
                    free = middle;
                } else {
                    blocked = middle;
                }
            }
            if best.is_none_or(|(distance, _)| free < distance) {
                best = Some((free, at(free)));
            }
        }
        best.map_or(target, |(_, pose)| pose)
    }

    /// Moves a free piece until something is in the way. A piece that has to
    /// meet the pattern of the cloth stops at the last place that does.
    fn slide(&self, start: Pose, direction: Direction) -> Pose {
        let blocked = |pose: Pose| {
            let too_far = matches!(direction, Direction::Right) && self.reaches_past_end(pose);
            too_far
                || self
                    .conflicts(pose)
                    .iter()
                    .any(|v| !matches!(v, Violation::Stripe { .. }))
        };
        if blocked(start) {
            return start;
        }
        let rules = self.spec.fabric();
        let matched = self.marker.placements.last().is_some_and(|p| {
            let piece = self.spec.pieces().get(&p.piece);
            piece.is_some_and(|piece| piece.stripe.is_some())
        });
        let repeat = match direction {
            Direction::Left | Direction::Right => rules.repeat_x,
            Direction::Up | Direction::Down => rules.repeat_y,
        };
        let at = |distance: Um| match direction {
            Direction::Left => moved(start, -distance, Um::ZERO),
            Direction::Right => moved(start, distance, Um::ZERO),
            Direction::Up => moved(start, Um::ZERO, distance),
            Direction::Down => moved(start, Um::ZERO, -distance),
        };
        let mut free = Um::ZERO;
        let mut stop = None;
        while stop.is_none() && free.0 < FAR {
            let next = free + SLIDE_STEP;
            if blocked(at(next)) {
                stop = Some(next);
            } else {
                free = next;
            }
        }
        let mut stop = stop.unwrap_or(free);
        while stop - free > CONTACT {
            let middle = Um(free.0.midpoint(stop.0));
            if blocked(at(middle)) {
                stop = middle;
            } else {
                free = middle;
            }
        }
        match repeat.filter(|_| matched) {
            Some(repeat) => at(Um(free.0 / repeat.0 * repeat.0)),
            None => at(free),
        }
    }

    fn reaches_past_end(&self, pose: Pose) -> bool {
        let moving = self.marker.placements.last();
        let piece = moving.and_then(|p| self.spec.pieces().get(&p.piece));
        piece.is_none_or(|piece| {
            let mut points = piece.outline.points().iter();
            points.any(|p| pose.apply(*p).x > self.end)
        })
    }
}

fn moved(pose: Pose, dx: Um, dy: Um) -> Pose {
    Pose {
        position: Point {
            x: pose.position.x + dx,
            y: pose.position.y + dy,
        },
        ..pose
    }
}

/// Sixteen directions, the straight ones first.
fn directions() -> impl Iterator<Item = (f64, f64)> {
    [0, 4, 8, 12, 2, 6, 10, 14, 1, 3, 5, 7, 9, 11, 13, 15]
        .into_iter()
        .map(|i| (f64::from(i) * std::f64::consts::PI / 8.0).sin_cos())
        .map(|(sin, cos)| (cos, sin))
}
