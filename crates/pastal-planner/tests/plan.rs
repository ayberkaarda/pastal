//! The planner against brute force, and its limits.

use std::collections::{BTreeMap, HashMap};

use pastal_geom::Um;
use pastal_model::Spreading;
use pastal_planner::{Limits, Markers, OrderLine, PlanError, Planned, Ratio, plan};
use proptest::prelude::*;

/// Marker lengths by formula. Real markers are a little longer than guessed,
/// by an amount that depends on the ratio.
struct Formula {
    per_size: BTreeMap<String, i64>,
    error: i64,
    nested: Vec<Ratio>,
}

impl Formula {
    fn new(error: i64) -> Self {
        let sizes = [
            ("S", 610_000),
            ("M", 650_000),
            ("L", 700_000),
            ("XL", 760_000),
        ];
        Self {
            per_size: sizes.map(|(s, l)| (s.to_owned(), l)).into(),
            error,
            nested: Vec::new(),
        }
    }

    fn real(&self, ratio: &Ratio) -> Um {
        let mixed = ratio.iter().fold(7i64, |hash, (size, count)| {
            (hash * 31 + self.per_size[size] / 1_000 * i64::from(*count)) % 1_000
        });
        Um(self.estimate(ratio).0 + self.error * mixed / 1_000)
    }
}

impl Markers for Formula {
    type Error = ();

    fn estimate(&self, ratio: &Ratio) -> Um {
        let sum: i64 = ratio
            .iter()
            .map(|(s, n)| self.per_size[s] * i64::from(*n))
            .sum();
        // Larger markers waste less.
        Um(sum + 150_000)
    }

    fn nest(&mut self, ratio: &Ratio) -> Result<Um, ()> {
        assert!(!self.nested.contains(ratio), "{ratio:?} was nested twice");
        self.nested.push(ratio.clone());
        Ok(self.real(ratio))
    }
}

fn line(size: &str, colour: &str, quantity: u32) -> OrderLine {
    OrderLine {
        size: size.into(),
        colour: colour.into(),
        quantity,
    }
}

const LIMITS: Limits = Limits {
    max_plies: 40,
    max_length: Um::from_mm(6_000),
    max_garments: 6,
    under: 0,
    over: 300,
    end_loss: Um::from_mm(40),
    lay_cost: Um::from_mm(5_000),
    layers: Spreading::FaceUp,
    ratio_step: 1,
};

fn cost(plan: &pastal_planner::Plan, limits: &Limits) -> i64 {
    plan.fabric.0 + limits.lay_cost.0 * plan.lays.len() as i64
}

/// Checks everything that a plan promises, from the lays alone.
fn check(planned: &Planned, order: &[OrderLine], limits: &Limits, markers: &Formula) {
    assert!((1..=3).contains(&planned.plans.len()));
    for plan in &planned.plans {
        let mut garments: BTreeMap<(String, String), u32> = BTreeMap::new();
        let mut fabric = 0;
        for lay in &plan.lays {
            let plies: u32 = lay.plies.values().sum();
            assert!(plies > 0 && plies <= limits.max_plies);
            assert!(lay.marker_length <= limits.max_length);
            assert!(lay.ratio.values().sum::<u32>() <= limits.max_garments);
            assert_eq!(lay.marker_length, markers.real(&lay.ratio));
            fabric += i64::from(plies) * (lay.marker_length + limits.end_loss).0;
            for (colour, plies) in &lay.plies {
                let layers = if limits.layers == Spreading::FaceToFace {
                    2
                } else {
                    1
                };
                assert_eq!(plies % layers, 0);
                for (size, count) in &lay.ratio {
                    *garments.entry((size.clone(), colour.clone())).or_default() +=
                        count * plies / layers;
                }
            }
        }
        assert_eq!(fabric, plan.fabric.0);
        let listed: BTreeMap<_, _> = plan
            .garments
            .iter()
            .map(|l| ((l.size.clone(), l.colour.clone()), l.quantity))
            .collect();
        assert_eq!(garments, listed);
        for line in order.iter().filter(|l| l.quantity > 0) {
            let made = garments
                .remove(&(line.size.clone(), line.colour.clone()))
                .unwrap_or(0);
            let q = u64::from(line.quantity);
            let least = q - q * u64::from(limits.under) / 10_000;
            let most = q + q * u64::from(limits.over) / 10_000;
            assert!(
                (least..=most).contains(&u64::from(made)),
                "{line:?}: {made}"
            );
        }
        assert!(garments.is_empty(), "nobody ordered {garments:?}");
    }
    // No plan is worse than another one in both respects.
    for (i, a) in planned.plans.iter().enumerate() {
        for (j, b) in planned.plans.iter().enumerate() {
            assert!(i == j || a.fabric < b.fabric || a.lays.len() < b.lays.len());
        }
    }
    assert!(planned.plans.is_sorted_by_key(|p| cost(p, limits)));
}

