//! Rules that tie items to the fabric or to each other: the pattern repeat,
//! and one direction per garment.
//!
//! Positions are never drawn at random and then rejected. A matched item only
//! ever gets positions where it meets the pattern, and an item of a garment
//! only gets the direction that the garment has.

use std::collections::BTreeMap;

use pastal_geom::validator::{Fabric, MarkerSpec, StripeTarget};

use crate::{
    SolveError,
    layout::Spot,
    problem::{Item, Oriented, Problem},
};

/// Items that share a phase choose it from steps of about this size.
const PHASE_STEP: f64 = 1.0;
/// A position may leave the room by this much. It is far below the tolerance
/// of the validator, and above the resolution of single-precision numbers.
const SLACK: f64 = 0.005;

/// The repeat of the pattern in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lattice {
    pub repeat: (Option<f64>, Option<f64>),
}

/// How an item meets the pattern.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Matching {
    /// At this point of the repeat, in the coordinates of the strip.
    Fixed(f64, f64),
    /// At the same point as the other items of this group.
    Shared(usize),
}

/// Positions along one axis: every multiple of `step` from `base`. Without a
/// step every position is good.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Axis {
    pub base: f64,
    pub step: Option<f64>,
}

/// The positions of a matching point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Phase {
    pub x: Axis,
    pub y: Axis,
}

impl Axis {
    /// The closest centre in the room, for a shape whose matching point is
    /// `reference` away from its centre.
    pub fn snap(self, center: f32, reference: f64, room: (f32, f32)) -> Option<f32> {
        let Some(step) = self.step else {
            return Some(center);
        };
        let base = self.base - reference;
        let index = |position: f32| (f64::from(position) - base) / step;
        let slack = SLACK / step;
        let first = (index(room.0) - slack).ceil();
        let last = (index(room.1) + slack).floor();
        (first <= last).then(|| (base + index(center).round().clamp(first, last) * step) as f32)
    }

    fn shifted(self, by: f64) -> Self {
        Self {
            base: self.base + by,
            ..self
        }
    }
}

impl Phase {
    pub fn shifted(self, x: f64, y: f64) -> Self {
        Self {
            x: self.x.shifted(x),
            y: self.y.shifted(y),
        }
    }
}

impl Lattice {
    pub fn new(fabric: &Fabric) -> Self {
        Self {
            repeat: (
                fabric.repeat_x.map(|r| r.to_mm()),
                fabric.repeat_y.map(|r| r.to_mm()),
            ),
        }
    }

    /// The steps from which shared phases are chosen, per axis.
    pub fn steps(self) -> (Option<f64>, Option<f64>) {
        let step = |repeat: f64| repeat / (repeat / PHASE_STEP).ceil();
        (self.repeat.0.map(step), self.repeat.1.map(step))
    }
}

/// The items of one garment, if they have to face the same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Garment {
    pub items: Vec<usize>,
    /// Quarter turns that every item can take.
    pub quarters: Vec<usize>,
    /// The allowed directions by shape list, copy and quarter turn.
    pub directions: BTreeMap<(usize, u32, usize), Vec<usize>>,
}

/// Collects the garments and tells every item where it belongs.
pub(crate) fn garments(
    items: &mut [Item],
    shapes: &[Vec<Oriented>],
    numbers: &[u32],
) -> Result<Vec<Garment>, SolveError> {
    let mut members: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (item, number) in numbers.iter().enumerate() {
        members.entry(*number).or_default().push(item);
    }
    let mut result = Vec::with_capacity(members.len());
    for (garment, members) in members {
        let mut quarters = vec![0, 1, 2, 3];
        let mut directions: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for &index in &members {
            let item = &mut items[index];
            for &direction in &item.allowed {
                let quarter = shapes[item.shapes][direction].quarter;
                directions
                    .entry((item.shapes, item.copy, quarter))
                    .or_default()
                    .push(direction);
            }
            quarters.retain(|q| directions.contains_key(&(item.shapes, item.copy, *q)));
            item.garment = Some(result.len());
        }
        if quarters.is_empty() {
            return Err(SolveError::NoCommonDirection { garment });
        }
        result.push(Garment {
            items: members,
            quarters,
            directions,
        });
    }
    Ok(result)
}

