//! The solver from the outside. `solve` returns only what the validator has
//! accepted, so "it returned `Ok`" already means "the marker is valid".
#![allow(clippy::expect_used)]

use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use pastal_geom::{
    Outline, Point, Um,
    validator::{
        Fabric, Flaw, MarkerSpec, OrientationRule, Piece, PieceId, RequiredCopy, Rules, ValidMarker,
    },
};
use pastal_solver::{Budget, Options, SolveError, solve};
use proptest::prelude::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn piece(outline: Outline, copies: u32, mirrored: impl Fn(u32) -> Option<bool>) -> Piece {
    Piece {
        outline,
        copies: (0..copies)
            .map(|copy| RequiredCopy {
                copy,
                garment: copy,
                mirrored: mirrored(copy),
            })
            .collect(),
        orientation: OrientationRule::TWO_WAY,
        stripe: None,
        min_quality: 5,
    }
}

fn spec(width: i32, rules: Rules, flaws: Vec<Flaw>, pieces: Vec<Piece>) -> MarkerSpec {
    let fabric = Fabric {
        usable_width: Um::from_mm(width),
        repeat_x: None,
        repeat_y: None,
        flaws,
    };
    let pieces: BTreeMap<_, _> = (0..).map(PieceId).zip(pieces).collect();
    MarkerSpec::new(pieces, fabric, rules).expect("the specification is consistent")
}

fn run(spec: &MarkerSpec, moves: u64, restarts: u32) -> Result<ValidMarker, SolveError> {
    let options = Options {
        seed: 7,
        restarts,
        budget: Budget::Moves(moves),
    };
    solve(spec, options, &AtomicBool::new(false), &|_| {})
}

fn polygon(points: &[(i32, i32)]) -> Outline {
    let points = points.iter().map(|&(x, y)| Point::from_mm(x, y)).collect();
    Outline::new(points).expect("the outline is simple")
}

/// Four kinds of pieces, among them an L and a wedge.
fn garment(copies: u32) -> Vec<Piece> {
    vec![
        piece(
            polygon(&[
                (0, 0),
                (600, 0),
                (600, 250),
                (350, 250),
                (350, 500),
                (0, 500),
            ]),
            copies,
            |_| Some(false),
        ),
        piece(
            polygon(&[(0, 0), (500, 60), (500, 200), (0, 330)]),
            copies * 2,
            |copy| Some(copy % 2 == 1),
        ),
        piece(
            polygon(&[(0, 0), (400, 0), (400, 70), (0, 70)]),
            copies,
            |_| None,
        ),
        piece(
            polygon(&[(0, 0), (120, 0), (140, 70), (60, 140), (0, 100)]),
            copies,
            |_| None,
        ),
    ]
}

#[test]
fn rectangles_that_fit_exactly_are_packed_without_waste() -> TestResult {
    // Eight pieces of 500 x 250 on 1,000 mm: two metres of pieces in one metre.
    let rectangle = polygon(&[(0, 0), (500, 0), (500, 250), (0, 250)]);
    let spec = spec(
        1_000,
        Rules::default(),
        vec![],
        vec![piece(rectangle, 8, |_| None)],
    );
    let marker = run(&spec, 3_000, 2)?;
    assert!(marker.efficiency() > 0.99, "{}", marker.efficiency());
    Ok(())
}

#[test]
fn the_result_depends_only_on_the_input() -> TestResult {
    let spec = spec(1_400, Rules::default(), vec![], garment(3));
    let threads = |n| rayon::ThreadPoolBuilder::new().num_threads(n).build();
    let one = threads(1)?.install(|| run(&spec, 400, 4))?;
    let many = threads(4)?.install(|| run(&spec, 400, 4))?;
    assert_eq!(one, many);
    Ok(())
}

