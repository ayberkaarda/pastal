//! Finds good size ratios for a fixed number of lays by simulated annealing.
//!
//! With many sizes there are thousands of ratios, and the integer model does
//! not get far with them. This search changes ratios and plies together. It
//! proves nothing, but it only returns plans that meet the quantities.

use std::collections::HashMap;

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

use crate::model::{Model, Usage};

const RESTARTS: u64 = 12;
const STEPS: u32 = 60_000;
/// A missing or surplus garment costs this many times the cloth of one.
const PENALTY: (f64, f64) = (0.3, 6.0);

pub(crate) struct Search<'a> {
    model: &'a Model<'a>,
    /// Position of each ratio in the list of the model, by counts per size.
    index: HashMap<Vec<u32>, usize>,
    /// Metres of cloth per unit of plies, by ratio.
    cloth: Vec<Option<f64>>,
    /// Least and largest quantity by size and colour.
    ranges: Vec<Vec<(i64, i64)>>,
    /// Metres of cloth for an average garment.
    garment: f64,
}

#[derive(Clone)]
struct State {
    ratios: Vec<Vec<u32>>,
    units: Vec<Vec<u32>>,
    made: Vec<Vec<i64>>,
    cloth: f64,
    wrong: i64,
}

impl<'a> Search<'a> {
    pub fn new(model: &'a Model<'a>) -> Self {
        let sizes = 0..model.demand.sizes.len();
        let index = (0..model.ratios.len())
            .map(|ratio| {
                (
                    sizes.clone().map(|s| model.count(ratio, s)).collect(),
                    ratio,
                )
            })
            .collect();
        let cloth: Vec<_> = (0..model.ratios.len())
            .map(|ratio| model.cloth(ratio))
            .collect();
        let garment = cloth
            .iter()
            .zip(model.ratios)
            .filter_map(|(cloth, ratio)| {
                Some((*cloth)? / f64::from(ratio.values().sum::<u32>().max(1)))
            })
            .fold(f64::INFINITY, f64::min);
        let ranges = sizes
            .map(|size| {
                (0..model.demand.colours.len())
                    .map(|colour| {
                        let (least, most) = model.demand.range(size, colour);
                        (i64::from(least), i64::from(most))
                    })
                    .collect()
            })
            .collect();
        Self {
            model,
            index,
            cloth,
            ranges,
            garment,
        }
    }

    /// The plan with the least cloth that a few searches find with this many
    /// lays, if they find one.
    pub fn plan(&self, lays: usize) -> Option<Vec<Usage>> {
        let states: Vec<State> = (0..RESTARTS)
            .into_par_iter()
            .map(|restart| {
                let mut rng = ChaCha8Rng::seed_from_u64(lays as u64);
                rng.set_stream(restart);
                self.anneal(lays, &mut rng)
            })
            .collect();
        states
            .iter()
            .filter(|state| state.wrong == 0)
            .min_by(|a, b| a.cloth.total_cmp(&b.cloth))
            .map(|state| self.usage(state))
    }

    /// Lays with the same ratio are counted together.
    fn usage(&self, state: &State) -> Vec<Usage> {
        let mut usage: Vec<Usage> = Vec::new();
        for (ratio, units) in state.ratios.iter().zip(&state.units) {
            let Some(ratio) = self.index.get(ratio).copied() else {
                continue;
            };
            match usage.iter_mut().find(|u| u.ratio == ratio) {
                Some(same) => {
                    for (sum, units) in same.units.iter_mut().zip(units) {
                        *sum += units;
                    }
                }
                None => usage.push(Usage {
                    ratio,
                    units: units.clone(),
                }),
            }
        }
        usage.retain(|u| u.units.iter().any(|units| *units > 0));
        usage
    }