/// Items that have to meet the same point of the repeat.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Group {
    pub items: Vec<usize>,
    /// Positions across the fabric that every item can take, by the quarter
    /// turn of the garment. Without garments all four lists are the same.
    pub across: [Vec<f64>; 4],
    /// The exact phase, if a locked item decides it.
    pub anchor: Option<Phase>,
}

impl Problem {
    /// Finds the items that have to meet the pattern, and those that have to
    /// meet it together.
    pub(crate) fn match_pattern(
        &mut self,
        spec: &MarkerSpec,
        numbers: &[u32],
    ) -> Result<(), SolveError> {
        if self.lattice.repeat == (None, None) {
            return Ok(());
        }
        let margin = f64::from(self.margin);
        let mut groups = BTreeMap::new();
        for (index, number) in numbers.iter().enumerate() {
            let piece = self.items[index].piece;
            let Some(rule) = spec.pieces().get(&piece).and_then(|p| p.stripe) else {
                continue;
            };
            let matching = match rule.target {
                StripeTarget::Fixed(p) => {
                    Matching::Fixed(p.x.to_mm() + margin, p.y.to_mm() + margin)
                }
                StripeTarget::Shared(group) => {
                    let next = self.groups.len();
                    let group = *groups.entry((*number, group)).or_insert(next);
                    if group == next {
                        self.groups.push(Group {
                            items: Vec::new(),
                            across: Default::default(),
                            anchor: None,
                        });
                    }
                    self.groups[group].items.push(index);
                    Matching::Shared(group)
                }
            };
            self.items[index].matching = Some(matching);
            if let (Matching::Shared(group), Some(_), Some(spot)) =
                (matching, self.items[index].locked, self.items[index].start)
            {
                let reference = self.oriented(index, spot.direction).reference;
                let phase = self.repeating(
                    f64::from(spot.x) + reference.0,
                    f64::from(spot.y) + reference.1,
                );
                self.groups[group].anchor.get_or_insert(phase);
            }
            if let Matching::Fixed(..) = matching {
                let mut allowed = std::mem::take(&mut self.items[index].allowed);
                allowed.retain(|direction| {
                    let phase = self.fixed(matching);
                    self.fits_across(index, *direction, phase)
                });
                if allowed.is_empty() {
                    return Err(SolveError::NoMatch { piece });
                }
                self.items[index].allowed = allowed;
            }
        }
        Ok(())
    }

    /// Finds the shared phases that suit all items of a group.
    pub(crate) fn check_phases(&mut self) -> Result<(), SolveError> {
        let (_, step) = self.lattice.steps();
        for index in 0..self.groups.len() {
            let anchor = self.groups[index].anchor.map(|phase| phase.y.base);
            let candidates = match (self.lattice.repeat.1, step) {
                _ if anchor.is_some() => anchor.into_iter().collect(),
                (Some(repeat), Some(step)) => (0..(repeat / step).round() as u32)
                    .map(|i| f64::from(i) * step)
                    .collect(),
                _ => vec![0.0],
            };
            let group = &self.groups[index];
            let first = self.items[group.items[0]].piece;
            let across: [Vec<f64>; 4] = std::array::from_fn(|quarter| {
                candidates
                    .iter()
                    .copied()
                    .filter(|y| {
                        let phase = self.repeating(0.0, *y);
                        group.items.iter().all(|item| {
                            self.directions(*item, quarter)
                                .iter()
                                .any(|d| self.fits_across(*item, *d, Some(phase)))
                        })
                    })
                    .collect()
            });
            if let Some(garment) = self.items[group.items[0]].garment {
                self.garments[garment]
                    .quarters
                    .retain(|q| !across[*q].is_empty());
                if self.garments[garment].quarters.is_empty() {
                    return Err(SolveError::NoMatch { piece: first });
                }
            } else if across[0].is_empty() {
                return Err(SolveError::NoMatch { piece: first });
            }
            self.groups[index].across = across;
        }
        Ok(())
    }

