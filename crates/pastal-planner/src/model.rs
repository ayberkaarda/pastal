//! The integer model: how many plies of each colour to cut with each ratio.

use std::collections::BTreeMap;

use microlp::{
    ComparisonOp, Error, OptimizationDirection, Problem, SolutionStatus, SolveOptions, SolveOutcome,
};
use pastal_geom::Um;

use crate::{Demand, Lay, Limits, OrderLine, Plan, PlanError, Ratio, search::Search};

/// Branches of the search tree that are looked at per model. Counting them
/// keeps the result independent of the speed of the computer.
const MAX_NODES: u64 = 4_000;
/// With more ratios than this, a search takes the place of the exact model.
const EXACT_RATIOS: usize = 60;
/// More lays than this are only planned if nothing else is possible.
const MAX_LAYS: u32 = 40;

/// How a plan uses one ratio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Usage {
    pub ratio: usize,
    /// Plies, or pairs of plies, per colour.
    pub units: Vec<u32>,
}

#[derive(Clone, Copy)]
enum Goal {
    FewestLays,
    LeastFabric { max_lays: Option<u32> },
}

pub(crate) struct Model<'a> {
    pub demand: &'a Demand,
    pub limits: &'a Limits,
    pub ratios: &'a [Ratio],
    /// Lengths of the markers. Ratios without a length are not used.
    pub lengths: &'a [Option<Um>],
    /// Plans from earlier rounds, which had other lengths.
    pub earlier: &'a [Vec<Usage>],
}

/// Plans of which none is worse than another one in both cloth and lays.
struct Front<'a> {
    model: &'a Model<'a>,
    found: Vec<(Plan, Vec<Usage>)>,
}

impl<'a> Front<'a> {
    fn new(model: &'a Model<'a>) -> Self {
        Self {
            model,
            found: Vec::new(),
        }
    }

    fn add(&mut self, usage: Vec<Usage>) {
        let plan = self.model.plan(&usage);
        let better = |other: &Plan, than: &Plan| {
            other.fabric <= than.fabric && other.lays.len() <= than.lays.len()
        };
        if !self.found.iter().any(|(other, _)| better(other, &plan)) {
            self.found.retain(|(other, _)| !better(&plan, other));
            self.found.push((plan, usage));
        }
    }

    /// Whether there are three plans, and one more lay cannot give a better
    /// one, because no plan needs less cloth than `least`.
    fn is_settled(&self, least: Um, lays: u32) -> bool {
        let lay_cost = self.model.limits.lay_cost;
        let next = least.0 + lay_cost.0 * i64::from(lays + 1);
        let best = self.found.iter().map(|(plan, _)| plan.cost(lay_cost)).min();
        self.found.len() >= 3 && best.is_some_and(|best| next >= best)
    }

    fn best(mut self) -> Vec<Vec<Usage>> {
        let lay_cost = self.model.limits.lay_cost;
        self.found
            .sort_by_key(|(plan, _)| (plan.cost(lay_cost), plan.lays.len()));
        self.found.truncate(3);
        self.found.into_iter().map(|(_, usage)| usage).collect()
    }
}

