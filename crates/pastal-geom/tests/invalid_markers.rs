//! Twenty markers that must be refused, each for exactly one known reason, and
//! the valid marker that they are derived from.

use std::{collections::BTreeMap, error::Error};

use pastal_geom::{
    Outline, Point, Pose, Rotation, Um,
    validator::{
        Edge, Fabric, Flaw, Marker, MarkerSpec, OrientationRule, Piece, PieceId, Placement,
        RequiredCopy, Rules, StripeRule, StripeTarget, Violation, validate,
    },
};

type TestResult = Result<(), Box<dyn Error>>;

const BODY: PieceId = PieceId(1);
const SLEEVE: PieceId = PieceId(2);

/// Two garments. Each has one body and a left and a right sleeve.
struct Case {
    pieces: BTreeMap<PieceId, Piece>,
    fabric: Fabric,
    rules: Rules,
    marker: Marker,
}

fn placement(piece: PieceId, copy: u32, mirrored: bool, x: i32, y: i32) -> Placement {
    Placement {
        piece,
        copy,
        pose: Pose {
            mirrored,
            rotation: Rotation::R0,
            position: Point::from_mm(x, y),
        },
    }
}

/// A valid marker: 1,200 mm of fabric that is 1,000 mm wide.
///
/// ```text
/// y 1000 +-----------------------------+
///        | sleeve R 1    | sleeve R 2  |   y 800 .. 1000
///        | sleeve L 1    | sleeve L 2  |   y 600 .. 800
///        | body 1        | body 2      |   y 0 .. 600
///        +-----------------------------+
/// ```
fn valid() -> Result<Case, Box<dyn Error>> {
    // An L shape, so that bounding boxes alone cannot decide.
    let body = Outline::new(vec![
        Point::from_mm(0, 0),
        Point::from_mm(600, 0),
        Point::from_mm(600, 400),
        Point::from_mm(400, 400),
        Point::from_mm(400, 600),
        Point::from_mm(0, 600),
    ])?;
    // A wedge: 500 mm long, from 200 mm to 100 mm high.
    let sleeve = Outline::new(vec![
        Point::from_mm(0, 0),
        Point::from_mm(500, 0),
        Point::from_mm(500, 100),
        Point::from_mm(0, 200),
    ])?;
    let pieces = BTreeMap::from([
        (
            BODY,
            Piece {
                outline: body,
                copies: vec![
                    RequiredCopy {
                        copy: 1,
                        garment: 1,
                        mirrored: Some(false),
                    },
                    RequiredCopy {
                        copy: 2,
                        garment: 2,
                        mirrored: Some(false),
                    },
                ],
                orientation: OrientationRule::TWO_WAY,
                stripe: None,
                min_quality: 5,
            },
        ),
        (
            SLEEVE,
            Piece {
                outline: sleeve,
                copies: (0..4)
                    .map(|i| RequiredCopy {
                        copy: i + 1,
                        garment: i / 2 + 1,
                        mirrored: Some(i % 2 == 1),
                    })
                    .collect(),
                orientation: OrientationRule::TWO_WAY,
                stripe: None,
                min_quality: 5,
            },
        ),
    ]);
    Ok(Case {
        pieces,
        fabric: Fabric {
            usable_width: Um::from_mm(1_000),
            repeat_x: None,
            repeat_y: None,
            flaws: vec![],
        },
        rules: Rules::default(),
        marker: Marker {
            length: Um::from_mm(1_200),
            placements: vec![
                placement(BODY, 1, false, 0, 0),
                placement(BODY, 2, false, 600, 0),
                placement(SLEEVE, 1, false, 0, 600),
                placement(SLEEVE, 2, true, 0, 1_000),
                placement(SLEEVE, 3, false, 600, 600),
                placement(SLEEVE, 4, true, 600, 1_000),
            ],
        },
    })
}

fn judge(case: Case) -> Result<Vec<Violation>, Box<dyn Error>> {
    let spec = MarkerSpec::new(case.pieces, case.fabric, case.rules)?;
    Ok(validate(&spec, case.marker).err().unwrap_or_default())
}

fn at(case: &mut Case, index: usize) -> Result<&mut Placement, String> {
    case.marker
        .placements
        .get_mut(index)
        .ok_or_else(|| format!("no placement {index}"))
}

fn piece(case: &mut Case, id: PieceId) -> Result<&mut Piece, String> {
    case.pieces.get_mut(&id).ok_or_else(|| "no piece".into())
}