#[test]
fn every_reported_marker_is_shorter_than_the_last() -> TestResult {
    let spec = spec(1_400, Rules::default(), vec![], garment(2));
    let lengths = std::sync::Mutex::new(Vec::new());
    let options = Options {
        seed: 3,
        restarts: 3,
        budget: Budget::Moves(500),
    };
    let marker = solve(&spec, options, &AtomicBool::new(false), &|m| {
        if let Ok(mut lengths) = lengths.lock() {
            lengths.push(m.length);
        }
    })?;
    let lengths = lengths.into_inner()?;
    assert!(lengths.len() > 1);
    // Lengths are compared before rounding to micrometres.
    assert!(lengths.is_sorted_by(|a, b| *a + Um(2) >= *b));
    assert!(
        lengths
            .last()
            .is_some_and(|l| (*l - marker.marker().length).abs() <= Um(2))
    );
    Ok(())
}

#[test]
fn a_running_search_stops_within_200_milliseconds() -> TestResult {
    let spec = spec(1_500, Rules::default(), vec![], garment(20));
    let cancel = AtomicBool::new(false);
    let options = Options {
        seed: 1,
        restarts: 2,
        budget: Budget::Time(Duration::from_secs(60)),
    };
    let (waited, result) = thread::scope(|scope| {
        let search = scope.spawn(|| solve(&spec, options, &cancel, &|_| {}));
        thread::sleep(Duration::from_millis(2_500));
        assert!(!search.is_finished());
        let start = Instant::now();
        cancel.store(true, Ordering::Relaxed);
        let result = search.join();
        (start.elapsed(), result)
    });
    result.map_err(|_| "the search panicked")??;
    assert!(waited < Duration::from_millis(200), "{waited:?}");
    Ok(())
}

#[test]
fn impossible_orders_are_named() {
    let rules = Rules::default();
    assert_eq!(
        run(&spec(1_000, rules, vec![], vec![]), 10, 1),
        Err(SolveError::Empty)
    );
    let long = polygon(&[(0, 0), (100, 0), (100, 1_001), (0, 1_001)]);
    let spec = spec(1_000, rules, vec![], vec![piece(long, 1, |_| None)]);
    assert_eq!(
        run(&spec, 10, 1),
        Err(SolveError::DoesNotFit { piece: PieceId(0) })
    );
}

/// Corners around a centre at random distances.
fn star() -> impl Strategy<Value = Outline> {
    prop::collection::vec((0.2f64..1.0, 30_000f64..250_000.0), 3..14).prop_filter_map(
        "touches itself after rounding",
        |corners| {
            let total: f64 = corners.iter().map(|c| c.0).sum();
            let mut angle = 0.0f64;
            let points = corners
                .iter()
                .map(|(step, radius)| {
                    angle += step / total * std::f64::consts::TAU;
                    Point::new(
                        (radius * angle.cos()).round() as i64,
                        (radius * angle.sin()).round() as i64,
                    )
                })
                .collect();
            Outline::new(points).ok()
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]

    #[test]
    fn every_result_passes_the_validator(
        outlines in prop::collection::vec((star(), 1u32..4, prop::option::of(any::<bool>())), 1..6),
        gap in prop_oneof![Just(0i64), 1i64..12_000],
        turns in any::<[bool; 4]>(),
        tilt in prop_oneof![Just(0i32), 1i32..5_000],
        flaw in prop::option::of((0i32..900, 0i32..600, 10i32..80)),
        seed in any::<u64>(),
    ) {
        let mut turns = turns;
        turns[0] = true;
        let pieces = outlines
            .into_iter()
            .map(|(outline, copies, mirrored)| {
                let mut piece = piece(outline, copies, |_| mirrored);
                piece.orientation = OrientationRule { quarter_turns: turns, max_tilt: tilt };
                piece
            })
            .collect();
        let flaws = flaw
            .map(|(x, y, side)| Flaw {
                outline: polygon(&[(x, y), (x + side, y), (x + side, y + side), (x, y + side)]),
                quality: 2,
            })
            .into_iter()
            .collect();
        let rules = Rules { min_gap: Um(gap), ..Rules::default() };
        let spec = spec(700, rules, flaws, pieces);
        let options = Options { seed, restarts: 2, budget: Budget::Moves(150) };
        let result = solve(&spec, options, &AtomicBool::new(false), &|_| {});
        prop_assert!(result.is_ok(), "{result:?}");
    }
}