    fn anneal(&self, lays: usize, rng: &mut ChaCha8Rng) -> State {
        let mut state = self.start(lays, rng);
        let mut best = state.clone();
        let step = self.model.limits.ratio_step;
        let room = self.model.units_per_lay();
        let (sizes, colours) = (self.ranges.len(), self.model.demand.colours.len());
        for i in 0..STEPS {
            let progress = f64::from(i) / f64::from(STEPS);
            let heat = self.garment * 8.0 * (1e-3f64).powf(progress);
            let penalty = self.garment * (PENALTY.0 + (PENALTY.1 - PENALTY.0) * progress);
            let energy = |s: &State| s.cloth + penalty * s.wrong as f64;
            let before = energy(&state);

            let lay = rng.random_range(0..lays);
            let mut ratio = state.ratios[lay].clone();
            let mut units = state.units[lay].clone();
            let mut other = None;
            match rng.random_range(0..10) {
                0..4 => {
                    let colour = rng.random_range(0..colours);
                    change(&mut units[colour], rng);
                }
                4..6 => {
                    let size = rng.random_range(0..sizes);
                    if rng.random_bool(0.5) {
                        ratio[size] += step;
                    } else {
                        ratio[size] = ratio[size].saturating_sub(step);
                    }
                }
                6..8 => {
                    let (from, to) = (rng.random_range(0..sizes), rng.random_range(0..sizes));
                    if from == to || ratio[from] < step {
                        continue;
                    }
                    ratio[from] -= step;
                    ratio[to] += step;
                }
                _ => {
                    // Plies move to another lay.
                    let to = rng.random_range(0..lays);
                    let colour = rng.random_range(0..colours);
                    let own = units[colour];
                    change(&mut units[colour], rng);
                    let sum = own + state.units[to][colour];
                    if to == lay || units[colour] > sum {
                        continue;
                    }
                    let mut moved = state.units[to].clone();
                    moved[colour] = sum - units[colour];
                    if moved.iter().sum::<u32>() > room {
                        continue;
                    }
                    other = Some((to, moved));
                }
            }
            if units.iter().sum::<u32>() > room || !self.is_usable(&ratio) {
                continue;
            }
            let old = self.set(&mut state, lay, ratio, units);
            let old_other = other.map(|(to, moved)| {
                let ratio = state.ratios[to].clone();
                (to, self.set(&mut state, to, ratio, moved))
            });
            let worse = energy(&state) - before;
            if worse <= 0.0 || rng.random::<f64>() < (-worse / heat).exp() {
                if (state.wrong, state.cloth) < (best.wrong, best.cloth) {
                    best.clone_from(&state);
                }
            } else {
                if let Some((to, (ratio, units))) = old_other {
                    self.set(&mut state, to, ratio, units);
                }
                self.set(&mut state, lay, old.0, old.1);
            }
        }
        best
    }

    fn is_usable(&self, ratio: &Vec<u32>) -> bool {
        self.index
            .get(ratio)
            .is_some_and(|index| self.cloth[*index].is_some())
    }

    /// Random usable ratios, with the plies spread evenly.
    fn start(&self, lays: usize, rng: &mut ChaCha8Rng) -> State {
        let (sizes, colours) = (self.ranges.len(), self.model.demand.colours.len());
        let mut state = State {
            ratios: vec![vec![0; sizes]; lays],
            units: vec![vec![0; colours]; lays],
            made: vec![vec![0; colours]; sizes],
            cloth: 0.0,
            wrong: self.ranges.iter().flatten().map(|(least, _)| least).sum(),
        };
        let usable: Vec<usize> = (0..self.cloth.len())
            .filter(|ratio| self.cloth[*ratio].is_some())
            .collect();
        let units = self.model.units_per_lay() / (2 * colours as u32);
        for lay in 0..lays {
            // Of a few random ratios the largest, because it wastes least.
            let ratio = (0..4)
                .map(|_| usable[rng.random_range(0..usable.len())])
                .max_by_key(|ratio| self.model.ratios[*ratio].values().sum::<u32>());
            if let Some(ratio) = ratio {
                let counts = (0..sizes).map(|s| self.model.count(ratio, s)).collect();
                self.set(&mut state, lay, counts, vec![units; colours]);
            }
        }
        state
    }

    /// Replaces a lay and brings the sums up to date. Returns what was there.
    fn set(
        &self,
        state: &mut State,
        lay: usize,
        ratio: Vec<u32>,
        units: Vec<u32>,
    ) -> (Vec<u32>, Vec<u32>) {
        let cloth = |ratio: &Vec<u32>, units: &[u32]| {
            let plies = f64::from(units.iter().sum::<u32>());
            let index = self.index.get(ratio);
            index.and_then(|i| self.cloth[*i]).unwrap_or(0.0) * plies
        };
        state.cloth += cloth(&ratio, &units) - cloth(&state.ratios[lay], &state.units[lay]);
        for (size, ranges) in self.ranges.iter().enumerate() {
            for (colour, (least, most)) in ranges.iter().enumerate() {
                let before = i64::from(state.ratios[lay][size] * state.units[lay][colour]);
                let after = i64::from(ratio[size] * units[colour]);
                if before != after {
                    let wrong = |made: i64| (least - made).max(made - most).max(0);
                    let made = &mut state.made[size][colour];
                    state.wrong -= wrong(*made);
                    *made += after - before;
                    state.wrong += wrong(*made);
                }
            }
        }
        (
            std::mem::replace(&mut state.ratios[lay], ratio),
            std::mem::replace(&mut state.units[lay], units),
        )
    }
}

/// Small changes are as likely as large ones.
fn change(units: &mut u32, rng: &mut ChaCha8Rng) {
    let largest = 1 + *units / if rng.random_bool(0.5) { 3 } else { 20 };
    let by = rng.random_range(1..=largest);
    *units = if rng.random_bool(0.5) {
        *units + by
    } else {
        units.saturating_sub(by)
    };
}
