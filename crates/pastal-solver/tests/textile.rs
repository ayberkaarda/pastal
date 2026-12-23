//! One scenario and one property for every rule of the cloth. The validator
//! judges each result; the tests add what it cannot know: how many pieces come
//! out of the lay, and that a rule really changes the marker.
#![allow(clippy::expect_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::AtomicBool,
};

use pastal_geom::{
    Outline, Point, Um,
    validator::{Flaw, MarkerSpec, PieceId, Placement, StripeRule, StripeTarget, ValidMarker},
};
use pastal_model::{
    Fabric, FabricForm, Grain, MarkerOrder, Nap, OrderError, PatternPiece, PieceRules, Quantity,
    Shrinkage, Spreading, StylePiece,
};
use pastal_solver::{Budget, Options, SolveError, solve};
use proptest::prelude::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn fabric(width: i32) -> Fabric {
    Fabric {
        form: FabricForm::OpenWidth,
        width: Um::from_mm(width),
        selvedge: Um::ZERO,
        nap: Nap::None,
        shrinkage: Shrinkage::default(),
        repeat_x: None,
        repeat_y: None,
        flaws: vec![],
    }
}

fn polygon(points: &[(i32, i32)]) -> Outline {
    let points = points.iter().map(|&(x, y)| Point::from_mm(x, y)).collect();
    Outline::new(points).expect("the outline is simple")
}

fn piece(outline: Outline, as_drawn: u32, mirrored: u32) -> StylePiece {
    StylePiece {
        pattern: PatternPiece {
            name: "piece".into(),
            size: None,
            material: None,
            quantity: Quantity { as_drawn, mirrored },
            outline,
            grain: Grain::Drawn,
            notches: vec![],
            drill_holes: vec![],
            lines: vec![],
            stripe_points: vec![],
            plaid_points: vec![],
            notes: vec![],
        },
        rules: PieceRules::default(),
    }
}

/// Not the same as its mirror image, and not the same after a half turn.
fn wedge(length: i32) -> Outline {
    polygon(&[(0, 0), (length, 0), (length, 90), (0, 240)])
}

fn front() -> Outline {
    polygon(&[(0, 0), (520, 0), (500, 180), (420, 260), (0, 280)])
}

/// The same as its mirror image.
fn collar() -> Outline {
    polygon(&[(0, 0), (300, 20), (300, 80), (0, 100)])
}

fn spec(
    pieces: &[StylePiece],
    garments: u32,
    fabric: &Fabric,
    spreading: Spreading,
) -> Result<MarkerSpec, OrderError> {
    MarkerOrder {
        pieces,
        ratio: &BTreeMap::from([("M".to_owned(), garments)]),
        fabric,
        spreading,
        min_gap: Um::ZERO,
    }
    .spec()
}

fn run(spec: &MarkerSpec, moves: u64, seed: u64) -> Result<ValidMarker, SolveError> {
    let options = Options {
        seed,
        restarts: 2,
        budget: Budget::Moves(moves),
    };
    solve(spec, options, &AtomicBool::new(false), &|_| {})
}

fn quarter(p: &Placement) -> i32 {
    p.pose.rotation.nearest_quarter().millidegrees()
}

/// The directions of all pieces, by garment.
fn directions(spec: &MarkerSpec, marker: &ValidMarker) -> BTreeMap<u32, BTreeSet<i32>> {
    let mut found: BTreeMap<u32, BTreeSet<i32>> = BTreeMap::new();
    for p in &marker.marker().placements {
        let copies = &spec.pieces()[&p.piece].copies;
        let copy = copies
            .iter()
            .find(|c| c.copy == p.copy)
            .expect("known copy");
        found.entry(copy.garment).or_default().insert(quarter(p));
    }
    found
}

// ----------------------------------------------------------------------
// Nap

#[test]
fn nap_costs_fabric_and_one_direction_per_garment_costs_less() -> TestResult {
    // Two wedges fill a rectangle only if one of them is turned.
    let pieces = [piece(wedge(600), 1, 0)];
    let mut cloth = fabric(330);
    let free = run(&spec(&pieces, 4, &cloth, Spreading::FaceUp)?, 1_500, 1)?;
    cloth.nap = Nap::PerGarment;
    let garment = run(&spec(&pieces, 4, &cloth, Spreading::FaceUp)?, 1_500, 1)?;
    cloth.nap = Nap::OneWay;
    let one_way = run(&spec(&pieces, 4, &cloth, Spreading::FaceUp)?, 1_500, 1)?;

    assert!(free.efficiency() > 0.99, "{}", free.efficiency());
    // Every garment is a single piece here, so nothing is lost.
    assert!(garment.efficiency() > 0.99, "{}", garment.efficiency());
    assert!(one_way.efficiency() < 0.9, "{}", one_way.efficiency());
    assert!(one_way.marker().placements.iter().all(|p| quarter(p) == 0));
    Ok(())
}

