//! Files for printers and plotters, read back by a reader.
#![allow(clippy::expect_used)]

use std::collections::BTreeMap;

use hayro::{
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
        InterpreterCache, InterpreterSettings, SoftMask, font::GlyphRun, interpret_page,
    },
    hayro_syntax::Pdf,
    kurbo::{BezPath, Rect, Shape},
};
use pastal_geom::{
    Outline, Point, Pose, Rotation, Um,
    validator::{
        Fabric, Marker, MarkerSpec, OrientationRule, Piece, PieceId, Placement, RequiredCopy,
        Rules, validate,
    },
};
use pastal_io::output::{
    Drawing, HpglError, Ink, Origin, PlotterOptions, PrintTexts, Report, Row, Sheet, Table, Tiles,
    page_count, print_pdf, read_hpgl, render_page, report_csv, report_pdf, write_hpgl,
};
use pastal_model::{
    DrillHole, Grain, InnerLine, LineKind, Notch, NotchKind, PatternPiece, Quantity,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const POINTS: f64 = 72.0 / 25.4;

fn mm(x: i64, y: i64) -> Point {
    Point {
        x: Um(x * 1_000),
        y: Um(y * 1_000),
    }
}

/// Two pieces of 600 mm by 400 mm on a marker of 1 300 mm by 900 mm. The
/// second one is turned by half a turn.
fn drawing() -> Result<Drawing, Box<dyn std::error::Error>> {
    let outline = Outline::new(vec![mm(0, 0), mm(600, 0), mm(600, 400), mm(0, 400)])?;
    let notch = |kind, x| Notch {
        kind,
        at: mm(x, 0),
        direction: Some(Rotation::R90),
        depth: Um(6_000),
        width: Um(4_000),
    };
    let pattern = PatternPiece {
        name: "Ön beden".into(),
        size: Some("L".into()),
        material: None,
        quantity: Quantity {
            as_drawn: 1,
            mirrored: 0,
        },
        outline: outline.clone(),
        grain: Grain::Drawn,
        notches: vec![
            notch(NotchKind::SlitOrV, 100),
            notch(NotchKind::T, 150),
            notch(NotchKind::Castle, 200),
            notch(NotchKind::Check, 250),
            notch(NotchKind::U, 300),
            // The inner end is the base point here.
            Notch {
                at: mm(350, 6),
                ..notch(NotchKind::T, 350)
            },
            // Neither the direction nor the depth is stated.
            Notch {
                direction: None,
                depth: Um::ZERO,
                ..notch(NotchKind::SlitOrV, 400)
            },
        ],
        drill_holes: vec![DrillHole {
            at: mm(500, 300),
            diameter: Um::ZERO,
        }],
        lines: vec![InnerLine {
            kind: LineKind::Internal,
            points: vec![mm(50, 350), mm(150, 350)],
            closed: false,
        }],
        stripe_points: Vec::new(),
        plaid_points: Vec::new(),
        notes: Vec::new(),
    };
    let copies = (0..2).map(|copy| RequiredCopy {
        copy,
        garment: copy,
        mirrored: Some(false),
    });
    let piece = Piece {
        outline,
        copies: copies.collect(),
        orientation: OrientationRule::TWO_WAY,
        stripe: None,
        min_quality: 0,
    };
    let fabric = Fabric {
        usable_width: Um(900_000),
        repeat_x: None,
        repeat_y: None,
        flaws: Vec::new(),
    };
    let spec = MarkerSpec::new([(PieceId(0), piece)].into(), fabric, Rules::default())?;
    let place = |copy, rotation, position| Placement {
        piece: PieceId(0),
        copy,
        pose: Pose {
            mirrored: false,
            rotation,
            position,
        },
    };
    let marker = Marker {
        length: Um(1_300_000),
        placements: vec![
            place(0, Rotation::R0, mm(20, 100)),
            place(1, Rotation::R180, mm(1_280, 800)),
        ],
    };
    let valid = validate(&spec, marker).map_err(|v| format!("{v:?}"))?;
    let patterns = BTreeMap::from([(PieceId(0), pattern)]);
    Ok(Drawing::new(&spec, &valid, &patterns))
}

fn texts() -> PrintTexts {
    PrintTexts {
        title: "GM-214, 1: M1 L2 XL1".into(),
        square: "Önce bu kareyi ölç".into(),
        hint: "Kenarı 100 mm çıkmalı.".into(),
        above: "üstünde".into(),
        right: "sağında".into(),
        language: "tr".into(),
    }
}

/// Collects the extent of every line on a page, in points.
#[derive(Default)]
struct Lines(Vec<Rect>);

impl<'a> Device<'a> for Lines {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        if matches!(mode, DrawMode::Stroke(_)) {
            self.0.push((props.transform * path.clone()).bounding_box());
        }
    }
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// The lines on a page in millimetres from its upper left corner.
fn lines_of(file: &[u8], page: usize) -> Result<Vec<Rect>, Box<dyn std::error::Error>> {
    let pdf = Pdf::new(file.to_vec()).map_err(|e| format!("{e:?}"))?;
    let page = pdf.pages().get(page).ok_or("there is no such page")?;
    let (width, height) = page.render_dimensions();
    let area = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
    let cache = InterpreterCache::new();
    let turn = hayro::hayro_interpret::util::TransformExt::to_kurbo(&page.initial_transform(true));
    let settings = InterpreterSettings::default();
    let mut context = Context::new(turn, area, &cache, page.xref(), settings);
    let mut lines = Lines::default();
    interpret_page(page, &mut context, &mut lines);
    let scaled = |r: Rect| Rect::new(r.x0 / POINTS, r.y0 / POINTS, r.x1 / POINTS, r.y1 / POINTS);
    Ok(lines.0.into_iter().map(scaled).collect())
}

fn has(lines: &[Rect], width: f64, height: f64) -> bool {
    lines
        .iter()
        .any(|r| (r.width() - width).abs() < 0.01 && (r.height() - height).abs() < 0.01)
}

#[test]
fn the_square_is_100_mm_in_the_finished_file() -> TestResult {
    for sheet in [Sheet::A4, Sheet::A3, Sheet::roll(1_300.0, 900.0)] {
        let file = print_pdf(&drawing()?, sheet, &texts())?;
        assert!(has(&lines_of(&file, 0)?, 100.0, 100.0));
    }
    Ok(())
}

#[test]
fn a_roll_shows_the_pieces_in_their_size_and_place() -> TestResult {
    let file = print_pdf(&drawing()?, Sheet::roll(1_300.0, 900.0), &texts())?;
    assert_eq!(page_count(&file)?, 2);
    let lines = lines_of(&file, 1)?;
    assert!(has(&lines, 1_300.0, 900.0), "the cloth");
    let pieces: Vec<_> = lines
        .iter()
        .filter(|r| (r.width() - 600.0).abs() < 0.01 && (r.height() - 400.0).abs() < 0.01)
        .collect();
    assert_eq!(pieces.len(), 2);
    // 10 mm of margin; the cloth is 900 mm wide and y points up on it.
    assert!((pieces[0].x0 - 30.0).abs() < 0.01);
    assert!((pieces[0].y1 - (10.0 + 900.0 - 100.0)).abs() < 0.01);
    Ok(())
}

#[test]
fn sheets_cover_the_marker_and_share_their_marks() -> TestResult {
    let drawing = drawing()?;
    for sheet in [Sheet::A4, Sheet::A3] {
        let tiles = Tiles::new(sheet, drawing.length, drawing.width);
        let file = print_pdf(&drawing, sheet, &texts())?;
        let sheets: Vec<_> = tiles.iter().collect();
        assert_eq!(page_count(&file)?, sheets.len() + 1);
        let last = tiles.tile(tiles.columns - 1, tiles.rows - 1);
        assert!(last.max.0 >= drawing.length && last.min.1 <= 0.0);
        for tile in &sheets {
            let right =
                (tile.column + 1 < tiles.columns).then(|| tiles.tile(tile.column + 1, tile.row));
            let below = (tile.row + 1 < tiles.rows).then(|| tiles.tile(tile.column, tile.row + 1));
            let marks = tiles.registration_marks(tile);
            for next in right.iter().chain(&below) {
                let shared = tiles.registration_marks(next);
                let same = |a: &(f64, f64), b: &(f64, f64)| {
                    (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
                };
                let common = marks.iter().filter(|m| shared.iter().any(|s| same(m, s)));
                assert_eq!(common.count(), 2, "{} and {}", tile.name(), next.name());
            }
        }
    }
    Ok(())
}

#[test]
fn the_design_example_needs_the_expected_sheets() {
    let a3 = Tiles::new(Sheet::A3, 4_940.0, 1_460.0);
    assert_eq!((a3.rows, a3.columns), (4, 19));
    assert_eq!(a3.tile(7, 1).name(), "B8");
}

#[test]
fn a_page_can_be_drawn_and_a_missing_page_is_reported() -> TestResult {
    let file = print_pdf(&drawing()?, Sheet::A4, &texts())?;
    let picture = render_page(&file, 1, 1.0)?;
    assert_eq!(
        picture.pixels.len(),
        (picture.width * picture.height * 4) as usize
    );
    assert!(picture.pixels.chunks(4).any(|p| p[0] < 100));
    assert!(picture.pixels.chunks(4).all(|p| p[3] == 255));
    assert!(render_page(&file, 999, 1.0).is_err());
    assert!(render_page(b"no pdf", 0, 1.0).is_err());
    Ok(())
}

#[test]
fn a_plotter_file_reads_back_as_the_drawing() -> TestResult {
    let drawing = drawing()?;
    let file = write_hpgl(&drawing, &PlotterOptions::default());
    assert!(file.is_ascii());
    let pages = read_hpgl(&file)?;
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].strokes.len(), drawing.strokes.len());
    for (read, drawn) in pages[0].strokes.iter().zip(&drawing.strokes) {
        for (read, drawn) in read.iter().zip(drawn.path()) {
            // Half a plotter unit.
            assert!((read.0 - drawn.0).abs() <= 0.012_6);
            assert!((read.1 - drawn.1).abs() <= 0.012_6);
        }
    }
    assert_eq!(pages[0].labels[0].text, "On beden  L  1");
    Ok(())
}