/// The cheapest way to cut a tiny order, by trying every lay after every
/// other one.
fn brute_force(order: &[OrderLine], limits: &Limits, markers: &Formula) -> Option<i64> {
    let sizes: Vec<&str> = {
        let mut all: Vec<_> = order.iter().map(|l| l.size.as_str()).collect();
        all.dedup();
        all
    };
    let most: Vec<u32> = order
        .iter()
        .map(|l| l.quantity + l.quantity * u32::from(limits.over) / 10_000)
        .collect();
    let least: Vec<u32> = order
        .iter()
        .map(|l| l.quantity - l.quantity * u32::from(limits.under) / 10_000)
        .collect();
    let mut lays: Vec<(Vec<u32>, i64)> = Vec::new();
    let mut counts = vec![0u32; sizes.len()];
    // The next combination, like an odometer.
    while let Some(digit) = counts.iter().position(|c| *c < limits.max_garments) {
        counts[digit] += 1;
        counts[..digit].fill(0);
        let total: u32 = counts.iter().sum();
        let ratio: Ratio = sizes
            .iter()
            .zip(&counts)
            .filter(|(_, c)| **c > 0)
            .map(|(s, c)| ((*s).to_owned(), *c))
            .collect();
        if total > limits.max_garments || markers.real(&ratio) > limits.max_length {
            continue;
        }
        for plies in 1..=limits.max_plies {
            let made = counts.iter().map(|c| c * plies).collect();
            let fabric = i64::from(plies) * (markers.real(&ratio) + limits.end_loss).0;
            lays.push((made, fabric + limits.lay_cost.0));
        }
    }
    fn cheapest(
        made: &[u32],
        least: &[u32],
        most: &[u32],
        lays: &[(Vec<u32>, i64)],
        known: &mut HashMap<Vec<u32>, Option<i64>>,
    ) -> Option<i64> {
        if let Some(cost) = known.get(made) {
            return *cost;
        }
        let done = made.iter().zip(least).all(|(m, l)| m >= l);
        let mut best = done.then_some(0);
        for (lay, cost) in lays {
            let next: Vec<u32> = made.iter().zip(lay).map(|(a, b)| a + b).collect();
            if next.iter().zip(most).all(|(n, m)| n <= m)
                && let Some(rest) = cheapest(&next, least, most, lays, known)
            {
                best = Some(best.map_or(cost + rest, |b: i64| b.min(cost + rest)));
            }
        }
        known.insert(made.to_vec(), best);
        best
    }
    cheapest(
        &vec![0; sizes.len()],
        &least,
        &most,
        &lays,
        &mut HashMap::new(),
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(150))]

    /// On tiny orders nothing better exists.
    #[test]
    fn a_tiny_order_costs_as_little_as_brute_force_finds(
        quantities in prop::collection::vec(1u32..10, 1..4),
        max_plies in 1u32..5,
        max_garments in 1u32..4,
        over in prop_oneof![Just(0u16), Just(2_000)],
        under in prop_oneof![Just(0u16), Just(2_000)],
        lay_cost in 0i32..4_000,
    ) {
        let order: Vec<_> = ["S", "M", "L"]
            .iter()
            .zip(quantities)
            .map(|(size, quantity)| line(size, "BEYAZ", quantity))
            .collect();
        let limits = Limits {
            max_plies,
            max_garments,
            over,
            under,
            lay_cost: Um::from_mm(lay_cost),
            max_length: Um::from_mm(1_900),
            ..LIMITS
        };
        let mut markers = Formula::new(0);
        let expected = brute_force(&order, &limits, &markers);
        let planned = plan(&order, &limits, &mut markers, 1_000).expect("single sizes always work");
        prop_assert!(planned.all_ratios && planned.proven && planned.stable);
        check(&planned, &order, &limits, &markers);
        prop_assert_eq!(Some(cost(&planned.plans[0], &limits)), expected);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    /// Whatever the order, no limit is broken.
    #[test]
    fn every_plan_respects_the_limits(
        quantities in prop::collection::vec(0u32..300, 8),
        max_plies in 10u32..80,
        max_garments in 2u32..6,
        over in 0u16..500,
        under in 0u16..300,
        layers in prop_oneof![Just(Spreading::FaceUp), Just(Spreading::FaceToFace)],
        budget in 0usize..12,
        error in 0i64..200_000,
    ) {
        let names = ["S", "M", "L", "XL"];
        let order: Vec<_> = quantities
            .iter()
            .enumerate()
            .map(|(i, q)| line(names[i % 4], ["LACI", "EKRU"][i / 4], *q))
            .collect();
        prop_assume!(quantities.iter().any(|q| *q > 0));
        let limits = Limits { max_plies, max_garments, over, under, layers, ..LIMITS };
        let mut markers = Formula::new(error);
        let planned = plan(&order, &limits, &mut markers, budget);
        let Ok(planned) = planned else {
            return Err(TestCaseError::fail(format!("{:?}", planned.err())));
        };
        prop_assert_eq!(planned.nested, markers.nested.len());
        check(&planned, &order, &limits, &markers);
    }
}

