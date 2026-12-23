//! Size ratios that a marker may have.

use std::collections::BTreeMap;

use crate::{Demand, Limits};

/// Garments per size.
pub type Ratio = BTreeMap<String, u32>;

/// More ratios than this are not considered.
pub const MAX_PATTERNS: usize = 20_000;
/// The enumeration itself stops here.
const MAX_ENUMERATED: usize = 200_000;

pub(crate) struct Patterns {
    pub ratios: Vec<Ratio>,
    /// Whether nothing was left out.
    pub complete: bool,
}

impl Patterns {
    pub fn new(demand: &Demand, limits: &Limits) -> Self {
        let most: Vec<u32> = (0..demand.sizes.len())
            .map(|size| {
                let quantities = demand.lines.iter().filter(|l| l.size == size);
                quantities.map(|l| l.most).max().unwrap_or(0)
            })
            .collect();
        let mut found = Vec::new();
        let mut current = vec![0; most.len()];
        let mut complete = true;
        enumerate(
            0,
            limits.max_garments,
            limits.ratio_step,
            &most,
            &mut current,
            &mut |counts| {
                if found.len() == MAX_ENUMERATED {
                    complete = false;
                    return false;
                }
                found.push(counts.to_vec());
                true
            },
        );
        if found.len() > MAX_PATTERNS {
            complete = false;
            keep_the_useful(&mut found, demand);
        }
        let ratios = found
            .into_iter()
            .map(|counts| {
                let named = demand.sizes.iter().cloned().zip(counts);
                named.filter(|(_, count)| *count > 0).collect()
            })
            .collect();
        Self { ratios, complete }
    }
}

/// All combinations with at least one and at most `room` garments. Returns
/// `false` once `visit` does.
fn enumerate(
    size: usize,
    room: u32,
    step: u32,
    most: &[u32],
    current: &mut Vec<u32>,
    visit: &mut impl FnMut(&[u32]) -> bool,
) -> bool {
    let Some(limit) = most.get(size) else {
        return current.iter().all(|c| *c == 0) || visit(current);
    };
    let mut count = 0;
    while count <= room.min(*limit) {
        current[size] = count;
        if !enumerate(size + 1, room - count, step, most, current, visit) {
            return false;
        }
        count += step;
    }
    current[size] = 0;
    true
}

/// Keeps ratios of a single size, which can always correct a quantity, and
/// otherwise those that are closest to the mix of sizes of some colour.
fn keep_the_useful(found: &mut Vec<Vec<u32>>, demand: &Demand) {
    let mixes: Vec<Vec<f64>> = (0..demand.colours.len())
        .map(|colour| {
            let mut mix = vec![0.0; demand.sizes.len()];
            for line in demand.lines.iter().filter(|l| l.colour == colour) {
                mix[line.size] = f64::from(line.ordered);
            }
            let total: f64 = mix.iter().sum();
            mix.iter().map(|m| m / total).collect()
        })
        .collect();
    let mut ranked: Vec<(bool, f64, Vec<u32>)> = found
        .drain(..)
        .map(|counts| {
            let single = counts.iter().filter(|c| **c > 0).count() == 1;
            let total = f64::from(counts.iter().sum::<u32>());
            let distance = |mix: &Vec<f64>| -> f64 {
                let parts = mix.iter().zip(&counts);
                parts.map(|(m, c)| (m - f64::from(*c) / total).abs()).sum()
            };
            let nearest = mixes.iter().map(distance).fold(f64::INFINITY, f64::min);
            // Long markers waste less, so they win among equally close ones.
            (!single, nearest - 0.02 * total, counts)
        })
        .collect();
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    ranked.truncate(MAX_PATTERNS);
    found.extend(ranked.into_iter().map(|(_, _, counts)| counts));
}