#[test]
fn plotter_settings_reach_the_file() -> TestResult {
    let options = PlotterOptions {
        pen: 3,
        speed: Some(20),
        origin: Origin::Middle,
        frame: Some(500.0),
    };
    let drawing = drawing()?;
    let pages = read_hpgl(&write_hpgl(&drawing, &options))?;
    assert_eq!(pages.len(), 3);
    assert!(pages.iter().all(|p| (p.pen, p.speed) == (3, Some(20))));
    let mut cut = 0.0;
    for page in &pages {
        for point in page.strokes.iter().flatten() {
            assert!(point.0.abs() <= 250.02 && point.1.abs() <= 450.02);
        }
        cut += page.strokes.iter().map(|s| length(s)).sum::<f64>();
    }
    let whole = drawing
        .strokes
        .iter()
        .map(|s| length(&s.path().collect::<Vec<_>>()));
    let whole: f64 = whole.sum();
    assert!((cut - whole).abs() < 1.0, "{cut} and {whole}");
    Ok(())
}

fn length(line: &[(f64, f64)]) -> f64 {
    line.windows(2)
        .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
        .sum()
}

#[test]
fn unknown_plotter_instructions_are_reported() {
    assert_eq!(read_hpgl("IN;XX1;"), Err(HpglError::Unknown { at: 3 }));
    assert_eq!(read_hpgl("PU1;"), Err(HpglError::BadValue { at: 0 }));
    assert!(read_hpgl("LBtext").is_err());
    assert!(read_hpgl("ü").is_err());
}