#[test]
fn the_base_marker_is_valid() -> TestResult {
    let case = valid()?;
    let spec = MarkerSpec::new(case.pieces, case.fabric, case.rules)?;
    let marker = validate(&spec, case.marker).map_err(|v| format!("{v:?}"))?;
    // Bodies 2 x 320,000 mm2 and sleeves 4 x 75,000 mm2 on 1,200,000 mm2.
    assert!((marker.efficiency() - 940_000.0 / 1_200_000.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn case_01_piece_missing() -> TestResult {
    let mut case = valid()?;
    case.marker.placements.pop();
    assert_eq!(
        judge(case)?,
        [Violation::Missing {
            piece: SLEEVE,
            copy: 4
        }]
    );
    Ok(())
}

#[test]
fn case_02_copy_placed_twice() -> TestResult {
    let mut case = valid()?;
    case.marker.length = Um::from_mm(1_800);
    case.marker
        .placements
        .push(placement(BODY, 1, false, 1_200, 0));
    assert_eq!(judge(case)?, [Violation::Repeated { placement: 6 }]);
    Ok(())
}

#[test]
fn case_03_piece_that_nobody_ordered() -> TestResult {
    let mut case = valid()?;
    case.marker.length = Um::from_mm(1_800);
    case.marker
        .placements
        .push(placement(BODY, 3, false, 1_200, 0));
    assert_eq!(judge(case)?, [Violation::Unexpected { placement: 6 }]);
    Ok(())
}

#[test]
fn case_04_two_left_sleeves() -> TestResult {
    let mut case = valid()?;
    // The unmirrored sleeve needs its corner at the lower side.
    *at(&mut case, 3)? = placement(SLEEVE, 2, false, 0, 800);
    assert_eq!(judge(case)?, [Violation::WrongSide { placement: 3 }]);
    Ok(())
}

#[test]
fn case_05_across_the_grain() -> TestResult {
    let mut case = valid()?;
    case.marker.length = Um::from_mm(1_800);
    at(&mut case, 1)?.pose = Pose {
        mirrored: false,
        rotation: Rotation::R90,
        position: Point::from_mm(1_800, 0),
    };
    assert_eq!(judge(case)?, [Violation::Orientation { placement: 1 }]);
    Ok(())
}

#[test]
fn case_06_upside_down_on_velvet() -> TestResult {
    let mut case = valid()?;
    piece(&mut case, BODY)?.orientation = OrientationRule::ONE_WAY;
    case.marker.length = Um::from_mm(1_800);
    at(&mut case, 1)?.pose = Pose {
        mirrored: false,
        rotation: Rotation::R180,
        position: Point::from_mm(1_800, 600),
    };
    assert_eq!(judge(case)?, [Violation::Orientation { placement: 1 }]);
    Ok(())
}

#[test]
fn case_07_tilted_more_than_allowed() -> TestResult {
    let mut case = valid()?;
    piece(&mut case, BODY)?.orientation.max_tilt = 2_000;
    case.marker.length = Um::from_mm(1_900);
    at(&mut case, 1)?.pose = Pose {
        mirrored: false,
        rotation: Rotation::from_millidegrees(2_001),
        position: Point::from_mm(1_250, 10),
    };
    assert_eq!(judge(case)?, [Violation::Orientation { placement: 1 }]);
    Ok(())
}

#[test]
fn case_08_one_garment_in_two_directions() -> TestResult {
    let mut case = valid()?;
    case.rules.one_direction_per_garment = true;
    case.marker.length = Um::from_mm(1_800);
    at(&mut case, 4)?.pose = Pose {
        mirrored: false,
        rotation: Rotation::R180,
        position: Point::from_mm(1_750, 900),
    };
    assert_eq!(
        judge(case)?,
        [Violation::MixedDirection {
            placement: 4,
            garment: 2
        }]
    );
    Ok(())
}

#[test]
fn case_09_out_of_reach() -> TestResult {
    let mut case = valid()?;
    at(&mut case, 0)?.pose.position = Point::new(i64::MAX, 0);
    assert_eq!(judge(case)?, [Violation::Unmeasurable { placement: 0 }]);
    Ok(())
}

#[test]
fn case_10_before_the_start() -> TestResult {
    let mut case = valid()?;
    at(&mut case, 0)?.pose.position = Point::new(-101, 0);
    assert_eq!(
        judge(case)?,
        [Violation::Outside {
            placement: 0,
            edge: Edge::Start,
            by: Um(101)
        }]
    );
    Ok(())
}

#[test]
fn case_11_longer_than_the_marker() -> TestResult {
    let mut case = valid()?;
    case.marker.length = Um(1_199_899);
    assert_eq!(
        judge(case)?,
        [Violation::Outside {
            placement: 1,
            edge: Edge::End,
            by: Um(101)
        }]
    );
    Ok(())
}

#[test]
fn case_12_over_the_lower_selvedge() -> TestResult {
    let mut case = valid()?;
    at(&mut case, 0)?.pose.position = Point::new(0, -101);
    assert_eq!(
        judge(case)?,
        [Violation::Outside {
            placement: 0,
            edge: Edge::Lower,
            by: Um(101)
        }]
    );
    Ok(())
}

#[test]
fn case_13_fabric_narrower_than_planned() -> TestResult {
    let mut case = valid()?;
    case.fabric.usable_width = Um(999_500);
    let over = |placement| Violation::Outside {
        placement,
        edge: Edge::Upper,
        by: Um(500),
    };
    assert_eq!(judge(case)?, [over(3), over(5)]);
    Ok(())
}

#[test]
fn case_14_overlap_just_over_the_tolerance() -> TestResult {
    let mut case = valid()?;
    // The strip is 0.11 mm wide and 400 mm long.
    at(&mut case, 1)?.pose.position = Point::new(599_890, 0);
    let violations = judge(case)?;
    let [
        Violation::Overlap {
            a: 0,
            b: 1,
            area_mm2,
        },
    ] = violations.as_slice()
    else {
        return Err(format!("{violations:?}").into());
    };
    assert!((area_mm2 - 44.0).abs() < 1e-6, "{area_mm2}");
    Ok(())
}

#[test]
fn case_15_small_piece_hidden_inside_a_large_one() -> TestResult {
    let mut case = valid()?;
    // No edges cross: the sleeve lies completely inside the body.
    at(&mut case, 2)?.pose.position = Point::from_mm(50, 50);
    let violations = judge(case)?;
    let [
        Violation::Overlap {
            a: 0,
            b: 2,
            area_mm2,
        },
    ] = violations.as_slice()
    else {
        return Err(format!("{violations:?}").into());
    };
    assert!((area_mm2 - 75_000.0).abs() < 1e-6, "{area_mm2}");
    Ok(())
}

#[test]
fn case_16_two_pieces_in_the_same_place() -> TestResult {
    let mut case = valid()?;
    at(&mut case, 1)?.pose.position = Point::from_mm(0, 0);
    let violations = judge(case)?;
    let [
        Violation::Overlap {
            a: 0,
            b: 1,
            area_mm2,
        },
    ] = violations.as_slice()
    else {
        return Err(format!("{violations:?}").into());
    };
    assert!((area_mm2 - 320_000.0).abs() < 1e-6, "{area_mm2}");
    Ok(())
}

#[test]
fn case_17_no_room_for_the_knife() -> TestResult {
    let mut case = valid()?;
    // All other neighbours are moved 5 mm apart; the bodies are 4.8 mm apart.
    case.rules.min_gap = Um::from_mm(5);
    case.fabric.usable_width = Um::from_mm(1_010);
    case.marker.length = Um::from_mm(1_205);
    at(&mut case, 1)?.pose.position = Point::new(604_800, 0);
    for (index, x, y) in [(2, 0, 605), (3, 0, 1_010), (4, 605, 605), (5, 605, 1_010)] {
        at(&mut case, index)?.pose.position = Point::from_mm(x, y);
    }
    assert_eq!(
        judge(case)?,
        [Violation::Gap {
            a: 0,
            b: 1,
            distance: Um(4_800)
        }]
    );
    Ok(())
}

#[test]
fn case_18_check_does_not_meet_the_target() -> TestResult {
    let mut case = valid()?;
    case.fabric.repeat_x = Some(Um::from_mm(80));
    case.fabric.repeat_y = Some(Um::from_mm(50));
    piece(&mut case, BODY)?.stripe = Some(StripeRule {
        reference: Point::from_mm(100, 100),
        target: StripeTarget::Fixed(Point::from_mm(20, 0)),
    });
    // The first body meets the target, the second is 600 mm = 7.5 repeats away.
    assert_eq!(
        judge(case)?,
        [Violation::Stripe {
            placement: 1,
            off_x: Um::from_mm(40),
            off_y: Um::ZERO
        }]
    );
    Ok(())
}

#[test]
fn case_19_stripes_of_a_pair_do_not_match() -> TestResult {
    let mut case = valid()?;
    case.fabric.repeat_y = Some(Um::from_mm(30));
    piece(&mut case, SLEEVE)?.stripe = Some(StripeRule {
        reference: Point::from_mm(100, 0),
        target: StripeTarget::Shared(1),
    });
    // The references are 400 mm apart, which is 10 mm more than 13 repeats.
    let off = |placement| Violation::Stripe {
        placement,
        off_x: Um::ZERO,
        off_y: Um::from_mm(10),
    };
    assert_eq!(judge(case)?, [off(3), off(5)]);
    Ok(())
}

#[test]
fn case_20_piece_on_a_flaw() -> TestResult {
    let mut case = valid()?;
    let stain = Outline::rectangle(Point::from_mm(550, 350), Point::from_mm(590, 390))?;
    let accepted = Outline::rectangle(Point::from_mm(10, 10), Point::from_mm(40, 40))?;
    // The notch of the L-shaped body: inside its box but outside its outline.
    let in_the_notch = Outline::rectangle(Point::from_mm(420, 420), Point::from_mm(580, 580))?;
    case.fabric.flaws = vec![
        Flaw {
            outline: accepted,
            quality: 5,
        },
        Flaw {
            outline: in_the_notch,
            quality: 0,
        },
        Flaw {
            outline: stain,
            quality: 4,
        },
    ];
    assert_eq!(
        judge(case)?,
        [Violation::Flaw {
            placement: 0,
            flaw: 2
        }]
    );
    Ok(())
}
