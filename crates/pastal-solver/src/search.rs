//! One restart: a constructive start, then shrinking with guided local search.

use rand::{RngExt, SeedableRng, seq::SliceRandom};
use rand_chacha::ChaCha8Rng;

use crate::{
    SolveError,
    lattice::{Garment, Matching, Phase},
    layout::{Entity, Layout, Room, Scratch, Spot},
    problem::Problem,
    watch::Watch,
};

/// Positions tried per move: anywhere, and near the current position.
const SAMPLES_ANYWHERE: usize = 50;
const SAMPLES_NEARBY: usize = 25;
/// Positions tried that line up with the sides of other pieces.
const SAMPLES_ALIGNED: usize = 10;
/// Samples that are refined by a local search.
const REFINED: usize = 3;
/// Passes without progress before a separation starts over from its best
/// state, and how often it may do so.
const PATIENCE: usize = 100;
const STRIKES: usize = 3;
/// The weight of an overlap grows by up to this factor per pass while it
/// persists, and shrinks slowly afterwards.
const WEIGHT_GROWTH: (f32, f32) = (1.1, 1.5);
const WEIGHT_DECAY: f32 = 0.95;
/// How often an item tries to move together with the items that share its
/// place in the pattern.
const SHIFT_CHANCE: f64 = 0.2;
/// Part of the strip that is cut off per step: first, largest and smallest.
const EXPLORE_STEPS: (f32, f32, f32) = (0.02, 0.02, 0.001);
const COMPRESS_STEPS: (f32, f32) = (0.0005, 0.000_01);
/// Share of the budget for exploration. The rest is for compaction.
pub(crate) const EXPLORE_SHARE: f64 = 0.8;

/// A complete layout without overlaps.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    pub length: f32,
    pub spots: Vec<Spot>,
}

pub(crate) struct Search<'a> {
    problem: &'a Problem,
    layout: Layout<'a>,
    scratch: Scratch,
    rng: ChaCha8Rng,
    watch: &'a Watch<'a>,
    /// Moves made so far.
    moves: u64,
    /// Weight per pair of items, and per item and zone, in one table.
    weights: Vec<f32>,
    /// Measured overlap per pair, in the same order.
    overlaps: Vec<f32>,
    columns: usize,
    explore_step: f32,
    compress_step: f32,
}

impl<'a> Search<'a> {
    pub fn new(
        problem: &'a Problem,
        seed: u64,
        restart: u64,
        watch: &'a Watch<'a>,
    ) -> Result<Self, SolveError> {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        rng.set_stream(restart);
        let columns = problem.items.len() + problem.zones.len();
        let cells = problem.items.len() * columns;
        Ok(Self {
            problem,
            layout: Layout::new(problem)?,
            scratch: Scratch::new(problem),
            rng,
            watch,
            moves: 0,
            weights: vec![1.0; cells],
            overlaps: vec![0.0; cells],
            columns,
            explore_step: EXPLORE_STEPS.0,
            compress_step: COMPRESS_STEPS.0,
        })
    }

    /// A complete marker to begin with.
    pub fn start(&mut self) -> Result<Found, SolveError> {
        if !self.locked_pieces_agree() {
            return Err(SolveError::Locked);
        }
        if !self.take_over() {
            self.construct().ok_or(SolveError::Cancelled)?;
        }
        let found = self.found().ok_or(SolveError::Cancelled)?;
        self.watch.report(found.length, &found.spots);
        Ok(found)
    }

    /// Whether the locked pieces lie inside, meet the pattern, and do not
    /// touch each other or a flaw. They are on the fabric afterwards.
    fn locked_pieces_agree(&mut self) -> bool {
        self.layout.length = self.problem.longest;
        for item in 0..self.problem.items.len() {
            let entry = &self.problem.items[item];
            let (Some(_), Some(spot)) = (entry.locked, entry.start) else {
                continue;
            };
            let room = self.layout.room(item, spot.direction);
            let inside = |v: f32, range: (f32, f32)| v >= range.0 - 0.06 && v <= range.1 + 0.06;
            let on_pattern = self.problem.meets_pattern(item, spot);
            if !on_pattern
                || !inside(spot.x, room.x)
                || !inside(spot.y, room.y)
                || self.layout.collides(item, spot, &mut self.scratch)
            {
                return false;
            }
            self.layout.place(item, spot);
        }
        true
    }

