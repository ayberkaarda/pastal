//! From an order to lays, plies and size ratios.
//!
//! A lay is a stack of plies that is cut with one marker. The length of a
//! marker is only known after nesting, so planning starts with estimates,
//! has the promising markers nested, and plans again with the real lengths.

mod model;
mod patterns;
mod search;

use std::collections::{BTreeMap, BTreeSet};

use pastal_geom::Um;
use pastal_model::Spreading;
use thiserror::Error;

pub use patterns::{MAX_PATTERNS, Ratio};

use model::{Model, Usage};
use patterns::Patterns;

/// Garments of one size and colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderLine {
    /// The size.
    pub size: String,
    /// The colour of the cloth.
    pub colour: String,
    /// How many are ordered.
    pub quantity: u32,
}

/// What the cutting room can do, and what the customer accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Plies that the knife can cut at once.
    pub max_plies: u32,
    /// Length of the table.
    pub max_length: Um,
    /// Garments in one marker, at most.
    pub max_garments: u32,
    /// Accepted shortage per size and colour, in hundredths of a per cent.
    pub under: u16,
    /// Accepted surplus per size and colour, in hundredths of a per cent.
    pub over: u16,
    /// Cloth that is lost at the ends of every ply.
    pub end_loss: Um,
    /// The work for one lay, expressed as a length of cloth.
    pub lay_cost: Um,
    /// How the layers lie on each other. Face to face, plies come in twos and
    /// the ratio counts garments per two plies.
    pub layers: Spreading,
    /// Every size has to appear a multiple of this many times in a ratio.
    pub ratio_step: u32,
}

impl Limits {
    /// Plies that belong together.
    fn plies_per_unit(&self) -> u32 {
        match self.layers {
            Spreading::FaceUp => 1,
            Spreading::FaceToFace => 2,
        }
    }
}

/// Knows how long a marker is.
pub trait Markers {
    /// Why a marker could not be made.
    type Error;

    /// A guess without nesting.
    fn estimate(&self, ratio: &Ratio) -> Um;

    /// The real length. Expensive; it is called once per ratio.
    ///
    /// # Errors
    ///
    /// Fails if the marker cannot be made at all. This ends the planning.
    fn nest(&mut self, ratio: &Ratio) -> Result<Um, Self::Error>;
}

/// One stack of plies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lay {
    /// Garments per size.
    pub ratio: Ratio,
    /// The length of its marker.
    pub marker_length: Um,
    /// Plies per colour.
    pub plies: BTreeMap<String, u32>,
}

/// A way to cut the order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The lays.
    pub lays: Vec<Lay>,
    /// Cloth that is needed, with the losses at the ends.
    pub fabric: Um,
    /// The part of it that is lost at the ends.
    pub end_loss: Um,
    /// Garments by size and colour.
    pub garments: BTreeMap<(String, String), u32>,
}

impl Plan {
    fn cost(&self, lay_cost: Um) -> i64 {
        self.fabric.0 + lay_cost.0 * self.lays.len() as i64
    }
}

/// The best plan and its alternatives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// The best plan first. Each other plan needs less cloth or fewer lays
    /// than the best one. There are at most three, and fewer if the order
    /// leaves no choice.
    pub plans: Vec<Plan>,
    /// Whether every possible ratio was considered.
    pub all_ratios: bool,
    /// Whether the plans were proven to be the best ones for the lengths of
    /// the markers. With many sizes they are found by a search instead.
    pub proven: bool,
    /// Whether planning ended because nothing changed any more. Otherwise the
    /// budget for nesting was spent.
    pub stable: bool,
    /// How many markers were nested.
    pub nested: usize,
}

/// Why there is no plan.
#[derive(Debug, PartialEq, Eq, Error)]
pub enum PlanError<E> {
    /// Nothing is ordered.
    #[error("the order is empty")]
    Empty,
    /// A limit is zero or negative.
    #[error("a limit of the cutting room is not usable")]
    Limits,
    /// One size does not even fit on the table alone.
    #[error("a marker for size {0} is longer than the table")]
    TableTooShort(String),
    /// No combination of lays gives the ordered quantities.
    #[error("the quantities cannot be reached within the accepted deviation")]
    Impossible,
    /// The numeric solver gave up.
    #[error("the planning model could not be solved: {0}")]
    Model(String),
    /// A marker could not be made.
    #[error("a marker could not be made")]
    Marker(E),
}