#[test]
fn the_best_plan_comes_with_two_other_trade_offs() {
    let order = [
        line("S", "LACI", 37),
        line("M", "LACI", 214),
        line("L", "LACI", 163),
        line("XL", "LACI", 58),
        line("S", "EKRU", 81),
        line("M", "EKRU", 46),
        line("L", "EKRU", 120),
        line("XL", "EKRU", 19),
    ];
    let mut markers = Formula::new(60_000);
    let planned = plan(&order, &LIMITS, &mut markers, 60).expect("the order can be cut");
    check(&planned, &order, &LIMITS, &markers);
    assert_eq!(planned.plans.len(), 3);
    assert!(planned.stable);
    // 738 garments need at least four lays of 40 plies with 6 garments.
    assert!(planned.plans[0].lays.len() <= 7, "{:#?}", planned.plans);
    // The same order gives the same plans.
    let again = plan(&order, &LIMITS, &mut Formula::new(60_000), 60);
    assert_eq!(again, Ok(planned));
}

#[test]
fn impossible_orders_are_named() {
    let markers = &mut Formula::new(0);
    assert_eq!(plan(&[], &LIMITS, markers, 5), Err(PlanError::Empty));
    let order = [line("S", "LACI", 7)];
    let short = Limits {
        max_length: Um::from_mm(500),
        ..LIMITS
    };
    let expected = Err(PlanError::TableTooShort("S".into()));
    assert_eq!(plan(&order, &short, markers, 5), expected);
    // Seven garments, but every ratio has an even number.
    let even = Limits {
        ratio_step: 2,
        over: 0,
        ..LIMITS
    };
    assert_eq!(plan(&order, &even, markers, 5), Err(PlanError::Impossible));
    let none = Limits {
        max_plies: 0,
        ..LIMITS
    };
    assert_eq!(plan(&order, &none, markers, 5), Err(PlanError::Limits));
}
