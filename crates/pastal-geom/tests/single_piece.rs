//! The fast check of one piece says the same as the full check.
#![allow(clippy::expect_used)]

use std::collections::BTreeMap;

use pastal_geom::{
    Outline, Point, Pose, Rotation, Um,
    validator::{
        Fabric, Flaw, Marker, MarkerSpec, OrientationRule, Piece, PieceId, Placement, RequiredCopy,
        Rules, StripeRule, StripeTarget, smallest_gap, validate, violations_of,
    },
};
use proptest::prelude::*;

fn spec() -> MarkerSpec {
    let points = [(0, 0), (300, 0), (260, 120), (0, 160)];
    let points = points.map(|(x, y)| Point::from_mm(x, y)).to_vec();
    let piece = |min_quality| Piece {
        outline: Outline::new(points.clone()).expect("the outline is simple"),
        copies: (0..4)
            .map(|copy| RequiredCopy {
                copy,
                garment: copy / 2,
                mirrored: Some(copy == 3),
            })
            .collect(),
        orientation: OrientationRule {
            max_tilt: 1_000,
            ..OrientationRule::TWO_WAY
        },
        stripe: Some(StripeRule {
            reference: Point::from_mm(10, 10),
            target: StripeTarget::Shared(0),
        }),
        min_quality,
    };
    let flaw = Outline::rectangle(Point::from_mm(400, 100), Point::from_mm(500, 200));
    let fabric = Fabric {
        usable_width: Um::from_mm(700),
        repeat_x: Some(Um::from_mm(50)),
        repeat_y: None,
        flaws: vec![Flaw {
            outline: flaw.expect("a rectangle is simple"),
            quality: 0,
        }],
    };
    let rules = Rules {
        min_gap: Um::from_mm(4),
        one_direction_per_garment: true,
        ..Rules::default()
    };
    let pieces = BTreeMap::from([(PieceId(0), piece(0)), (PieceId(1), piece(1))]);
    MarkerSpec::new(pieces, fabric, rules).expect("the specification is consistent")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn one_piece_is_judged_like_in_the_full_check(
        placements in prop::collection::vec(
            (0u32..3, 0u32..5, any::<bool>(), 0i32..4, -1_500i32..1_500, -100i64..900, -100i64..700),
            1..9,
        ),
        length in 300i32..1_000,
    ) {
        let spec = spec();
        let marker = Marker {
            length: Um::from_mm(length),
            placements: placements
                .into_iter()
                .map(|(piece, copy, mirrored, quarter, tilt, x, y)| Placement {
                    piece: PieceId(piece),
                    copy,
                    pose: Pose {
                        mirrored,
                        rotation: Rotation::from_millidegrees(quarter * 90_000 + tilt),
                        position: Point::new(x * 1_000, y * 1_000),
                    },
                })
                .collect(),
        };
        let all = validate(&spec, marker.clone()).err().unwrap_or_default();
        for index in 0..marker.placements.len() {
            let mut expected = all.clone();
            expected.retain(|violation| violation.concerns(index));
            prop_assert_eq!(violations_of(&spec, &marker, index), expected);
        }
    }
}

#[test]
fn the_smallest_gap_is_measured() {
    let spec = spec();
    let at = |copy, x| Placement {
        piece: PieceId(0),
        copy,
        pose: Pose {
            position: Point::new(x, 0),
            ..Pose::default()
        },
    };
    let marker = Marker {
        length: Um::from_mm(1_000),
        placements: vec![at(0, 0), at(1, 307_500), at(2, 650_000)],
    };
    assert_eq!(
        smallest_gap(&spec, &marker, Um::from_mm(100)),
        Some(Um(7_500))
    );
    assert_eq!(smallest_gap(&spec, &marker, Um::from_mm(5)), None);
}