#[test]
fn texts_stand_inside_their_piece_and_never_upside_down() -> TestResult {
    let drawing = drawing()?;
    assert_eq!(drawing.labels.len(), 2);
    for label in &drawing.labels {
        assert!(label.degrees.abs() < 1e-9);
    }
    let pieces = drawing
        .strokes
        .iter()
        .filter(|s| s.ink == Ink::Cut && s.closed);
    for (piece, label) in pieces.zip(&drawing.labels) {
        let (min, max) = piece.bounds();
        assert!(min.0 < label.at.0 && label.at.0 < max.0);
        assert!(min.1 < label.at.1 && label.at.1 < max.1);
    }
    Ok(())
}

#[test]
fn notches_are_drawn_the_way_the_pattern_means_them() -> TestResult {
    let drawing = drawing()?;
    // The first piece starts at (20, 100).
    let has = |ink, line: [(f64, f64); 2]| {
        let close = |a: &(f64, f64), b: &(f64, f64)| (a.0 - b.0).hypot(a.1 - b.1) < 0.002;
        drawing.strokes.iter().any(|s| {
            s.ink == ink
                && s.points.len() == 2
                && s.points.iter().zip(&line).all(|(a, b)| close(a, b))
        })
    };
    // The bar of a T is at the inner end, wherever the base point is.
    assert!(has(Ink::Cut, [(170.0, 100.0), (170.0, 106.0)]));
    assert!(has(Ink::Cut, [(172.0, 106.0), (168.0, 106.0)]));
    assert!(has(Ink::Cut, [(370.0, 100.0), (370.0, 106.0)]));
    assert!(has(Ink::Cut, [(372.0, 106.0), (368.0, 106.0)]));
    // An incomplete notch is a mark into the piece, not a cut.
    assert!(has(Ink::Mark, [(420.0, 100.0), (420.0, 104.0)]));
    Ok(())
}

#[test]
fn the_plotter_file_is_stable() -> TestResult {
    insta::assert_snapshot!(
        write_hpgl(&drawing()?, &PlotterOptions::default()).replace(';', ";\n")
    );
    Ok(())
}

fn report(rows: usize) -> Report {
    let row = |i: usize| Row {
        cells: vec![format!("=Renk; {i}"), "-12,5".into()],
        total: false,
    };
    Report {
        title: "Bu sipariş 755,4 m kumaş ister".into(),
        facts: vec!["Poplin, 146 cm".into()],
        tables: vec![Table {
            title: "Renk renk".into(),
            head: vec!["Renk".into(), "Kumaş, m".into()],
            rows: (0..rows).map(row).collect(),
        }],
    }
}

#[test]
fn a_csv_file_quotes_cells_and_disarms_formulas() {
    let expected = "\u{feff}Renk renk\r\nRenk;Kumaş, m\r\n\"'=Renk; 0\";-12,5\r\n";
    assert_eq!(report_csv(&report(1), ';'), expected);
}

#[test]
fn a_long_report_continues_on_more_pages() -> TestResult {
    assert_eq!(page_count(&report_pdf(&report(5), "tr")?)?, 1);
    assert_eq!(page_count(&report_pdf(&report(80), "tr")?)?, 3);
    Ok(())
}
