//! Properties that have to hold for every input.
#![allow(clippy::expect_used)]

use std::collections::BTreeMap;

use pastal_geom::{
    CleanOptions, Outline, Point, Pose, RawPath, RawPoint, Rotation, Um, clean, simplify_outward,
    validator::{
        Fabric, Marker, MarkerSpec, OrientationRule, Piece, PieceId, Placement, RequiredCopy,
        Rules, Violation, validate,
    },
};
use proptest::prelude::*;

/// A random shape with dents: corners around a centre at random distances.
fn star() -> impl Strategy<Value = Outline> {
    prop::collection::vec((0.2f64..1.0, 20_000f64..300_000.0), 3..40).prop_filter_map(
        "touches itself after rounding",
        |corners| {
            let total: f64 = corners.iter().map(|(step, _)| step).sum();
            let mut angle = 0.0;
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

fn pose() -> impl Strategy<Value = Pose> {
    (
        any::<bool>(),
        0..360_000i32,
        -200_000..200_000i64,
        -200_000..200_000i64,
    )
        .prop_map(|(mirrored, angle, x, y)| Pose {
            mirrored,
            rotation: Rotation::from(angle),
            position: Point::new(x, y),
        })
}

fn distance_to(p: Point, outline: &Outline) -> f64 {
    let (px, py) = (p.x.0 as f64, p.y.0 as f64);
    outline
        .edges()
        .map(|(a, b)| {
            let (ax, ay) = (a.x.0 as f64, a.y.0 as f64);
            let (dx, dy) = (b.x.0 as f64 - ax, b.y.0 as f64 - ay);
            let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (px - ax - t * dx).hypot(py - ay - t * dy)
        })
        .fold(f64::INFINITY, f64::min)
}

fn perimeter(outline: &Outline) -> f64 {
    outline
        .edges()
        .map(|(a, b)| ((a.x - b.x).0 as f64).hypot((a.y - b.y).0 as f64))
        .sum()
}

/// Whether the open segments cross in a single inner point.
fn cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| {
        let (ux, uy) = (i128::from((q.x - p.x).0), i128::from((q.y - p.y).0));
        let (vx, vy) = (i128::from((r.x - p.x).0), i128::from((r.y - p.y).0));
        (ux * vy - uy * vx).signum()
    };
    side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0
}

fn spec(outlines: &[Outline], rules: Rules) -> MarkerSpec {
    let pieces: BTreeMap<PieceId, Piece> = (0..)
        .zip(outlines)
        .map(|(i, outline)| {
            (
                PieceId(i),
                Piece {
                    outline: outline.clone(),
                    copies: vec![RequiredCopy {
                        copy: 0,
                        garment: 0,
                        mirrored: None,
                    }],
                    orientation: OrientationRule {
                        quarter_turns: [true; 4],
                        max_tilt: 45_000,
                    },
                    stripe: None,
                    min_quality: 0,
                },
            )
        })
        .collect();
    let fabric = Fabric {
        usable_width: Um::from_mm(1_000),
        repeat_x: None,
        repeat_y: None,
        flaws: vec![],
    };
    MarkerSpec::new(pieces, fabric, rules).expect("the specification is consistent")
}

fn overlaps(violations: &[Violation]) -> Vec<(usize, usize, f64)> {
    violations
        .iter()
        .filter_map(|v| match v {
            Violation::Overlap { a, b, area_mm2 } => Some((*a, *b, *area_mm2)),
            _ => None,
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn simplification_contains_the_original(outline in star(), tolerance in 0..5_000i64) {
        let simple = simplify_outward(&outline, Um(tolerance));

        prop_assert!(simple.points().len() <= outline.points().len());
        prop_assert!(simple.doubled_area() >= outline.doubled_area());
        for p in outline.points() {
            prop_assert!(simple.contains(*p), "{p:?} was cut off");
        }
        for (a, b) in outline.edges() {
            for (c, d) in simple.edges() {
                prop_assert!(!cross(a, b, c, d), "an edge leaves the simplified outline");
            }
        }
        // Points along the new boundary stay near the old one.
        for (a, b) in simple.edges() {
            for i in 0..=8 {
                let p = Point::new(
                    a.x.0 + (b.x - a.x).0 * i / 8,
                    a.y.0 + (b.y - a.y).0 * i / 8,
                );
                prop_assert!(distance_to(p, &outline) <= tolerance as f64 + 1.5);
            }
        }
    }

    #[test]
    fn quarter_turns_keep_the_exact_area(
        outline in star(),
        mirrored in any::<bool>(),
        turns in 0..4i32,
    ) {
        let pose = Pose { mirrored, rotation: Rotation::from(turns * 90_000), ..Pose::default() };
        let placed = pose.apply_to(&outline);
        prop_assert_eq!(placed.map(|p| p.doubled_area()), Ok(outline.doubled_area()));
    }

    #[test]
    fn cleaning_never_panics(
        paths in prop::collection::vec(
            (
                prop::collection::vec(
                    (prop_oneof![any::<f64>(), -5.0..5.0f64], prop_oneof![any::<f64>(), -5.0..5.0f64]),
                    0..8,
                ),
                any::<bool>(),
            ),
            0..5,
        )
    ) {
        let paths: Vec<RawPath> = paths
            .into_iter()
            .map(|(points, closed)| RawPath {
                points: points.into_iter().map(|(x, y)| RawPoint { x, y }).collect(),
                closed,
            })
            .collect();
        let _ = clean(&paths, CleanOptions::default());
    }

    #[test]
    fn loose_lines_in_any_order_give_the_same_outline(
        outline in star(),
        order in any::<prop::sample::Index>(),
        flips in prop::collection::vec(any::<bool>(), 40),
    ) {
        let mut paths: Vec<RawPath> = outline
            .edges()
            .zip(flips)
            .map(|((a, b), flip)| {
                let (a, b) = if flip { (b, a) } else { (a, b) };
                RawPath {
                    points: [a, b].map(|p| RawPoint { x: p.x.to_mm(), y: p.y.to_mm() }).to_vec(),
                    closed: false,
                }
            })
            .collect();
        let middle = order.index(paths.len());
        paths.rotate_left(middle);
        let cleaned = clean(&paths, CleanOptions { join_tolerance: Um::ZERO });
        prop_assert_eq!(cleaned.map(|c| c.outline.doubled_area()), Ok(outline.doubled_area()));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(150))]

    /// The validator intersects polygons with a sweep algorithm. Counting grid
    /// points with the exact point test is slow and coarse but independent.
    #[test]
    fn overlap_agrees_with_counting_points(a in star(), b in star(), p in pose(), q in pose()) {
        const CELLS: i64 = 120;
        let (Ok(pa), Ok(pb)) = (p.apply_to(&a), q.apply_to(&b)) else {
            return Ok(());
        };
        let (ba, bb) = (pa.bounds(), pb.bounds());
        let (x0, x1) = (ba.min.x.max(bb.min.x).0, ba.max.x.min(bb.max.x).0);
        let (y0, y1) = (ba.min.y.max(bb.min.y).0, ba.max.y.min(bb.max.y).0);
        let mut hits = 0u32;
        if x0 < x1 && y0 < y1 {
            for i in 0..CELLS {
                for j in 0..CELLS {
                    let point = Point::new(
                        x0 + (x1 - x0) * (2 * i + 1) / (2 * CELLS),
                        y0 + (y1 - y0) * (2 * j + 1) / (2 * CELLS),
                    );
                    hits += u32::from(pa.contains(point) && pb.contains(point));
                }
            }
        }
        let (cx, cy) = ((x1 - x0).max(0) as f64 / CELLS as f64, (y1 - y0).max(0) as f64 / CELLS as f64);
        let counted = f64::from(hits) * cx * cy / 1e6;
        // Only cells on a boundary can be counted wrongly.
        let slack = (perimeter(&pa) + perimeter(&pb)) * cx.hypot(cy) / 1e6 + 1.0;

        let marker = Marker {
            length: Um::from_mm(1_000),
            placements: vec![
                Placement { piece: PieceId(0), copy: 0, pose: p },
                Placement { piece: PieceId(1), copy: 0, pose: q },
            ],
        };
        let rules = Rules { tolerance: Um::ZERO, ..Rules::default() };
        let violations = validate(&spec(&[a, b], rules), marker).err().unwrap_or_default();
        let measured = overlaps(&violations).first().map_or(0.0, |o| o.2);
        prop_assert!((measured - counted).abs() <= slack, "{measured} against {counted} +- {slack}");
    }

    /// Pieces in separate columns are valid. Pushing one into its neighbour is
    /// not, and the order of the placements does not matter.
    #[test]
    fn columns_are_valid_until_one_is_pushed(
        outlines in prop::collection::vec(star(), 2..7),
        gap in 0..20_000i64,
        victim in any::<prop::sample::Index>(),
    ) {
        let rules = Rules { min_gap: Um(gap), ..Rules::default() };
        let mut x = 0;
        let mut placements: Vec<Placement> = Vec::new();
        for (i, outline) in (0..).zip(&outlines) {
            let bounds = outline.bounds();
            placements.push(Placement {
                piece: PieceId(i),
                copy: 0,
                pose: Pose {
                    position: Point::new(x - bounds.min.x.0, -bounds.min.y.0),
                    ..Pose::default()
                },
            });
            x += bounds.length().0 + gap;
        }
        let spec = spec(&outlines, rules);
        let marker = Marker { length: Um(x), placements };
        prop_assert!(validate(&spec, marker.clone()).is_ok());

        // Put the centre of one piece onto the centre of the next one. They
        // share an area if both contain their centre. A star with few corners
        // may not: an angle between two of them can be more than 180 degrees.
        let i = victim.index(outlines.len() - 1);
        let centre = Point::new(0, 0);
        prop_assume!(outlines[i..=i + 1].iter().all(|o| o.contains(centre)));
        let mut pushed = marker;
        let target = pushed.placements[i + 1].pose.position;
        pushed.placements[i].pose.position = target;
        let violations = validate(&spec, pushed.clone()).err().unwrap_or_default();
        prop_assert!(overlaps(&violations).iter().any(|o| (o.0, o.1) == (i, i + 1)));

        let last = pushed.placements.len() - 1;
        pushed.placements.reverse();
        let reversed = validate(&spec, pushed).err().unwrap_or_default();
        prop_assert_eq!(reversed.len(), violations.len());
        prop_assert!(overlaps(&reversed).iter().any(|o| (o.0, o.1) == (last - i - 1, last - i)));
    }
}