#[test]
fn garments_differ_in_direction_but_their_pieces_do_not() -> TestResult {
    let pieces = [
        piece(front(), 1, 1),
        piece(wedge(400), 1, 1),
        piece(collar(), 2, 0),
    ];
    let mut cloth = fabric(900);
    cloth.nap = Nap::PerGarment;
    let spec = spec(&pieces, 4, &cloth, Spreading::FaceUp)?;
    let mut both = false;
    for seed in 0..4 {
        let directions = directions(&spec, &run(&spec, 600, seed)?);
        assert_eq!(directions.len(), 4);
        assert!(directions.values().all(|d| d.len() == 1), "{directions:?}");
        both |= directions.values().flatten().collect::<BTreeSet<_>>().len() == 2;
    }
    assert!(both, "no search used both directions");
    Ok(())
}

// ----------------------------------------------------------------------
// Left and right pieces, and spreading

#[test]
fn face_to_face_needs_half_as_many_placed_pieces_for_two_plies() -> TestResult {
    let pieces = [piece(front(), 1, 1), piece(collar(), 1, 0)];
    let up = spec(&pieces, 2, &fabric(900), Spreading::FaceUp)?;
    let face = spec(&pieces, 2, &fabric(900), Spreading::FaceToFace)?;
    let count = |s: &MarkerSpec, id| s.pieces()[&PieceId(id)].copies.len();
    // Two garments in every ply: two pairs of fronts and two collars.
    assert_eq!((count(&up, 0), count(&up, 1)), (4, 2));
    // Two garments in every two plies.
    assert_eq!((count(&face, 0), count(&face, 1)), (2, 1));

    let marker = run(&up, 300, 1)?;
    let mirrored = marker.marker().placements.iter();
    let mirrored = mirrored.filter(|p| p.piece == PieceId(0) && p.pose.mirrored);
    assert_eq!(mirrored.count(), 2);
    run(&face, 300, 1)?;

    // A tube always lies face to face.
    let mut tube = fabric(900);
    tube.form = FabricForm::Tubular;
    assert_eq!(
        spec(&pieces, 2, &tube, Spreading::FaceUp)?.pieces(),
        face.pieces()
    );
    Ok(())
}

#[test]
fn face_to_face_refuses_pieces_that_do_not_come_in_pairs() {
    let single = [piece(wedge(400), 1, 0)];
    let result = spec(&single, 2, &fabric(900), Spreading::FaceToFace);
    assert_eq!(result, Err(OrderError::Unpaired { piece: 0 }));
    let odd = spec(
        &[piece(collar(), 1, 0)],
        3,
        &fabric(900),
        Spreading::FaceToFace,
    );
    let expected = OrderError::OddCount {
        piece: 0,
        size: "M".into(),
    };
    assert_eq!(odd, Err(expected));
}

// ----------------------------------------------------------------------
// Stripes and checks

fn matched(outline: Outline, reference: (i32, i32), target: StripeTarget) -> StylePiece {
    let mut piece = piece(outline, 1, 1);
    piece.rules.stripe = Some(StripeRule {
        reference: Point::from_mm(reference.0, reference.1),
        target,
    });
    piece
}

#[test]
fn checks_meet_at_the_matching_points() -> TestResult {
    let mut cloth = fabric(1_400);
    cloth.repeat_x = Some(Um::from_mm(80));
    cloth.repeat_y = Some(Um::from_mm(60));
    let centre = StripeTarget::Fixed(Point::from_mm(0, 30));
    let pieces = [
        matched(front(), (100, 20), StripeTarget::Shared(0)),
        matched(wedge(400), (40, 60), StripeTarget::Shared(0)),
        matched(collar(), (150, 50), centre),
    ];
    let spec = spec(&pieces, 3, &cloth, Spreading::FaceUp)?;
    let marker = run(&spec, 1_500, 1)?;
    assert!(marker.efficiency() > 0.5, "{}", marker.efficiency());
    for p in &marker.marker().placements {
        if p.piece == PieceId(2) {
            let at = p.pose.apply(Point::from_mm(150, 50));
            let off = |value: Um, repeat: i64| {
                let rest = value.0.rem_euclid(repeat);
                rest.min(repeat - rest)
            };
            assert!(off(at.x, 80_000) <= 100, "{at:?}");
            assert!(off(at.y - Um::from_mm(30), 60_000) <= 100, "{at:?}");
        }
    }
    Ok(())
}