    fn fits_across(&self, item: usize, direction: usize, phase: Option<Phase>) -> bool {
        let reference = self.oriented(item, direction).reference.1;
        phase.is_none_or(|phase| {
            let room = self.room_across(item, direction);
            phase.y.snap(room.0, reference, room).is_some()
        })
    }

    /// The phase that repeats with the pattern from this point on.
    pub(crate) fn repeating(&self, x: f64, y: f64) -> Phase {
        Phase {
            x: Axis {
                base: x,
                step: self.lattice.repeat.0,
            },
            y: Axis {
                base: y,
                step: self.lattice.repeat.1,
            },
        }
    }

    fn fixed(&self, matching: Matching) -> Option<Phase> {
        match matching {
            Matching::Fixed(x, y) => Some(self.repeating(x, y)),
            Matching::Shared(_) => None,
        }
    }

    /// The phase that an item has at its position. A shared phase is rounded
    /// to its step, so rounding errors cannot add up over many moves.
    pub(crate) fn phase_at(&self, item: usize, spot: Spot) -> Option<Phase> {
        let matching = self.items[item].matching?;
        let anchor = match matching {
            Matching::Shared(group) => self.groups[group].anchor,
            Matching::Fixed(..) => self.fixed(matching),
        };
        anchor.or_else(|| {
            let reference = self.oriented(item, spot.direction).reference;
            let steps = self.lattice.steps();
            let round = |center: f32, reference: f64, step: Option<f64>| {
                let position = f64::from(center) + reference;
                step.map_or(0.0, |step| (position / step).round() * step)
            };
            Some(self.repeating(
                round(spot.x, reference.0, steps.0),
                round(spot.y, reference.1, steps.1),
            ))
        })
    }

    /// The phases from which the first item of a group may choose: any step
    /// along the fabric, and `y` across it. Fixed items have no choice.
    pub(crate) fn first_phase(&self, item: usize, y: f64) -> Option<Phase> {
        let matching = self.items[item].matching?;
        self.fixed(matching).or_else(|| {
            let mut phase = self.repeating(0.0, y);
            phase.x.step = self.lattice.steps().0;
            Some(phase)
        })
    }

    /// Whether the item lies where the pattern of the fabric wants it.
    pub(crate) fn meets_pattern(&self, item: usize, spot: Spot) -> bool {
        let Some(phase) = self.phase_at(item, spot) else {
            return true;
        };
        let reference = self.oriented(item, spot.direction).reference;
        let everywhere = (spot.x - 1e4, spot.x + 1e4);
        let across = (spot.y - 1e4, spot.y + 1e4);
        let close = |snapped: Option<f32>, at: f32| snapped.is_some_and(|s| (s - at).abs() < 0.09);
        close(phase.x.snap(spot.x, reference.0, everywhere), spot.x)
            && close(phase.y.snap(spot.y, reference.1, across), spot.y)
    }

    /// Whether every garment keeps one direction at these positions.
    pub(crate) fn garments_agree(&self, spots: &[Spot]) -> bool {
        self.garments.iter().all(|garment| {
            let quarter = |item: &usize| self.oriented(*item, spots[*item].direction).quarter;
            let mut quarters = garment.items.iter().map(quarter);
            quarters
                .next()
                .is_none_or(|first| quarters.all(|q| q == first))
        })
    }

    /// Whether the items of every group share their place in the pattern.
    pub(crate) fn groups_agree(&self, spots: &[Spot]) -> bool {
        self.groups.iter().all(|group| {
            let Some(phase) = group
                .items
                .first()
                .and_then(|i| self.phase_at(*i, spots[*i]))
            else {
                return true;
            };
            group.items.iter().all(|item| {
                let spot = spots[*item];
                let reference = self.oriented(*item, spot.direction).reference;
                let x = phase
                    .x
                    .snap(spot.x, reference.0, (spot.x - 1e4, spot.x + 1e4));
                let y = phase
                    .y
                    .snap(spot.y, reference.1, (spot.y - 1e4, spot.y + 1e4));
                x.is_some_and(|x| (x - spot.x).abs() < 0.6)
                    && y.is_some_and(|y| (y - spot.y).abs() < 0.6)
            })
        })
    }
}
