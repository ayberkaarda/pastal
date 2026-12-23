//! Continuing from a marker, with pieces that have to stay in place.
#![allow(clippy::expect_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::AtomicBool,
};

use pastal_geom::{
    Outline, Point, Rotation, Um,
    validator::{
        Fabric, Marker, MarkerSpec, OrientationRule, Piece, PieceId, RequiredCopy, Rules,
        StripeRule, StripeTarget, ValidMarker,
    },
};
use pastal_solver::{Budget, Options, SolveError, Start, solve, solve_from};
use proptest::prelude::*;

fn polygon(points: &[(i32, i32)]) -> Outline {
    let points = points.iter().map(|&(x, y)| Point::from_mm(x, y)).collect();
    Outline::new(points).expect("the outline is simple")
}

fn spec(striped: bool, per_garment: bool) -> MarkerSpec {
    let shapes = [
        polygon(&[(0, 0), (520, 0), (500, 180), (420, 260), (0, 280)]),
        polygon(&[(0, 0), (400, 0), (400, 90), (0, 240)]),
        polygon(&[(0, 0), (300, 20), (300, 80), (0, 100)]),
    ];
    let pieces: BTreeMap<_, _> = (0..)
        .map(PieceId)
        .zip(shapes.map(|outline| {
            Piece {
                outline,
                copies: (0..6)
                    .map(|copy| RequiredCopy {
                        copy,
                        garment: copy / 2,
                        mirrored: Some(copy % 2 == 1),
                    })
                    .collect(),
                orientation: OrientationRule {
                    quarter_turns: [true, false, true, false],
                    max_tilt: 1_000,
                },
                stripe: striped.then_some(StripeRule {
                    reference: Point::from_mm(100, 50),
                    target: StripeTarget::Shared(0),
                }),
                min_quality: 1,
            }
        }))
        .collect();
    let fabric = Fabric {
        usable_width: Um::from_mm(900),
        repeat_x: striped.then_some(Um::from_mm(70)),
        repeat_y: striped.then_some(Um(63_300)),
        flaws: vec![],
    };
    let rules = Rules {
        min_gap: Um::from_mm(2),
        one_direction_per_garment: per_garment,
        ..Rules::default()
    };
    MarkerSpec::new(pieces, fabric, rules).expect("the specification is consistent")
}

fn options(moves: u64, seed: u64) -> Options {
    Options {
        seed,
        restarts: 2,
        budget: Budget::Moves(moves),
    }
}

fn first(spec: &MarkerSpec, seed: u64) -> ValidMarker {
    solve(spec, options(100, seed), &AtomicBool::new(false), &|_| {}).expect("it can be solved")
}

fn go_on(spec: &MarkerSpec, start: &Start, moves: u64) -> Result<ValidMarker, SolveError> {
    solve_from(
        spec,
        start,
        options(moves, 5),
        &AtomicBool::new(false),
        &|_| {},
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn locked_pieces_stay_and_the_marker_gets_no_longer(
        striped in any::<bool>(),
        per_garment in any::<bool>(),
        locked in prop::collection::vec((0u32..3, 0u32..6), 0..6),
        seed in any::<u64>(),
    ) {
        let spec = spec(striped, per_garment);
        let before = first(&spec, seed);
        let start = Start {
            marker: Some(before.marker().clone()),
            locked: locked.into_iter().map(|(piece, copy)| (PieceId(piece), copy)).collect(),
        };
        let after = match go_on(&spec, &start, 200) {
            Ok(after) => after,
            Err(error) => return Err(TestCaseError::fail(format!("{error:?}"))),
        };
        prop_assert!(after.marker().length <= before.marker().length + Um(100));
        for p in &before.marker().placements {
            if start.locked.contains(&(p.piece, p.copy)) {
                prop_assert!(after.marker().placements.contains(p), "{p:?} was moved");
            }
        }
    }
}

#[test]
fn a_locked_piece_keeps_its_own_tilt() {
    let spec = spec(false, false);
    let mut marker = first(&spec, 1).marker().clone();
    // Far behind the others, where it is free to be tilted.
    marker.placements[0].pose.position.x = marker.length + Um::from_mm(700);
    marker.placements[0].pose.rotation = Rotation::from_millidegrees(370);
    let locked = marker.placements[0];
    let start = Start {
        marker: Some(marker),
        locked: BTreeSet::from([(locked.piece, locked.copy)]),
    };
    let after = go_on(&spec, &start, 200).expect("it can be solved");
    assert!(after.marker().placements.contains(&locked));
}

#[test]
fn a_broken_marker_is_repaired() {
    let spec = spec(false, false);
    let mut marker = first(&spec, 1).marker().clone();
    // One piece on top of another one, and one piece missing.
    marker.placements[1].pose = marker.placements[0].pose;
    let start = Start {
        marker: Some(marker.clone()),
        locked: BTreeSet::new(),
    };
    go_on(&spec, &start, 200).expect("it can be solved");
    marker.placements.pop();
    let start = Start {
        marker: Some(marker),
        ..start
    };
    go_on(&spec, &start, 200).expect("it can be solved");
}

#[test]
fn locked_pieces_that_break_a_rule_are_refused() {
    let spec = spec(false, false);
    let marker: Marker = first(&spec, 1).marker().clone();
    let (a, b) = (marker.placements[0], marker.placements[1]);
    let locked = BTreeSet::from([(a.piece, a.copy), (b.piece, b.copy)]);
    let mut overlapping = marker.clone();
    overlapping.placements[1].pose = a.pose;
    let mut tilted = marker;
    tilted.placements[0].pose.rotation = Rotation::from_millidegrees(5_000);
    for marker in [overlapping, tilted] {
        let start = Start {
            marker: Some(marker),
            locked: locked.clone(),
        };
        assert_eq!(go_on(&spec, &start, 50), Err(SolveError::Locked));
    }
}
