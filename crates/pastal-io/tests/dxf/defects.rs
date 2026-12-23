//! One file per defect. Each has to be reported completely and exactly, and
//! must not harm the sound piece in the same file.

use pastal_geom::{CleanError, FlattenError, OutlineError, Point, Um};
use pastal_io::dxf::{
    Answers, DxfError, EntityError, ImportOutcome, RejectReason, Unit, UnitProblem, UnknownLines,
    WarningKind, import_dxf,
};

use pastal_model::LineKind;

use crate::{
    TestResult,
    writer::{Dxf, Pattern},
};

const SOUND: &str = "SAGLAM";
const PIECE: &str = "CEP";

pub enum Expected {
    Report {
        /// How many pieces are usable.
        pieces: usize,
        warnings: Vec<(Option<&'static str>, WarningKind)>,
        rejected: Vec<RejectReason>,
    },
    Question(UnitProblem),
    Error(DxfError),
}

pub struct Defect {
    pub name: &'static str,
    pub bytes: Vec<u8>,
    pub expected: Expected,
}

fn texts() -> Dxf {
    let mut dxf = Dxf::default();
    dxf.text(1, "Piece Name: CEP").text(1, "Quantity: 1");
    dxf
}

fn grain(dxf: &mut Dxf) -> &mut Dxf {
    dxf.line(7, (20.0, 75.0), (150.0, 75.0))
}

/// A complete piece of 200 mm x 150 mm.
fn sound() -> Dxf {
    let mut dxf = texts();
    grain(dxf.rectangle(1, 200.0, 150.0));
    dxf
}

fn with(change: impl FnOnce(&mut Dxf)) -> Dxf {
    let mut dxf = sound();
    change(&mut dxf);
    dxf
}

/// A piece with another cut line.
fn cut(outline: impl FnOnce(&mut Dxf)) -> Dxf {
    let mut dxf = texts();
    outline(&mut dxf);
    grain(&mut dxf);
    dxf
}

fn pattern(piece: &Dxf) -> Pattern {
    let mut sound = Dxf::default();
    sound
        .text(1, "Piece Name: SAGLAM")
        .text(1, "Quantity: 1,1")
        .rectangle(1, 300.0, 100.0)
        .line(7, (20.0, 50.0), (200.0, 50.0));
    let mut pattern = Pattern::new(&["Style Name: DENEME", "Sample Size: M", "Units: METRIC"]);
    pattern.block(SOUND, &sound).block(PIECE, piece);
    pattern
}

fn line_of(text: &str, value: &str) -> u32 {
    let index = text.lines().position(|l| l == value).unwrap_or_default();
    index as u32 + 1
}

fn warns(name: &'static str, pattern: &Pattern, kinds: Vec<WarningKind>) -> Defect {
    Defect {
        name,
        bytes: pattern.write().into_bytes(),
        expected: Expected::Report {
            pieces: 2,
            warnings: kinds.into_iter().map(|k| (Some(PIECE), k)).collect(),
            rejected: vec![],
        },
    }
}

fn warns_about_file(name: &'static str, bytes: Vec<u8>, kind: WarningKind) -> Defect {
    Defect {
        name,
        bytes,
        expected: Expected::Report {
            pieces: 2,
            warnings: vec![(None, kind)],
            rejected: vec![],
        },
    }
}

fn rejects(name: &'static str, piece: &Dxf, reason: RejectReason) -> Defect {
    Defect {
        name,
        bytes: pattern(piece).write().into_bytes(),
        expected: Expected::Report {
            pieces: 1,
            warnings: vec![],
            rejected: vec![reason],
        },
    }
}

fn asks(name: &'static str, pattern: &Pattern, problem: UnitProblem) -> Defect {
    Defect {
        name,
        bytes: pattern.write().into_bytes(),
        expected: Expected::Question(problem),
    }
}

fn fails(name: &'static str, bytes: &[u8], error: DxfError) -> Defect {
    Defect {
        name,
        bytes: bytes.to_vec(),
        expected: Expected::Error(error),
    }
}

/// Every defect with its file.
pub fn defects() -> Vec<Defect> {
    let mut all = outline_defects();
    all.extend(piece_defects());
    all.extend(file_defects());
    all.extend(unit_defects());
    all
}

fn outline_defects() -> Vec<Defect> {
    let open = |gap: f64| {
        cut(|d| {
            d.polyline(
                1,
                false,
                &[
                    (0.0, 0.0, 0.0),
                    (200.0, 0.0, 0.0),
                    (200.0, 150.0, 0.0),
                    (0.0, 150.0, 0.0),
                    (0.0, gap, 0.0),
                ],
            );
        })
    };
    let bad_number = cut(|d| {
        d.line(1, (0.0, 0.0), (200.0, 0.0))
            .raw("  0\nLINE\n  8\n1\n 10\n2OO.0\n 20\n0\n 11\n0\n 21\n150\n");
    });
    let bad_line = line_of(&pattern(&bad_number).write(), "2OO.0");
    let tilted = cut(|d| {
        d.raw("  0\nCIRCLE\n  8\n1\n 10\n0\n 20\n0\n 40\n77.7\n210\n1\n220\n0\n230\n0\n");
    });
    let tilted_line = line_of(&pattern(&tilted).write(), "CIRCLE");
    let spline = cut(|d| {
        d.raw(
            "  0\nSPLINE\n  8\n1\n 70\n8\n 71\n3\n 40\n0\n 40\n1\n 10\n0\n 20\n0\n 10\n9\n 20\n9\n",
        );
    });
    let spline_line = line_of(&pattern(&spline).write(), "SPLINE");
    vec![
        rejects(
            "open-contour",
            &open(10.0),
            RejectReason::Outline(CleanError::Open {
                at: Point::from_mm(0, 10),
                gap: Um::from_mm(10),
            }),
        ),
        warns(
            "small-gap",
            &pattern(&open(0.3)),
            vec![WarningKind::GapClosed {
                at: Point::new(0, 300),
                gap: Um(300),
            }],
        ),
        rejects(
            "crossing-contour",
            &cut(|d| {
                let corners = [(0.0, 0.0), (200.0, 150.0), (200.0, 0.0), (0.0, 150.0)];
                d.polyline(1, true, &corners.map(|(x, y)| (x, y, 0.0)));
            }),
            RejectReason::Outline(CleanError::Outline(OutlineError::SelfIntersection {
                near: Point::from_mm(0, 0),
            })),
        ),
        rejects(
            "second-contour",
            &with(|d| {
                d.rectangle(1, 50.0, 50.0);
            }),
            RejectReason::Outline(CleanError::ExtraPaths { count: 1 }),
        ),
        rejects("no-contour", &cut(|_| {}), RejectReason::NoOutline),
        warns(
            "repeated-point",
            &pattern(&cut(|d| {
                let corners = [(0.0, 0.0), (200.0, 0.0), (200.0, 0.0), (200.0, 150.0)];
                d.polyline(1, true, &corners.map(|(x, y)| (x, y, 0.0)));
            })),
            vec![WarningKind::RepeatedPoints(1)],
        ),
        rejects(
            "bad-number-in-contour",
            &bad_number,
            RejectReason::DamagedOutline {
                line: bad_line - 4,
                reason: EntityError::BadNumber { line: bad_line },
            },
        ),
        rejects(
            "tilted-contour",
            &tilted,
            RejectReason::DamagedOutline {
                line: tilted_line,
                reason: EntityError::NotFlat,
            },
        ),
        rejects(
            "bad-spline",
            &spline,
            RejectReason::DamagedOutline {
                line: spline_line,
                reason: EntityError::Curve(FlattenError::BadSpline),
            },
        ),
        rejects(
            "mirror-line-inside",
            &with(|d| {
                d.line(6, (0.0, 75.0), (200.0, 75.0));
            }),
            RejectReason::MirrorLine,
        ),
        rejects(
            "nested-block",
            &with(|d| {
                d.insert(SOUND, 1.0);
            }),
            RejectReason::NestedBlock,
        ),
    ]
}

fn piece_defects() -> Vec<Defect> {
    let layer = |layer: &str, count| WarningKind::UnknownLayer {
        layer: layer.to_owned(),
        count,
    };
    let skipped = |entity: &str, reason| WarningKind::ElementSkipped {
        entity: entity.to_owned(),
        layer: "8".to_owned(),
        reason,
    };
    let bad_number = pattern(&with(|d| {
        d.raw("  0\nLINE\n  8\n8\n 10\n1,5\n 20\n0\n 11\n9\n 21\n9\n");
    }));
    let bad_line = line_of(&bad_number.write(), "1,5");
    let mut untitled = Dxf::default();
    grain(untitled.rectangle(1, 200.0, 150.0));
    let mut no_texts = pattern(&untitled);
    no_texts.style.remove(1);
    let mut bad_quantity = Dxf::default();
    bad_quantity
        .text(1, "Piece Name: CEP")
        .text(1, "Quantity: iki")
        .rectangle(1, 200.0, 150.0);
    grain(&mut bad_quantity);
    let mut twice = pattern(&sound());
    twice.block("CEP-2", &sound());
    let mut no_grain = texts();
    no_grain.rectangle(1, 200.0, 150.0);
    vec![
        warns(
            "no-grain-line",
            &pattern(&no_grain),
            vec![WarningKind::MissingGrain],
        ),
        warns(
            "two-grain-lines",
            &pattern(&with(|d| {
                grain(d);
            })),
            vec![WarningKind::SeveralGrainLines(2)],
        ),
        warns(
            "unknown-layers",
            &pattern(&with(|d| {
                d.line(42, (0.0, 0.0), (1.0, 1.0))
                    .line(42, (0.0, 0.0), (2.0, 1.0))
                    .text("KALEM", "?");
            })),
            vec![layer("42", 2), layer("KALEM", 1)],
        ),
        warns(
            "bad-number-in-mark",
            &bad_number,
            vec![skipped("LINE", EntityError::BadNumber { line: bad_line })],
        ),
        warns(
            "unsupported-element",
            &pattern(&with(|d| {
                d.raw("  0\nHATCH\n  8\n8\n 10\n0\n 20\n0\n");
            })),
            vec![skipped("HATCH", EntityError::Unsupported)],
        ),
        warns(
            "missing-value",
            &pattern(&with(|d| {
                d.raw("  0\nPOINT\n  8\n8\n 10\n5\n");
            })),
            vec![skipped("POINT", EntityError::MissingValue { code: 20 })],
        ),
        warns(
            "point-without-meaning",
            &pattern(&with(|d| {
                d.point(8, (10.0, 10.0));
            })),
            vec![WarningKind::Meaningless {
                entity: "POINT".to_owned(),
                layer: "8".to_owned(),
            }],
        ),
        warns(
            "notch-off-contour",
            &pattern(&with(|d| {
                d.notch((100.0, 40.0), 6.0, 90.0);
            })),
            vec![WarningKind::NotchOffOutline {
                at: Point::from_mm(100, 40),
                distance: Um::from_mm(40),
            }],
        ),
        Defect {
            name: "no-texts",
            bytes: no_texts.write().into_bytes(),
            expected: Expected::Report {
                pieces: 2,
                warnings: vec![
                    (Some(SOUND), WarningKind::MissingSize),
                    (Some(PIECE), WarningKind::MissingName),
                    (Some(PIECE), WarningKind::MissingSize),
                    (Some(PIECE), WarningKind::MissingQuantity),
                ],
                rejected: vec![],
            },
        },
        warns(
            "bad-quantity",
            &pattern(&bad_quantity),
            vec![WarningKind::BadQuantity("iki".to_owned())],
        ),
        warns(
            "contradicting-text",
            &pattern(&with(|d| {
                d.text(1, "Quantity: 4");
            })),
            vec![WarningKind::RepeatedText {
                key: "Quantity",
                ignored: "4".to_owned(),
            }],
        ),
        Defect {
            name: "duplicate-piece",
            bytes: twice.write().into_bytes(),
            expected: Expected::Report {
                pieces: 3,
                warnings: vec![(Some("CEP-2"), WarningKind::DuplicatePiece)],
                rejected: vec![],
            },
        },
    ]
}

fn file_defects() -> Vec<Defect> {
    let changed = |change: fn(&mut Pattern)| {
        let mut pattern = pattern(&sound());
        change(&mut pattern);
        pattern.write().into_bytes()
    };
    let turkish = |header: &str| {
        let mut pattern = pattern(&with(|d| {
            d.text(15, "ÖN ŞERİT");
        }));
        pattern.header.raw(header);
        let text = pattern.write();
        encoding_rs::WINDOWS_1254.encode(&text).0.into_owned()
    };
    let mut cut_off = pattern(&sound());
    cut_off.header.tag(9, "$INSUNITS").tag(70, 4);
    let mut cut_off = cut_off.write();
    let end = cut_off.find("Quantity: 1\n").unwrap_or_default();
    cut_off.truncate(end + 200);
    vec![
        Defect {
            name: "cut-off-file",
            bytes: cut_off.into_bytes(),
            expected: Expected::Report {
                pieces: 1,
                // The size is stated at the end of the file.
                warnings: vec![
                    (None, WarningKind::Truncated),
                    (Some(SOUND), WarningKind::MissingSize),
                ],
                rejected: vec![RejectReason::Incomplete],
            },
        },
        warns_about_file(
            "outside-pieces",
            changed(|p| {
                p.outside.rectangle(8, 10.0, 10.0);
            }),
            WarningKind::OutsidePieces {
                layer: "8".to_owned(),
                count: 1,
            },
        ),
        warns_about_file(
            "scaled-placement",
            changed(|p| {
                p.outside.insert(PIECE, 2.0);
            }),
            WarningKind::ScaledPlacement,
        ),
        warns_about_file(
            "missing-block",
            changed(|p| {
                p.outside.insert("YOK", 1.0);
            }),
            WarningKind::MissingBlock("YOK".to_owned()),
        ),
        warns_about_file(
            "grade-rule-table",
            changed(|p| p.style.push("Grade Rule Table: GOMLEK.RUL".to_owned())),
            WarningKind::GradingNotApplied("GOMLEK.RUL".to_owned()),
        ),
        warns_about_file(
            "unknown-section",
            changed(|p| {
                p.header.tag(0, "ENDSEC").tag(0, "SECTION").tag(2, "NOTLAR");
            }),
            WarningKind::UnknownSection("NOTLAR".to_owned()),
        ),
        warns_about_file("no-code-page", turkish(""), WarningKind::AssumedCodePage),
        warns_about_file(
            "unknown-code-page",
            turkish("  9\n$DWGCODEPAGE\n  3\nANSI_9999\n"),
            WarningKind::UnknownCodePage("ANSI_9999".to_owned()),
        ),
        fails(
            "binary",
            b"AutoCAD Binary DXF\r\n\x1a\0\0\0",
            DxfError::Binary,
        ),
        fails("renamed-dwg", b"AC1027\0\0\0\0\0", DxfError::Dwg),
        fails("not-a-dxf", b"%PDF-1.7\n1 0 obj\n", DxfError::NotDxf),
        fails(
            "bad-group-code",
            b"  0\nSECTION\n  2\nBLOCKS\nBLOCK\n  0\n",
            DxfError::BadGroupCode { line: 5 },
        ),
    ]
}

fn unit_defects() -> Vec<Defect> {
    let mut missing = pattern(&sound());
    missing.style.pop();
    let mut contradiction = pattern(&sound());
    contradiction.header.tag(9, "$INSUNITS").tag(70, 1);
    let mut tiny = Dxf::default();
    grain(tiny.rectangle(1, 4.0, 3.0));
    let mut implausible = Pattern::new(&["Sample Size: M", "Units: METRIC"]);
    implausible.block(PIECE, &tiny);
    vec![
        asks("no-unit", &missing, UnitProblem::Missing),
        asks(
            "contradicting-units",
            &contradiction,
            UnitProblem::Contradiction {
                text: Unit::Millimetre,
                header: Unit::Inch,
            },
        ),
        asks(
            "implausible-unit",
            &implausible,
            UnitProblem::Implausible {
                stated: Unit::Millimetre,
            },
        ),
    ]
}

#[test]
fn every_defect_is_reported() -> TestResult {
    let mut failures = Vec::new();
    for defect in defects() {
        let outcome = import_dxf(&defect.bytes, &Answers::default());
        let lines = defect.bytes.split(|b| *b == b'\n').count() as u32;
        let good = match (&outcome, &defect.expected) {
            (Err(error), Expected::Error(expected)) => error == expected,
            (Ok(ImportOutcome::UnitNeeded(question)), Expected::Question(problem)) => {
                question.problem == *problem && question.choices.len() == 3
            }
            (
                Ok(ImportOutcome::Done(report)),
                Expected::Report {
                    pieces,
                    warnings,
                    rejected,
                },
            ) => {
                let found: Vec<_> = report
                    .warnings
                    .iter()
                    .map(|w| (w.block.as_deref(), w.kind.clone()))
                    .collect();
                let reasons: Vec<_> = report.rejected.iter().map(|r| r.reason.clone()).collect();
                report.pieces.len() == *pieces
                    && found == *warnings
                    && reasons == *rejected
                    && report.rejected.iter().all(|r| r.block == PIECE)
                    && report
                        .warnings
                        .iter()
                        .map(|w| w.line)
                        .chain(report.rejected.iter().map(|r| r.line))
                        .all(|line| (1..=lines).contains(&line))
                    && report.pieces.iter().any(|p| p.name == SOUND)
            }
            _ => false,
        };
        if !good {
            failures.push(format!("{}: {outcome:#?}", defect.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[test]
fn the_answer_to_the_unit_question_is_used() -> TestResult {
    for defect in unit_defects() {
        let report = crate::import(&defect.bytes, Some(Unit::Centimetre))?;
        let sizes: Vec<_> = report
            .pieces
            .iter()
            .map(|p| p.outline.bounds().length())
            .collect();
        let expected: &[i32] = if defect.name == "implausible-unit" {
            &[40]
        } else {
            &[3_000, 2_000]
        };
        let expected: Vec<_> = expected.iter().map(|mm| Um::from_mm(*mm)).collect();
        assert_eq!(sizes, expected, "{}", defect.name);
    }
    Ok(())
}

#[test]
fn a_piece_with_too_many_parts_is_refused() -> TestResult {
    let piece = with(|d| {
        for i in 0..5_001 {
            d.point(9, (f64::from(i) * 0.01, 5.0));
        }
    });
    let report = crate::import(pattern(&piece).write().as_bytes(), None)?;
    assert_eq!(report.pieces.len(), 1);
    assert_eq!(report.rejected.len(), 1);
    assert_eq!(
        report.rejected.first().map(|r| &r.reason),
        Some(&RejectReason::TooComplex)
    );
    Ok(())
}

#[test]
fn unknown_layers_are_used_as_the_user_decided() -> TestResult {
    let bytes = pattern(&with(|d| {
        d.line(42, (10.0, 10.0), (50.0, 10.0))
            .line("KALEM", (10.0, 20.0), (50.0, 20.0));
    }))
    .write();
    let answers = Answers {
        layers: [
            ("42".to_owned(), UnknownLines::Cutouts),
            ("KALEM".to_owned(), UnknownLines::Marks),
        ]
        .into(),
        ..Answers::default()
    };
    let report = crate::read(bytes.as_bytes(), &answers)?;
    assert_eq!(report.warnings, vec![]);
    assert_eq!(report.blocks, [SOUND, PIECE]);
    let lines = report.pieces[1].lines.iter();
    let kinds: Vec<_> = lines.map(|line| line.kind).collect();
    assert_eq!(kinds, [LineKind::Cutout, LineKind::Internal]);
    Ok(())
}