/// Plans an order. No new round of planning starts once `max_nested` markers
/// were nested. The last round may go beyond that, so that every plan has the
/// real lengths of its markers.
///
/// # Errors
///
/// Fails if the order cannot be cut within the limits, or if a marker cannot
/// be made.
pub fn plan<M: Markers>(
    order: &[OrderLine],
    limits: &Limits,
    markers: &mut M,
    max_nested: usize,
) -> Result<Planned, PlanError<M::Error>> {
    let demand = Demand::new(order, limits);
    if demand.lines.is_empty() {
        return Err(PlanError::Empty);
    }
    if limits.max_plies < limits.plies_per_unit()
        || limits.max_length <= Um::ZERO
        || limits.max_garments == 0
        || limits.ratio_step == 0
        || limits.end_loss < Um::ZERO
        || limits.lay_cost < Um::ZERO
    {
        return Err(PlanError::Limits);
    }

    let Patterns { ratios, complete } = Patterns::new(&demand, limits);
    let mut lengths: Vec<Length> = ratios
        .iter()
        .map(|ratio| Length::Guess(markers.estimate(ratio)))
        .collect();
    let mut nested = 0;
    let mut earlier: Vec<Vec<Usage>> = Vec::new();
    loop {
        let scale = learned_scale(&ratios, &lengths, markers);
        let usable = |only_real: bool| -> Vec<Option<Um>> {
            let length = |length: &Length| match length {
                Length::Real(length) => Some(*length),
                Length::Guess(_) if only_real => None,
                Length::Guess(guess) => Some(Um((guess.0 as f64 * scale).round() as i64)),
            };
            let fits = |l: &Um| *l <= limits.max_length;
            lengths.iter().map(|l| length(l).filter(fits)).collect()
        };
        let solve = |only_real: bool| {
            let model = Model {
                demand: &demand,
                limits,
                ratios: &ratios,
                lengths: &usable(only_real),
                earlier: &earlier,
            };
            let (front, proven) = model.front::<M::Error>()?;
            let plans = front.iter().map(|usage| model.plan(usage)).collect();
            Ok::<_, PlanError<M::Error>>((front, plans, proven))
        };
        let spent = nested > 0 && nested >= max_nested;
        // The nested markers may not be enough, if one of them turned out to
        // be longer than the table. Then planning has to go on.
        let real = if spent { solve(true).ok() } else { None };
        let (front, plans, proven) = match real {
            Some(result) => result,
            None => {
                check_table(&demand, limits, &ratios, &usable(false))?;
                solve(false)?
            }
        };
        let missing: BTreeSet<usize> = front
            .iter()
            .flatten()
            .map(|usage| usage.ratio)
            .filter(|ratio| matches!(lengths[*ratio], Length::Guess(_)))
            .collect();
        if missing.is_empty() {
            return Ok(Planned {
                plans,
                all_ratios: complete,
                proven: proven && !spent,
                stable: !spent,
                nested,
            });
        }
        for index in missing {
            let length = markers.nest(&ratios[index]).map_err(PlanError::Marker)?;
            lengths[index] = Length::Real(length);
            nested += 1;
        }
        for plan in front {
            if !earlier.contains(&plan) {
                earlier.push(plan);
            }
        }
    }
}

/// Every size has to fit on the table on its own. A longer ratio with the same
/// size would not fit either.
fn check_table<E>(
    demand: &Demand,
    limits: &Limits,
    ratios: &[Ratio],
    lengths: &[Option<Um>],
) -> Result<(), PlanError<E>> {
    for size in &demand.sizes {
        let alone = Ratio::from([(size.clone(), limits.ratio_step)]);
        let known = ratios.iter().position(|ratio| *ratio == alone);
        if known.is_some_and(|index| lengths[index].is_none()) {
            return Err(PlanError::TableTooShort(size.clone()));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
enum Length {
    Guess(Um),
    Real(Um),
}

/// How much longer the real markers are than their estimates, on average.
fn learned_scale<M: Markers>(ratios: &[Ratio], lengths: &[Length], markers: &M) -> f64 {
    let (mut real, mut guess) = (0.0, 0.0);
    for (ratio, length) in ratios.iter().zip(lengths) {
        if let Length::Real(length) = length {
            real += length.0 as f64;
            guess += markers.estimate(ratio).0 as f64;
        }
    }
    if guess > 0.0 { real / guess } else { 1.0 }
}

/// The accepted quantities.
struct Demand {
    sizes: Vec<String>,
    colours: Vec<String>,
    /// Size, colour, least and largest quantity.
    lines: Vec<DemandLine>,
}

struct DemandLine {
    size: usize,
    colour: usize,
    ordered: u32,
    least: u32,
    most: u32,
}

impl Demand {
    fn new(order: &[OrderLine], limits: &Limits) -> Self {
        let mut total: BTreeMap<(&str, &str), u32> = BTreeMap::new();
        for line in order.iter().filter(|line| line.quantity > 0) {
            let sum = total.entry((&line.size, &line.colour)).or_default();
            *sum = sum.saturating_add(line.quantity);
        }
        // In the order in which the user gave them.
        let mut sizes: Vec<String> = Vec::new();
        let mut colours: Vec<String> = Vec::new();
        for line in order.iter().filter(|line| line.quantity > 0) {
            if !sizes.contains(&line.size) {
                sizes.push(line.size.clone());
            }
            if !colours.contains(&line.colour) {
                colours.push(line.colour.clone());
            }
        }
        let position = |list: &[String], name: &str| list.iter().position(|n| n == name);
        let share = |quantity: u32, percent: u16| u64::from(quantity) * u64::from(percent) / 10_000;
        let lines = total
            .into_iter()
            .filter_map(|((size, colour), ordered)| {
                let under = u32::try_from(share(ordered, limits.under)).unwrap_or(ordered);
                let over = u32::try_from(share(ordered, limits.over)).unwrap_or(ordered);
                Some(DemandLine {
                    size: position(&sizes, size)?,
                    colour: position(&colours, colour)?,
                    ordered,
                    least: ordered.saturating_sub(under),
                    most: ordered.saturating_add(over),
                })
            })
            .collect();
        Self {
            sizes,
            colours,
            lines,
        }
    }

    /// What is accepted of one size in one colour. Nothing, if it was not
    /// ordered.
    fn range(&self, size: usize, colour: usize) -> (u32, u32) {
        self.lines
            .iter()
            .find(|l| l.size == size && l.colour == colour)
            .map_or((0, 0), |l| (l.least, l.most))
    }
}
