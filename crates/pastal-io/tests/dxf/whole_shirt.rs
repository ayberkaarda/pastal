//! The complete shirt pattern, and half pieces.

use std::fmt::Write;

use pastal_geom::{Point, Rotation, Um};
use pastal_io::dxf::{Encoding, UnitSource, WarningKind};
use pastal_model::{Grain, Quantity};

use crate::{
    TestResult, import,
    shirt::shirt,
    writer::{Dxf, Pattern},
};

#[test]
fn the_shirt_is_read_without_any_remark() -> TestResult {
    let report = import(shirt().write().as_bytes(), None)?;
    assert_eq!(report.warnings, []);
    assert_eq!(report.rejected, []);
    assert_eq!(report.file.style.as_deref(), Some("GOMLEK 01"));
    assert_eq!(report.file.unit_source, UnitSource::File);
    assert_eq!(report.file.encoding, Encoding::Utf8);

    let mut table = String::new();
    for piece in &report.pieces {
        assert_eq!(piece.grain, Grain::Drawn);
        let bounds = piece.outline.bounds();
        writeln!(
            table,
            "{:<10} {:<3} {}+{} | {:>7.1} x {:>6.1} mm, {:>7.1} cm2, {:>3} points | {} notches, {} holes, {} lines, {} stripe points",
            piece.name,
            piece.size.as_deref().unwrap_or("-"),
            piece.quantity.as_drawn,
            piece.quantity.mirrored,
            bounds.length().to_mm(),
            bounds.width().to_mm(),
            piece.outline.area_mm2() / 100.0,
            piece.outline.points().len(),
            piece.notches.len(),
            piece.drill_holes.len(),
            piece.lines.len(),
            piece.stripe_points.len(),
        )?;
    }
    insta::assert_snapshot!("shirt", table);
    Ok(())
}

/// A trapezoid that is drawn as its lower half. The mirror line is the upper
/// edge.
fn half_piece() -> Dxf {
    let mut dxf = Dxf::default();
    dxf.text(1, "Piece Name: SIRT")
        .text(1, "Quantity: 1")
        .polyline(
            1,
            true,
            &[
                (0.0, 0.0, 0.0),
                (400.0, 50.0, 0.0),
                (400.0, 200.0, 0.0),
                (0.0, 200.0, 0.0),
            ],
        )
        .line(6, (400.0, 200.0), (0.0, 200.0))
        .line(7, (100.0, 180.0), (300.0, 180.0))
        .notch((400.0, 100.0), 6.0, 170.0)
        .notch((400.0, 200.0), 6.0, 180.0)
        .point(13, (100.0, 100.0))
        .point(13, (200.0, 100.0))
        .text_at(13, (200.0, 100.0), "NM")
        .line(8, (50.0, 150.0), (60.0, 150.0));
    dxf
}

#[test]
fn a_half_piece_is_completed_along_its_mirror_line() -> TestResult {
    let mut pattern = Pattern::new(&["Sample Size: M", "Units: METRIC"]);
    pattern.block("SIRT", &half_piece());
    let report = import(pattern.write().as_bytes(), None)?;
    assert_eq!(report.rejected, []);
    let kinds: Vec<_> = report.warnings.iter().map(|w| w.kind.clone()).collect();
    assert_eq!(kinds, [WarningKind::Unfolded]);

    let piece = report.pieces.first().ok_or("no piece")?;
    // Twice (200 + 150) / 2 x 400.
    assert_eq!(piece.outline.doubled_area(), 2 * 140_000 * 1_000_000);
    assert_eq!(piece.outline.bounds().width(), Um::from_mm(400));
    assert_eq!(piece.outline.points().len(), 6);
    assert!(piece.outline.points().contains(&Point::from_mm(400, 350)));

    let notches: Vec<_> = piece.notches.iter().map(|n| (n.at, n.direction)).collect();
    let direction = |degrees: i32| Some(Rotation::from_millidegrees(degrees * 1_000));
    assert_eq!(
        notches,
        [
            (Point::from_mm(400, 100), direction(170)),
            (Point::from_mm(400, 200), direction(180)),
            (Point::from_mm(400, 300), direction(190)),
        ]
    );
    // The second hole is marked as not mirrored.
    let holes: Vec<_> = piece.drill_holes.iter().map(|h| h.at).collect();
    assert_eq!(
        holes,
        [(100, 100), (200, 100), (100, 300)].map(|(x, y)| Point::from_mm(x, y))
    );
    assert_eq!(piece.lines.len(), 2);
    assert_eq!(piece.notes, [""; 0]);
    Ok(())
}

#[test]
fn the_grain_line_is_laid_along_the_fabric() -> TestResult {
    // The same rectangle, drawn upright and with its grain line from top to
    // bottom.
    let mut dxf = Dxf::default();
    dxf.text(1, "Piece Name: MANSET")
        .text(1, "Quantity: 2,2")
        .rectangle(1, 70.0, 250.0)
        .line(7, (35.0, 200.0), (35.0, 50.0))
        .notch((70.0, 100.0), 6.0, 180.0);
    let mut pattern = Pattern::new(&["Sample Size: M", "Units: METRIC"]);
    pattern.block("MANSET", &dxf);
    let report = import(pattern.write().as_bytes(), None)?;
    assert_eq!(report.warnings, []);
    let piece = report.pieces.first().ok_or("no piece")?;
    assert_eq!(piece.outline.bounds().length(), Um::from_mm(250));
    assert_eq!(piece.outline.bounds().width(), Um::from_mm(70));
    assert_eq!(
        piece.quantity,
        Quantity {
            as_drawn: 2,
            mirrored: 2
        }
    );
    let notch = piece.notches.first().ok_or("no notch")?;
    assert_eq!(piece.outline.distance_to_edge(notch.at), Um::ZERO);
    // The notch still points into the piece.
    let inside = match notch.direction.map(Rotation::millidegrees) {
        Some(90_000) => Point::new(notch.at.x.0, notch.at.y.0 + 1_000),
        Some(270_000) => Point::new(notch.at.x.0, notch.at.y.0 - 1_000),
        other => return Err(format!("{other:?}").into()),
    };
    assert!(piece.outline.contains(inside));
    Ok(())
}

/// The target is two seconds; an unoptimised build has to reach it as well.
#[test]
fn two_hundred_pieces_are_read_quickly() -> TestResult {
    let mut pattern = shirt();
    let blocks = pattern.blocks.clone();
    for copy in 1..5 {
        pattern.blocks.extend(
            blocks
                .iter()
                .map(|(n, b)| (format!("{n}-{copy}"), b.clone())),
        );
    }
    let text = pattern.write();
    let start = std::time::Instant::now();
    let report = import(text.as_bytes(), None)?;
    let elapsed = start.elapsed();
    assert_eq!(report.pieces.len(), 200);
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
    println!("200 pieces: {elapsed:?}");
    Ok(())
}