#[test]
fn a_piece_that_cannot_reach_its_stripe_is_named() -> TestResult {
    // The piece fills the width, so its reference can only be at 100 mm.
    let outline = polygon(&[(0, 0), (300, 0), (300, 500), (0, 500)]);
    let at = |y| {
        let mut cloth = fabric(500);
        cloth.repeat_y = Some(Um::from_mm(250));
        let target = StripeTarget::Fixed(Point::from_mm(0, y));
        let mut piece = matched(outline.clone(), (0, 100), target);
        piece.pattern.quantity.mirrored = 0;
        spec(&[piece], 1, &cloth, Spreading::FaceUp)
    };
    run(&at(100)?, 50, 1)?;
    assert_eq!(
        run(&at(160)?, 50, 1),
        Err(SolveError::NoMatch { piece: PieceId(0) })
    );
    Ok(())
}

// ----------------------------------------------------------------------
// Shrinkage

#[test]
fn shrinkage_follows_the_grain_of_the_piece() -> TestResult {
    let mut cloth = fabric(1_000);
    cloth.shrinkage = Shrinkage {
        length: 500,
        width: 200,
    };
    let mut across = piece(polygon(&[(0, 0), (950, 0), (950, 98), (0, 98)]), 1, 0);
    across.rules.any_quarter_turn = true;
    let spec = spec(&[across], 1, &cloth, Spreading::FaceUp)?;
    // 950 / 0.95 = 1,000 along the grain and 98 / 0.98 = 100 across it.
    let bounds = spec.pieces()[&PieceId(0)].outline.bounds();
    assert_eq!(
        (bounds.length(), bounds.width()),
        (Um::from_mm(1_000), Um::from_mm(100))
    );
    // The turned piece still has these measures, so it exactly fills the width.
    let marker = run(&spec, 300, 1)?;
    assert!((marker.marker().length - Um::from_mm(100)).abs() <= Um(100));
    Ok(())
}

// ----------------------------------------------------------------------
// Flaws

#[test]
fn only_pieces_that_accept_the_quality_lie_on_a_flaw() -> TestResult {
    let mut cloth = fabric(500);
    // A band across the whole width.
    cloth.flaws = vec![Flaw {
        outline: polygon(&[(200, 0), (260, 0), (260, 500), (200, 500)]),
        quality: 3,
    }];
    let square = polygon(&[(0, 0), (500, 0), (500, 500), (0, 500)]);
    let mut hidden = piece(square, 1, 0);
    hidden.rules.min_quality = 3;
    let through = run(
        &spec(&[hidden.clone()], 1, &cloth, Spreading::FaceUp)?,
        100,
        1,
    )?;
    assert!(through.marker().length <= Um::from_mm(501));
    hidden.rules.min_quality = 4;
    let behind = run(&spec(&[hidden], 1, &cloth, Spreading::FaceUp)?, 100, 1)?;
    assert!(
        behind.marker().length >= Um::from_mm(759),
        "{}",
        behind.marker().length
    );
    Ok(())
}

// ----------------------------------------------------------------------
// Properties

fn any_piece() -> impl Strategy<Value = StylePiece> {
    (
        prop_oneof![(200i32..600).prop_map(wedge), Just(front()), Just(collar()),],
        0u32..3,
        0u32..3,
        0u8..5,
    )
        .prop_filter("not needed at all", |(_, a, b, _)| a + b > 0)
        .prop_map(|(outline, drawn, mirrored, quality)| {
            let mut piece = piece(outline, drawn, mirrored);
            piece.rules.min_quality = quality;
            piece
        })
}

fn any_nap() -> impl Strategy<Value = Nap> {
    prop_oneof![Just(Nap::None), Just(Nap::OneWay), Just(Nap::PerGarment)]
}