impl Model<'_> {
    /// The best plan and up to two others with a different trade-off between
    /// cloth and lays, and whether all of them are proven.
    pub fn front<E>(&self) -> Result<(Vec<Vec<Usage>>, bool), PlanError<E>> {
        let all: Vec<usize> = (0..self.ratios.len())
            .filter(|ratio| self.lengths[*ratio].is_some())
            .collect();
        if all.len() <= EXACT_RATIOS {
            self.exact_front(&all)
        } else {
            Ok((self.searched_front()?, false))
        }
    }

    /// For every number of lays the least fabric is found. No more lays are
    /// tried once they cannot pay for themselves.
    fn exact_front<E>(&self, all: &[usize]) -> Result<(Vec<Vec<Usage>>, bool), PlanError<E>> {
        let mut front = Front::new(self);
        let (fewest, mut proven) = self.solve(all, Goal::FewestLays, self.simple())?;
        let any = Goal::LeastFabric { max_lays: None };
        let (free, sure) = self.solve(all, any, Some(fewest.clone()))?;
        proven &= sure;
        let least_fabric = self.plan(&free).fabric;
        let first = self.plan(&fewest).lays.len() as u32;
        let last = self.plan(&free).lays.len() as u32;
        front.add(fewest.clone());
        // A plan for fewer lays is also a plan for more lays, and a start.
        let mut known = fewest;
        for lays in first..last {
            let goal = Goal::LeastFabric {
                max_lays: Some(lays),
            };
            let (usage, sure) = self.solve(all, goal, Some(known))?;
            proven &= sure;
            known = usage.clone();
            front.add(usage);
            if front.is_settled(least_fabric, lays) {
                break;
            }
        }
        front.add(free);
        Ok((front.best(), proven))
    }

    /// The same by simulated annealing, for each number of lays. The integer
    /// model does not get anywhere with so many ratios.
    fn searched_front<E>(&self) -> Result<Vec<Vec<Usage>>, PlanError<E>> {
        let simple = self.simple().ok_or(PlanError::Impossible)?;
        let cloth = |usage: &Vec<Usage>| self.plan(usage).fabric;
        let mut front = Front::new(self);
        let mut earlier: Vec<&Vec<Usage>> = self.earlier.iter().collect();
        // A marker may have become longer than the table in the meantime.
        earlier.retain(|plan| plan.iter().all(|u| self.lengths[u.ratio].is_some()));
        for plan in &earlier {
            front.add((*plan).clone());
        }
        let search = Search::new(self);
        let mut known: Option<Vec<Usage>> = None;
        // How often in a row another lay has not saved any cloth.
        let mut useless = 0;
        for lays in self.least_lays()..=MAX_LAYS {
            let before = known.as_ref().map(cloth);
            let earlier = earlier
                .iter()
                .filter(|plan| self.plan(plan).lays.len() <= lays as usize);
            let Some(usage) = search
                .plan(lays as usize)
                .into_iter()
                .chain(known)
                .chain(earlier.map(|plan| (*plan).clone()))
                .min_by_key(cloth)
            else {
                known = None;
                continue;
            };
            let fabric = cloth(&usage);
            useless = if before.is_some_and(|before| fabric >= before) {
                useless + 1
            } else {
                0
            };
            front.add(usage.clone());
            known = Some(usage);
            if useless == 2 || front.is_settled(fabric, lays) {
                break;
            }
        }
        if known.is_none() {
            front.add(simple);
        }
        Ok(front.best())
    }

    /// Metres of cloth for one ply, or one pair of plies.
    pub fn cloth(&self, ratio: usize) -> Option<f64> {
        let ply = (self.lengths[ratio]? + self.limits.end_loss).to_mm() / 1_000.0;
        Some(ply * f64::from(self.limits.plies_per_unit()))
    }

    /// Pairs of plies that fit into one lay, or single plies.
    pub fn units_per_lay(&self) -> u32 {
        self.limits.max_plies / self.limits.plies_per_unit()
    }

    pub fn count(&self, ratio: usize, size: usize) -> u32 {
        let name = &self.demand.sizes[size];
        self.ratios[ratio].get(name).copied().unwrap_or(0)
    }

    /// Every size on its own: rarely good, but almost always possible.
    pub fn simple(&self) -> Option<Vec<Usage>> {
        let mut usage: Vec<Usage> = Vec::new();
        for line in &self.demand.lines {
            let (ratio, count) = (0..self.ratios.len()).find_map(|ratio| {
                let count = self.count(ratio, line.size);
                let alone = self.ratios[ratio].len() == 1;
                let smallest = count == self.limits.ratio_step;
                (alone && smallest && self.lengths[ratio].is_some()).then_some((ratio, count))
            })?;
            let units = line.ordered.div_ceil(count);
            let units = if units * count > line.most {
                units - 1
            } else {
                units
            };
            if units * count < line.least {
                return None;
            }
            let place = usage.iter().position(|u| u.ratio == ratio);
            let place = place.unwrap_or_else(|| {
                usage.push(Usage {
                    ratio,
                    units: vec![0; self.demand.colours.len()],
                });
                usage.len() - 1
            });
            usage[place].units[line.colour] = units;
        }
        Some(usage)
    }

    /// No plan has fewer lays: each one gives a limited number of garments.
    fn least_lays(&self) -> u32 {
        let least: u32 = self.demand.lines.iter().map(|l| l.least).sum();
        let most_garments = (0..self.ratios.len())
            .filter(|ratio| self.lengths[*ratio].is_some())
            .map(|ratio| self.ratios[ratio].values().sum::<u32>())
            .max()
            .unwrap_or(1);
        least.div_ceil(most_garments.saturating_mul(self.units_per_lay()).max(1))
    }

    fn solve<E>(
        &self,
        only: &[usize],
        goal: Goal,
        start: Option<Vec<Usage>>,
    ) -> Result<(Vec<Usage>, bool), PlanError<E>> {
        let mut problem = Problem::new(OptimizationDirection::Minimize);
        let mut units = Vec::new();
        let mut lays = Vec::new();
        let mut lay_of = Vec::new();
        for &ratio in only {
            let Some(cloth) = self.cloth(ratio) else {
                continue;
            };
            let (per_unit, per_lay) = match goal {
                Goal::FewestLays => (0.0, 1.0),
                Goal::LeastFabric { .. } => (cloth, 0.0),
            };
            let mut row = Vec::new();
            for colour in 0..self.demand.colours.len() {
                // A ratio may not contain a size that nobody ordered.
                let most = (0..self.demand.sizes.len())
                    .filter(|size| self.count(ratio, *size) > 0)
                    .map(|size| self.demand.range(size, colour).1 / self.count(ratio, size))
                    .min()
                    .unwrap_or(0);
                if most > 0 {
                    let variable = problem.add_integer_var(per_unit, (0.0, f64::from(most)));
                    row.push((variable, 1.0));
                    units.push((ratio, colour, variable));
                }
            }
            if row.is_empty() {
                continue;
            }
            let lay = problem.add_integer_var(per_lay, (0.0, f64::INFINITY));
            lays.push((lay, 1.0));
            lay_of.push((ratio, lay));
            row.push((lay, -f64::from(self.units_per_lay())));
            problem.add_constraint(&row, ComparisonOp::Le, 0.0);
        }
        for line in &self.demand.lines {
            let terms: Vec<_> = units
                .iter()
                .filter(|(_, colour, _)| *colour == line.colour)
                .map(|(ratio, _, v)| (*v, f64::from(self.count(*ratio, line.size))))
                .filter(|(_, count)| *count > 0.0)
                .collect();
            if terms.is_empty() {
                return Err(PlanError::Impossible);
            }
            problem.add_constraint(&terms, ComparisonOp::Ge, f64::from(line.least));
            problem.add_constraint(&terms, ComparisonOp::Le, f64::from(line.most));
        }
        if let Goal::LeastFabric {
            max_lays: Some(max),
        } = goal
        {
            problem.add_constraint(&lays, ComparisonOp::Le, f64::from(max));
        }

        problem.add_constraint(&lays, ComparisonOp::Ge, f64::from(self.least_lays()));

        let mut options = SolveOptions::default();
        options.warm_start = start.map(|usage| {
            let used = |ratio: usize| usage.iter().find(|u| u.ratio == ratio);
            let plies = units.iter().map(|(ratio, colour, variable)| {
                let value = used(*ratio).map_or(0, |u| u.units[*colour]);
                (*variable, f64::from(value))
            });
            let lays = lay_of.iter().map(|(ratio, variable)| {
                let total: u32 = used(*ratio).map_or(0, |u| u.units.iter().sum());
                (*variable, f64::from(total.div_ceil(self.units_per_lay())))
            });
            plies.chain(lays).collect()
        });
        options.node_limit = Some(MAX_NODES);
        let outcome = problem.solve_with(options).map_err(|error| match error {
            Error::Infeasible => PlanError::Impossible,
            other => PlanError::Model(other.to_string()),
        })?;
        let SolveOutcome::Solution(solution) = outcome else {
            return Err(PlanError::Model("no plan within the node limit".into()));
        };
        let mut usage: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
        for (ratio, colour, variable) in units {
            let value = solution.var_value(variable).round().max(0.0) as u32;
            if value > 0 {
                let empty = || vec![0; self.demand.colours.len()];
                usage.entry(ratio).or_insert_with(empty)[colour] = value;
            }
        }
        let usage: Vec<Usage> = usage
            .into_iter()
            .map(|(ratio, units)| Usage { ratio, units })
            .collect();
        // The model works with rounded numbers. This check does not.
        if !self.is_accepted(&usage) {
            return Err(PlanError::Model("the quantities are not met".into()));
        }
        Ok((usage, solution.status() == SolutionStatus::Optimal))
    }

    fn is_accepted(&self, usage: &[Usage]) -> bool {
        (0..self.demand.sizes.len()).all(|size| {
            (0..self.demand.colours.len()).all(|colour| {
                let garments: u32 = usage
                    .iter()
                    .map(|u| self.count(u.ratio, size) * u.units[colour])
                    .sum();
                let (least, most) = self.demand.range(size, colour);
                (least..=most).contains(&garments)
            })
        })
    }

    /// Splits the plies into lays and adds everything up.
    pub fn plan(&self, usage: &[Usage]) -> Plan {
        let per_unit = self.limits.plies_per_unit();
        let mut lays = Vec::new();
        let mut garments: BTreeMap<(String, String), u32> = BTreeMap::new();
        let (mut fabric, mut end_loss) = (0, 0);
        for used in usage {
            let ratio = &self.ratios[used.ratio];
            let marker_length = self.lengths[used.ratio].unwrap_or(Um::ZERO);
            let mut plies = BTreeMap::new();
            let mut room = self.units_per_lay();
            for (colour, units) in self.demand.colours.iter().zip(&used.units) {
                let mut left = *units;
                while left > 0 {
                    let now = left.min(room);
                    plies.insert(colour.clone(), now * per_unit);
                    left -= now;
                    room -= now;
                    if room == 0 {
                        lays.push(Lay {
                            ratio: ratio.clone(),
                            marker_length,
                            plies: std::mem::take(&mut plies),
                        });
                        room = self.units_per_lay();
                    }
                }
                for (size, count) in ratio {
                    if *units > 0 {
                        *garments.entry((size.clone(), colour.clone())).or_insert(0) +=
                            count * units;
                    }
                }
                let plies = i64::from(units * per_unit);
                fabric += plies * (marker_length + self.limits.end_loss).0;
                end_loss += plies * self.limits.end_loss.0;
            }
            if !plies.is_empty() {
                lays.push(Lay {
                    ratio: ratio.clone(),
                    marker_length,
                    plies,
                });
            }
        }
        Plan {
            lays,
            fabric: Um(fabric),
            end_loss: Um(end_loss),
            garments: garments
                .into_iter()
                .map(|((size, colour), quantity)| OrderLine {
                    size,
                    colour,
                    quantity,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use pastal_model::Spreading;
    use proptest::prelude::*;

    use super::*;
    use crate::patterns::Patterns;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20))]

        /// Where the exact model has the answer, the search has to come close.
        #[test]
        fn the_search_comes_within_one_per_cent_of_the_proven_plan(
            quantities in prop::collection::vec(1u32..60, 3),
            max_plies in 5u32..30,
            lay_cost in 0i32..6_000,
        ) {
            let order: Vec<OrderLine> = ["S", "M", "L"]
                .iter()
                .zip(quantities)
                .map(|(size, quantity)| OrderLine {
                    size: (*size).to_owned(),
                    colour: "LACI".to_owned(),
                    quantity,
                })
                .collect();
            let limits = Limits {
                max_plies,
                max_length: Um::from_mm(6_000),
                max_garments: 4,
                under: 0,
                over: 500,
                end_loss: Um::from_mm(40),
                lay_cost: Um::from_mm(lay_cost),
                layers: Spreading::FaceUp,
                ratio_step: 1,
            };
            let demand = Demand::new(&order, &limits);
            let ratios = Patterns::new(&demand, &limits).ratios;
            let lengths: Vec<Option<Um>> = ratios
                .iter()
                .map(|ratio| {
                    let sizes = [("S", 610), ("M", 650), ("L", 700)];
                    let count = |size: &str| ratio.get(size).map_or(0, |n: &u32| *n as i32);
                    let sum: i32 = sizes.iter().map(|(s, length)| count(s) * length).sum();
                    Some(Um::from_mm(sum + 150))
                })
                .collect();
            let model = Model {
                demand: &demand,
                limits: &limits,
                ratios: &ratios,
                lengths: &lengths,
                earlier: &[],
            };
            let all: Vec<usize> = (0..ratios.len()).collect();
            let cost = |front: &[Vec<Usage>]| model.plan(&front[0]).cost(limits.lay_cost);
            let (exact, proven) = model.exact_front::<()>(&all).map_err(|e| {
                TestCaseError::fail(format!("{e:?}"))
            })?;
            let searched = model.searched_front::<()>().map_err(|e| {
                TestCaseError::fail(format!("{e:?}"))
            })?;
            let (exact, searched) = (cost(&exact), cost(&searched));
            prop_assert!(searched as f64 <= exact as f64 * 1.01, "{searched} against {exact}");
            prop_assert!(!proven || searched >= exact, "{searched} against {exact}");
        }
    }
}