    /// Uses the marker that the search was given. Small conflicts are solved
    /// on the spot. Returns `false` if that does not work.
    fn take_over(&mut self) -> bool {
        let starts: Option<Vec<Spot>> = self.problem.items.iter().map(|i| i.start).collect();
        let Some(spots) = starts else {
            return false;
        };
        if !self.problem.garments_agree(&spots) || !self.problem.groups_agree(&spots) {
            return false;
        }
        for (item, spot) in spots.iter().enumerate() {
            if self.problem.items[item].locked.is_some() {
                continue;
            }
            self.layout.length = self.problem.longest;
            // Every item of a group follows the first one.
            let phase = match self.problem.items[item].matching {
                Some(Matching::Shared(group)) => {
                    let first = self.problem.groups[group].items[0];
                    self.problem.phase_at(first, spots[first])
                }
                _ => self.problem.phase_at(item, *spot),
            };
            match self.near(item, *spot, phase) {
                Some(spot) => self.layout.place(item, spot),
                None => {
                    self.clear();
                    return false;
                }
            }
        }
        self.layout.length = self.layout.used_length();
        // A little more length each time, so that the pieces can give way.
        for _ in 0..4 {
            if self.separate(1.0, PATIENCE / 2, 1) {
                return true;
            }
            self.layout.length *= 1.02;
        }
        self.clear();
        false
    }

    /// Takes everything off the fabric that is not locked.
    fn clear(&mut self) {
        for item in 0..self.problem.items.len() {
            if self.problem.items[item].locked.is_none() {
                self.layout.remove(item);
            }
        }
    }

    fn is_locked(&self, item: usize) -> bool {
        self.problem.items[item].locked.is_some()
    }

    /// Improves a marker until this share of the budget is used up. The last
    /// part of the budget is for compaction.
    pub fn improve(&mut self, best: &mut Found, share: f64) {
        self.restore(best);
        if share <= EXPLORE_SHARE {
            self.explore(best, share);
        } else {
            self.compress(best, share);
        }
    }

    fn stopped(&self, share: f64) -> bool {
        self.watch.is_over(self.moves, share)
    }

    // ------------------------------------------------------------------
    // Constructive start

    /// Places the largest pieces first, each as close to the start as possible.
    fn construct(&mut self) -> Option<()> {
        let mut order: Vec<usize> = (0..self.problem.items.len()).collect();
        let size = |i: &usize| {
            let shape = &self.problem.shapes[self.problem.items[*i].shapes][0].shape;
            shape.surrogate().convex_hull_area * shape.diameter()
        };
        order.sort_by(|a, b| size(b).total_cmp(&size(a)));
        let mut end = 0.0f32;
        let quarters: Vec<usize> = (self.problem.garments.iter())
            .map(|g| g.quarters[self.rng.random_range(0..g.quarters.len())])
            .collect();
        order.retain(|item| !self.is_locked(*item));
        end = end.max(self.layout.used_length());
        for item in order {
            if self.watch.cancelled() {
                return None;
            }
            let quarter = self.problem.items[item].garment.map_or(0, |g| quarters[g]);
            let spot = self.first_fit(item, quarter, end);
            self.layout.place(item, spot);
            end = self.layout.used_length();
        }
        self.layout.length = end;
        Some(())
    }

    /// The phase of the placed items that this one has to match, or a new one.
    fn starting_phase(&mut self, item: usize, quarter: usize) -> Option<Phase> {
        let Matching::Shared(group) = self.problem.items[item].matching? else {
            return self.problem.first_phase(item, 0.0);
        };
        let group = &self.problem.groups[group];
        let placed = group
            .items
            .iter()
            .find_map(|i| Some((*i, self.layout.spots[*i]?)));
        match placed {
            Some((other, spot)) => self.problem.phase_at(other, spot),
            None => {
                let across = &group.across[quarter];
                let y = across[self.rng.random_range(0..across.len())];
                self.problem.first_phase(item, y)
            }
        }
    }