fn any_spreading() -> impl Strategy<Value = Spreading> {
    prop_oneof![Just(Spreading::FaceUp), Just(Spreading::FaceToFace)]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Nap: whatever the order, no garment mixes directions unless it may.
    #[test]
    fn directions_follow_the_nap(
        pieces in prop::collection::vec(any_piece(), 1..4),
        garments in 1u32..4,
        nap in any_nap(),
        seed in any::<u64>(),
    ) {
        let mut cloth = fabric(800);
        cloth.nap = nap;
        let spec = spec(&pieces, garments, &cloth, Spreading::FaceUp)?;
        let directions = directions(&spec, &run(&spec, 120, seed)?);
        match nap {
            Nap::None => {}
            Nap::PerGarment => prop_assert!(directions.values().all(|d| d.len() == 1)),
            Nap::OneWay => prop_assert!(directions.values().flatten().all(|d| *d == 0)),
        }
    }

    /// Stripes: every matched marker is valid, and the phases are shared.
    #[test]
    fn matched_pieces_stay_on_the_lattice(
        repeat_x in prop::option::of(5_000i64..150_000),
        repeat_y in prop::option::of(5_000i64..150_000),
        references in prop::collection::vec((0i32..200, 0i32..100, any::<bool>()), 1..4),
        garments in 1u32..4,
        nap in any_nap(),
        gap in prop_oneof![Just(0i64), Just(4_000)],
        seed in any::<u64>(),
    ) {
        let mut cloth = fabric(1_100);
        (cloth.repeat_x, cloth.repeat_y) = (repeat_x.map(Um), repeat_y.map(Um));
        cloth.nap = nap;
        let outlines = [front(), wedge(400), collar()];
        let pieces: Vec<_> = outlines
            .into_iter()
            .zip(references)
            .map(|(outline, (x, y, shared))| {
                let target = if shared {
                    StripeTarget::Shared(1)
                } else {
                    StripeTarget::Fixed(Point::from_mm(y, x))
                };
                matched(outline, (x, y), target)
            })
            .collect();
        let ratio = BTreeMap::from([("M".to_owned(), garments)]);
        let spec = MarkerOrder {
            pieces: &pieces,
            ratio: &ratio,
            fabric: &cloth,
            spreading: Spreading::FaceUp,
            min_gap: Um(gap),
        }
        .spec()?;
        let result = run(&spec, 120, seed);
        prop_assert!(result.is_ok(), "{result:?}");
    }

    /// Flaws: a valid marker is found however the flaws lie.
    #[test]
    fn flaws_are_avoided(
        pieces in prop::collection::vec(any_piece(), 1..4),
        flaws in prop::collection::vec((0i32..1_500, 0i32..700, 5i32..100, 0u8..5), 1..6),
        seed in any::<u64>(),
    ) {
        let mut cloth = fabric(800);
        cloth.flaws = flaws
            .into_iter()
            .map(|(x, y, side, quality)| Flaw {
                outline: polygon(&[(x, y), (x + side, y), (x + side, y + side), (x, y + side)]),
                quality,
            })
            .collect();
        let result = run(&spec(&pieces, 2, &cloth, Spreading::FaceUp)?, 120, seed);
        prop_assert!(result.is_ok(), "{result:?}");
    }
}

proptest! {
    /// Spreading: the lay gives exactly the ordered pieces, left and right.
    #[test]
    fn a_lay_gives_exactly_the_ordered_pieces(
        pieces in prop::collection::vec(any_piece(), 1..5),
        garments in 1u32..6,
        nap in any_nap(),
        spreading in any_spreading(),
    ) {
        let mut cloth = fabric(900);
        cloth.nap = nap;
        let spec = match spec(&pieces, garments, &cloth, spreading) {
            Ok(spec) => spec,
            Err(OrderError::Unpaired { piece }) => {
                let q = pieces[piece].pattern.quantity;
                prop_assert!(spreading == Spreading::FaceToFace && q.as_drawn != q.mirrored);
                return Ok(());
            }
            Err(OrderError::OddCount { .. }) => {
                prop_assert_eq!((spreading, garments % 2), (Spreading::FaceToFace, 1));
                return Ok(());
            }
            Err(error) => return Err(error.into()),
        };
        for (piece, placed) in pieces.iter().zip(spec.pieces().values()) {
            let q = piece.pattern.quantity;
            let mirrored = placed.copies.iter().filter(|c| c.mirrored == Some(true)).count();
            let total = placed.copies.len();
            let needed = (q.as_drawn * garments) as usize + (q.mirrored * garments) as usize;
            match spreading {
                Spreading::FaceUp => {
                    prop_assert_eq!(total, needed);
                    prop_assert_eq!(mirrored, (q.mirrored * garments) as usize);
                }
                // Two layers per placed piece.
                Spreading::FaceToFace => {
                    prop_assert_eq!(2 * total, needed);
                    prop_assert!(placed.copies.iter().all(|c| c.mirrored.is_none()));
                }
            }
        }
    }

    /// Shrinkage: after the wash, every point is back where the pattern has it.
    #[test]
    fn washing_undoes_the_enlargement(
        x in -2_000_000i64..2_000_000,
        y in -2_000_000i64..2_000_000,
        length in 0u16..=2_000,
        width in 0u16..=2_000,
    ) {
        let cut = Shrinkage { length, width }.before_wash(Point::new(x, y));
        let washed = |value: Um, percent: u16| {
            (value.0 as f64 * (1.0 - f64::from(percent) / 10_000.0)).round() as i64
        };
        prop_assert!((washed(cut.x, length) - x).abs() <= 1);
        prop_assert!((washed(cut.y, width) - y).abs() <= 1);
    }
}