    fn first_fit(&mut self, item: usize, quarter: usize, end: f32) -> Spot {
        let problem = self.problem;
        let allowed = problem.directions(item, quarter);
        let phase = self.starting_phase(item, quarter);
        // Behind everything else there is always room, except for flaws.
        self.layout.length = problem.longest;
        let behind = |layout: &Layout<'_>, direction: usize, x: f32| {
            let room = layout.room(item, direction);
            let spot = Spot {
                direction,
                x: room.x.0 + x,
                y: room.y.0,
            };
            let ahead = Room {
                x: (spot.x.min(room.x.1), room.x.1),
                ..room
            };
            problem.snap(item, spot, phase, ahead)
        };
        let (direction, mut best) = allowed
            .iter()
            .find_map(|d| Some((*d, behind(&self.layout, *d, end)?)))
            .unwrap_or((
                allowed[0],
                Spot {
                    direction: allowed[0],
                    x: 0.0,
                    y: 0.0,
                },
            ));
        let step = 1.0f32.max(problem.width * 0.01);
        let mut x = end;
        while self.layout.collides(item, best, &mut self.scratch) {
            x += step;
            match behind(&self.layout, direction, x) {
                Some(next) if x < problem.longest => best = next,
                _ => break,
            }
        }
        let far = best.x;
        let score = |s: Spot| s.x + 0.05 * s.y;
        for i in 0..(SAMPLES_ANYWHERE + SAMPLES_ALIGNED) * 10 {
            let direction = allowed[self.rng.random_range(0..allowed.len())];
            let mut room = self.layout.room(item, direction);
            room.x.1 = room.x.1.min(far).max(room.x.0);
            let mut spot = if i % 6 == 0 {
                self.aligned_spot(item, direction, room)
            } else {
                random_spot(&mut self.rng, direction, room)
            };
            match problem.snap(item, spot, phase, room) {
                Some(snapped) => spot = snapped,
                None => continue,
            }
            if score(spot) >= score(best) || self.layout.collides(item, spot, &mut self.scratch) {
                continue;
            }
            // Slide towards the start and the lower edge.
            let mut step = first_step(phase, problem.width * 0.1);
            while step > 0.05 {
                let left = Spot {
                    x: (spot.x - step).max(room.x.0),
                    ..spot
                };
                let down = Spot {
                    y: (spot.y - step).max(room.y.0),
                    ..spot
                };
                let next = [left, down]
                    .into_iter()
                    .filter_map(|next| problem.snap(item, next, phase, room))
                    .find(|next| {
                        score(*next) < score(spot)
                            && !self.layout.collides(item, *next, &mut self.scratch)
                    });
                match next {
                    Some(next) => spot = next,
                    None => step *= 0.5,
                }
            }
            if score(spot) < score(best) {
                best = spot;
            }
        }
        best
    }

    // ------------------------------------------------------------------
    // Shrinking

    /// Cuts off a part of the strip, removes the overlaps, and repeats. When a
    /// length turns out to be too hard, large pieces trade places.
    fn explore(&mut self, best: &mut Found, share: f64) {
        let (_, largest, smallest) = EXPLORE_STEPS;
        let mut step = self.explore_step;
        let mut failed: Vec<(f32, Vec<Spot>)> = Vec::new();
        while !self.stopped(share) && best.length > self.problem.shortest {
            let target = (best.length * (1.0 - step)).max(self.problem.shortest);
            if !self.shorten(target) {
                // The pattern does not allow a shorter strip like this.
                self.disturb();
            }
            loop {
                if self.separate(share, PATIENCE, STRIKES) {
                    if let Some(found) = self.found()
                        && found.length < best.length
                    {
                        *best = found;
                        self.watch.report(best.length, &best.spots);
                    }
                    self.restore(best);
                    failed.clear();
                    step = (step * 1.5).min(largest);
                    break;
                }
                if self.stopped(share) {
                    break;
                }
                if step > smallest {
                    // Perhaps this was too greedy: take a smaller step.
                    step = (step * 0.4).max(smallest);
                    self.restore(best);
                    failed.clear();
                    break;
                }
                let state = (self.total_overlap(), self.spots());
                let place = failed.partition_point(|(overlap, _)| *overlap < state.0);
                failed.insert(place, state);
                failed.truncate(20);
                // Prefer the states that were almost free of overlaps.
                let skew = self.rng.random::<f32>() * self.rng.random::<f32>();
                let index = (skew * failed.len() as f32) as usize;
                if let Some((_, spots)) = failed.get(index) {
                    let spots = spots.clone();
                    self.set_spots(&spots);
                }
                self.disturb();
            }
        }
        self.explore_step = step;
        self.restore(best);
    }

    /// Tiny steps from the best layout, without larger changes.
    fn compress(&mut self, best: &mut Found, share: f64) {
        let (_, smallest) = COMPRESS_STEPS;
        let mut step = self.compress_step;
        while !self.stopped(share) && step >= smallest && best.length > self.problem.shortest {
            let shorter = self.shorten((best.length * (1.0 - step)).max(self.problem.shortest));
            if shorter
                && self.separate(share, PATIENCE / 2, STRIKES)
                && let Some(found) = self.found()
                && found.length < best.length
            {
                *best = found;
                self.watch.report(best.length, &best.spots);
            } else {
                step *= 0.9;
                self.restore(best);
            }
        }
        self.compress_step = step;
    }

    /// Makes the strip shorter at a random place: everything behind it moves
    /// towards the start. Returns `false` if the pattern of the fabric keeps
    /// some piece from getting closer to the start.
    fn shorten(&mut self, length: f32) -> bool {
        // Counted, so that even steps without any move use up the budget.
        self.moves += 1;
        let place = self.rng.random_range(0.0..self.layout.length.max(1.0));
        let length = length.max(self.shortest_on_pattern());
        let cut = self.layout.length - length;
        if cut <= 0.0 {
            return false;
        }
        self.layout.length = length;
        for item in 0..self.problem.items.len() {
            if let Some(spot) = self.layout.spots[item]
                && !self.is_locked(item)
            {
                let room = self.layout.room(item, spot.direction);
                let x = if spot.x > place { spot.x - cut } else { spot.x };
                let x = x.clamp(room.x.0, room.x.1);
                let phase = self.problem.phase_at(item, spot);
                let next = self.problem.snap(item, Spot { x, ..spot }, phase, room);
                if let Some(next) = next.filter(|next| *next != spot) {
                    self.layout.place(item, next);
                }
            }
        }
        true
    }

    /// The shortest strip in which every matched item still has a position,
    /// with the directions and phases that they have now.
    fn shortest_on_pattern(&self) -> f32 {
        if self.problem.lattice.repeat.0.is_none() {
            return 0.0;
        }
        (0..self.problem.items.len())
            .filter_map(|item| {
                let spot = self.layout.spots[item]?;
                let phase = self.problem.phase_at(item, spot)?;
                let bounds = self.problem.oriented(item, spot.direction).shape.bbox();
                let room = Room {
                    x: (-bounds.x_min, f32::MAX),
                    y: (f32::MIN, f32::MAX),
                };
                let start = Spot {
                    x: -bounds.x_min,
                    ..spot
                };
                Some(self.problem.snap(item, start, phase.into(), room)?.x + bounds.x_max)
            })
            .fold(0.0, f32::max)
    }

    /// A larger change, for when small moves do not help any more.
    fn disturb(&mut self) {
        // Garments and groups with a locked piece cannot move as a whole.
        let problem = self.problem;
        let free = |items: &[usize]| items.iter().all(|i| problem.items[*i].locked.is_none());
        let turnable = |g: &&Garment| g.quarters.len() > 1 && free(&g.items);
        let garments = problem.garments.iter().filter(turnable).count();
        let movable: Vec<usize> = (0..self.problem.groups.len())
            .filter(|g| free(&problem.groups[*g].items))
            .collect();
        let groups = movable.len();
        let kinds = 1 + usize::from(garments > 0) + usize::from(groups > 0);
        let kind = if kinds > 1 {
            self.rng.random_range(0..kinds)
        } else {
            0
        };
        match kind {
            0 => self.swap_large_pieces(),
            1 if garments > 0 => {
                let chosen = self.rng.random_range(0..garments);
                let garment = problem.garments.iter().filter(turnable).nth(chosen);
                if let Some(garment) = garment {
                    self.turn_garment(garment);
                }
            }
            _ => {
                let group = movable[self.rng.random_range(0..groups)];
                self.shift_group(group, false);
            }
        }
    }

    /// Turns all items of a garment, each in its place.
    fn turn_garment(&mut self, garment: &Garment) {
        let problem = self.problem;
        let Some(now) = garment.items.first().and_then(|i| {
            let spot = self.layout.spots[*i]?;
            Some(problem.oriented(*i, spot.direction).quarter)
        }) else {
            return;
        };
        let others: Vec<usize> = garment
            .quarters
            .iter()
            .copied()
            .filter(|q| *q != now)
            .collect();
        let quarter = others[self.rng.random_range(0..others.len())];
        // Items that share a phase have to agree on a new one.
        let mut phases: Vec<(usize, Phase)> = Vec::new();
        let mut turned = Vec::with_capacity(garment.items.len());
        for &item in &garment.items {
            let Some(spot) = self.layout.spots[item] else {
                return;
            };
            let phase = match problem.items[item].matching {
                Some(Matching::Shared(group)) => match phases.iter().find(|(g, _)| *g == group) {
                    Some((_, phase)) => Some(*phase),
                    None => {
                        let across = &problem.groups[group].across[quarter];
                        let y = across[self.rng.random_range(0..across.len())];
                        let phase = problem.phase_at(item, spot).map(|mut phase| {
                            phase.y.base = y;
                            phase
                        });
                        phases.extend(phase.map(|phase| (group, phase)));
                        phase
                    }
                },
                _ => problem.phase_at(item, spot),
            };
            let allowed = problem.directions(item, quarter);
            let first = self.rng.random_range(0..allowed.len());
            let next = (0..allowed.len()).find_map(|i| {
                let direction = allowed[(first + i) % allowed.len()];
                self.near(item, Spot { direction, ..spot }, phase)
            });
            let Some(next) = next else {
                return;
            };
            turned.push((item, next));
        }
        for (item, spot) in turned {
            self.layout.place(item, spot);
        }
    }

    /// Moves all items of a group by the same amount, so that they still
    /// match. With `only_better`, the move is undone unless it helps.
    fn shift_group(&mut self, group: usize, only_better: bool) {
        let problem = self.problem;
        let items = &problem.groups[group].items;
        if items.iter().any(|item| self.is_locked(*item)) {
            return;
        }
        let (repeat, steps) = (problem.lattice.repeat, problem.lattice.steps());
        // Small and large shifts are equally likely.
        let scale = 0.5 * self.rng.random_range(-6.0f64..=0.0).exp2();
        let mut amount = |repeat: Option<f64>, step: Option<f64>| {
            let random = self.rng.random_range(-1.0..=1.0) * scale;
            match (repeat, step) {
                (Some(repeat), Some(step)) => {
                    let by = (random * repeat / step).round() * step;
                    if by == 0.0 { step.copysign(random) } else { by }
                }
                _ => 0.0,
            }
        };
        let (dx, dy) = (amount(repeat.0, steps.0), amount(repeat.1, steps.1));
        let mut old = Vec::with_capacity(items.len());
        let mut new = Vec::with_capacity(items.len());
        for &item in items {
            let Some(spot) = self.layout.spots[item] else {
                return;
            };
            let phase = problem.phase_at(item, spot).map(|p| p.shifted(dx, dy));
            let moved = Spot {
                x: spot.x + dx as f32,
                y: spot.y + dy as f32,
                ..spot
            };
            let Some(next) = self.near(item, moved, phase) else {
                return;
            };
            old.push((item, spot));
            new.push((item, next));
        }
        if !only_better {
            for (item, spot) in new {
                self.layout.place(item, spot);
            }
            return;
        }
        let before = self.weighted(items);
        self.put(&new);
        if self.weighted(items) >= before {
            self.put(&old);
        }
    }

    fn put(&mut self, spots: &[(usize, Spot)]) {
        for (item, spot) in spots {
            self.layout.place(*item, *spot);
        }
        for (item, _) in spots {
            self.measure(*item);
        }
    }

    /// The weighted overlap of some items.
    fn weighted(&self, items: &[usize]) -> f32 {
        items
            .iter()
            .map(|item| {
                let row = item * self.columns..(item + 1) * self.columns;
                self.overlaps[row.clone()]
                    .iter()
                    .zip(&self.weights[row])
                    .map(|(overlap, weight)| overlap * weight)
                    .sum::<f32>()
            })
            .sum()
    }

    /// The closest position inside the strip that meets the pattern.
    fn near(&self, item: usize, spot: Spot, phase: Option<Phase>) -> Option<Spot> {
        let room = self.layout.room(item, spot.direction);
        let inside = Spot {
            x: spot.x.clamp(room.x.0, room.x.1),
            y: spot.y.clamp(room.y.0, room.y.1),
            ..spot
        };
        self.problem.snap(item, inside, phase, room)
    }

    fn swap_large_pieces(&mut self) {
        let area = |i: usize| {
            let item = &self.problem.items[i];
            self.problem.shapes[item.shapes][0]
                .shape
                .surrogate()
                .convex_hull_area
        };
        let mut order: Vec<usize> = (0..self.problem.items.len())
            .filter(|item| !self.is_locked(*item))
            .collect();
        if order.is_empty() {
            return;
        }
        order.sort_by(|a, b| area(*b).total_cmp(&area(*a)));
        // The pieces that make up three quarters of the area.
        let total: f32 = order.iter().map(|i| area(*i)).sum();
        let mut sum = 0.0;
        let large = order
            .iter()
            .take_while(|i| {
                sum += area(**i);
                sum <= 0.75 * total
            })
            .count()
            .max(2)
            .min(order.len());
        let a = order[self.rng.random_range(0..large)];
        let others: Vec<usize> = order[..large]
            .iter()
            .copied()
            .filter(|b| self.problem.items[*b].shapes != self.problem.items[a].shapes)
            .collect();
        let (Some(sa), false) = (self.layout.spots[a], others.is_empty()) else {
            return;
        };
        let b = others[self.rng.random_range(0..others.len())];
        let Some(sb) = self.layout.spots[b] else {
            return;
        };
        for (item, from, to) in [(a, sa, sb), (b, sb, sa)] {
            let quarter = self.problem.oriented(item, from.direction).quarter;
            let allowed = self.problem.directions(item, quarter);
            let direction = allowed[self.rng.random_range(0..allowed.len())];
            let phase = self.problem.phase_at(item, from);
            if let Some(spot) = self.near(item, Spot { direction, ..to }, phase) {
                self.layout.place(item, spot);
            }
        }
    }

    // ------------------------------------------------------------------
    // Guided local search

    /// Moves overlapping pieces until nothing overlaps. Leaves the state with
    /// the least overlap if that fails.
    fn separate(&mut self, share: f64, patience: usize, strikes: usize) -> bool {
        self.weights.fill(1.0);
        self.measure_all();
        let mut least = (self.total_overlap(), self.spots());
        for _ in 0..strikes {
            let start = least.0;
            let mut without_progress = 0;
            while without_progress < patience {
                let mut order: Vec<usize> = (0..self.problem.items.len())
                    .filter(|i| self.overlap_of(*i) > 0.0)
                    .collect();
                if order.is_empty() {
                    return true;
                }
                order.shuffle(&mut self.rng);
                for item in order {
                    if self.stopped(share) {
                        self.set_spots(&least.1);
                        return false;
                    }
                    if self.overlap_of(item) > 0.0 {
                        self.relocate(item);
                    }
                }
                let total = self.total_overlap();
                if total == 0.0 {
                    return true;
                }
                if total < least.0 {
                    if total < 0.98 * least.0 {
                        without_progress = 0;
                    }
                    least = (total, self.spots());
                } else {
                    without_progress += 1;
                }
                self.update_weights();
            }
            self.set_spots(&least.1);
            self.measure_all();
            if least.0 > 0.98 * start {
                break;
            }
        }
        false
    }

    /// Moves one item to the best place that a few samples find.
    fn relocate(&mut self, item: usize) {
        self.moves += 1;
        if self.is_locked(item) {
            return;
        }
        let Some(current) = self.layout.spots[item] else {
            return;
        };
        if let Some(Matching::Shared(group)) = self.problem.items[item].matching
            && self.rng.random_bool(SHIFT_CHANCE)
        {
            self.shift_group(group, true);
            return;
        }
        let phase = self.problem.phase_at(item, current);
        let start = self.cost(item, current, f32::INFINITY);
        let mut best: Vec<(f32, Spot)> = vec![(start, current)];
        let quarter = self.problem.oriented(item, current.direction).quarter;
        let allowed = self.problem.directions(item, quarter);
        let reach = self
            .problem
            .oriented(item, current.direction)
            .shape
            .diameter()
            * 0.25;
        for i in 0..SAMPLES_ANYWHERE + SAMPLES_NEARBY + SAMPLES_ALIGNED {
            let direction = allowed[self.rng.random_range(0..allowed.len())];
            let mut room = self.layout.room(item, direction);
            let spot = if i < SAMPLES_ALIGNED {
                self.aligned_spot(item, direction, room)
            } else {
                if i >= SAMPLES_ALIGNED + SAMPLES_ANYWHERE {
                    room.x = narrowed(room.x, current.x, reach);
                    room.y = narrowed(room.y, current.y, reach);
                }
                random_spot(&mut self.rng, direction, room)
            };
            let Some(spot) = self.problem.snap(item, spot, phase, room) else {
                continue;
            };
            let limit = if best.len() < REFINED + 1 {
                f32::INFINITY
            } else {
                best[REFINED].0
            };
            let cost = self.cost(item, spot, limit);
            if cost < limit {
                let place = best.partition_point(|(c, _)| *c < cost);
                best.insert(place, (cost, spot));
                best.truncate(REFINED + 1);
            }
        }
        let side = self.problem.oriented(item, current.direction);
        let side = side.length().min(side.width());
        for candidate in &mut best {
            *candidate = self.descend(item, *candidate, phase, (side * 0.02, side * 0.002));
        }
        if let Some(candidate) = best.iter().copied().min_by(|a, b| a.0.total_cmp(&b.0)) {
            let (cost, spot) = self.descend(item, candidate, phase, (side * 0.002, side * 0.0001));
            if cost < start {
                self.layout.place(item, spot);
                self.measure(item);
            }
        }
    }

    /// A position where the box around the shape touches the sides of the strip
    /// or the boxes of other pieces. Straight sides then lie exactly together,
    /// which random positions practically never reach.
    fn aligned_spot(&mut self, item: usize, direction: usize, room: Room) -> Spot {
        let own = self.problem.oriented(item, direction).shape.bbox();
        let gap = 2.0 * self.problem.inset;
        let mut side = |axis: usize, range: (f32, f32)| {
            let low = self.rng.random_bool(0.5);
            let other = self.rng.random_range(0..self.problem.items.len());
            let to_edge = self.rng.random_bool(0.2);
            let position = match self.layout.spots[other] {
                Some(spot) if other != item && !to_edge => {
                    let shape = self.problem.oriented(other, spot.direction).shape.bbox();
                    let (center, other, own) = if axis == 0 {
                        (spot.x, (shape.x_min, shape.x_max), (own.x_min, own.x_max))
                    } else {
                        (spot.y, (shape.y_min, shape.y_max), (own.y_min, own.y_max))
                    };
                    if low {
                        center + other.1 + gap - own.0
                    } else {
                        center + other.0 - gap - own.1
                    }
                }
                _ if low => range.0,
                _ => range.1,
            };
            position.clamp(range.0, range.1)
        };
        Spot {
            direction,
            x: side(0, room.x),
            y: side(1, room.y),
        }
    }

    /// Follows the axes and diagonals downhill with adaptive steps.
    fn descend(
        &mut self,
        item: usize,
        from: (f32, Spot),
        phase: Option<Phase>,
        (step, limit): (f32, f32),
    ) -> (f32, Spot) {
        let room = self.layout.room(item, from.1.direction);
        let (mut cost, mut spot) = from;
        let axis_step = |axis: Option<f64>| axis.map_or(step, |repeat| step.max(repeat as f32));
        let mut steps = phase.map_or((step, step), |phase| {
            (axis_step(phase.x.step), axis_step(phase.y.step))
        });
        while cost > 0.0 && (steps.0 > limit || steps.1 > limit) {
            let axis = self.rng.random_range(0..4u8);
            let (dx, dy) = match axis {
                0 => (steps.0, 0.0),
                1 => (0.0, steps.1),
                2 => (steps.0, steps.1),
                _ => (steps.0, -steps.1),
            };
            let mut better = false;
            for sign in [1.0, -1.0] {
                let next = Spot {
                    x: (spot.x + sign * dx).clamp(room.x.0, room.x.1),
                    y: (spot.y + sign * dy).clamp(room.y.0, room.y.1),
                    ..spot
                };
                let Some(next) = self.problem.snap(item, next, phase, room) else {
                    continue;
                };
                if next == spot {
                    continue;
                }
                let next_cost = self.cost(item, next, cost);
                if next_cost < cost {
                    (cost, spot) = (next_cost, next);
                    better = true;
                    break;
                }
            }
            let factor = if better { 1.1 } else { 0.5 };
            if axis != 1 {
                steps.0 *= factor;
            }
            if axis != 0 {
                steps.1 *= factor;
            }
        }
        (cost, spot)
    }

    /// The weighted overlap at a position, or infinity once it reaches `limit`.
    fn cost(&mut self, item: usize, spot: Spot, limit: f32) -> f32 {
        let row = item * self.columns;
        let weights = &self.weights[row..row + self.columns];
        let items = self.problem.items.len();
        let mut sum = 0.0;
        let stopped = self
            .layout
            .overlaps(item, spot, &mut self.scratch, |entity, overlap| {
                sum += overlap * weights[column(entity, items)];
                sum >= limit
            });
        if stopped { f32::INFINITY } else { sum }
    }

    // ------------------------------------------------------------------
    // Overlap table

    /// Measures the overlaps of one item again, in both halves of the table.
    fn measure(&mut self, item: usize) {
        let items = self.problem.items.len();
        let row = item * self.columns;
        self.overlaps[row..row + self.columns].fill(0.0);
        for other in 0..items {
            self.overlaps[other * self.columns + item] = 0.0;
        }
        let Some(spot) = self.layout.spots[item] else {
            return;
        };
        let (table, columns) = (&mut self.overlaps, self.columns);
        self.layout
            .overlaps(item, spot, &mut self.scratch, |entity, overlap| {
                table[row + column(entity, items)] = overlap;
                if let Entity::Item(other) = entity {
                    table[other as usize * columns + item] = overlap;
                }
                false
            });
    }

    fn measure_all(&mut self) {
        for item in 0..self.problem.items.len() {
            self.measure(item);
        }
    }

    fn overlap_of(&self, item: usize) -> f32 {
        let row = item * self.columns;
        self.overlaps[row..row + self.columns].iter().sum()
    }

    fn total_overlap(&self) -> f32 {
        self.overlaps.iter().sum()
    }

    fn update_weights(&mut self) {
        let worst = self.overlaps.iter().copied().fold(0.0, f32::max);
        for (weight, overlap) in self.weights.iter_mut().zip(&self.overlaps) {
            let factor = if *overlap > 0.0 {
                WEIGHT_GROWTH.0 + (WEIGHT_GROWTH.1 - WEIGHT_GROWTH.0) * overlap / worst
            } else {
                WEIGHT_DECAY
            };
            *weight = (*weight * factor).max(1.0);
        }
    }

    // ------------------------------------------------------------------
    // States

    fn spots(&self) -> Vec<Spot> {
        self.layout.spots.iter().copied().flatten().collect()
    }

    fn set_spots(&mut self, spots: &[Spot]) {
        for (item, spot) in spots.iter().enumerate() {
            if self.layout.spots[item] != Some(*spot) {
                self.layout.place(item, *spot);
            }
        }
    }

    fn restore(&mut self, found: &Found) {
        self.layout.length = found.length;
        self.set_spots(&found.spots);
    }

    fn found(&self) -> Option<Found> {
        let spots = self.spots();
        (spots.len() == self.problem.items.len()).then(|| Found {
            length: self.layout.used_length(),
            spots,
        })
    }
}

fn column(entity: Entity, items: usize) -> usize {
    match entity {
        Entity::Item(i) => i as usize,
        Entity::Zone(i) => items + i as usize,
        // Never reported by the layout.
        Entity::Outside => 0,
    }
}

fn random_spot(rng: &mut ChaCha8Rng, direction: usize, room: Room) -> Spot {
    Spot {
        direction,
        x: rng.random_range(room.x.0..=room.x.1),
        y: rng.random_range(room.y.0..=room.y.1),
    }
}

fn narrowed(range: (f32, f32), center: f32, reach: f32) -> (f32, f32) {
    let low = (center - reach).clamp(range.0, range.1);
    (low, (center + reach).clamp(low, range.1))
}

/// The first step of a slide. On a pattern it has to reach the next repeat.
fn first_step(phase: Option<Phase>, step: f32) -> f32 {
    let repeats = phase.map(|phase| [phase.x.step, phase.y.step]);
    repeats
        .into_iter()
        .flatten()
        .flatten()
        .fold(step, |step, repeat| step.max(repeat as f32))
}
