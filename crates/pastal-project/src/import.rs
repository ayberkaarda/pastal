//! From a pattern file to the pieces of a project.
//!
//! The file is kept and read again whenever a decision changes, so every
//! decision can be taken back.

use std::collections::BTreeMap;

use pastal_geom::validator::{PieceId, StripeTarget};
use pastal_geom::{Outline, OutlineError, Point, Pose, Rotation, Um, validator::StripeRule};
use pastal_io::dxf::{
    Answers, EntityError, ImportOutcome, ImportReport, RejectReason, UnitQuestion, UnknownLines,
    Warning, WarningKind, import_dxf,
};
use pastal_model::{
    Answer, Grain, LayerUse, LeftOut, Note, PatternPiece, PieceRules, ProjectPiece, Question,
    Source, StylePiece, UnknownLayer,
};

use crate::ProjectError;

/// Quality of pieces that must not lie on a flaw.
const NORMAL_QUALITY: u8 = 1;

/// The result of reading a pattern file.
#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    /// The pieces.
    Done(Box<Patterns>),
    /// The unit has to be decided first.
    UnitNeeded(UnitQuestion),
}

/// What a pattern file contains.
#[derive(Debug, Clone, PartialEq)]
pub struct Patterns {
    /// The style in the file.
    pub style: Option<String>,
    /// The file and the decisions about it.
    pub source: Source,
    /// The pieces, with the earlier decisions applied.
    pub pieces: Vec<ProjectPiece>,
    /// What was repaired or assumed.
    pub notes: Vec<Note>,
    /// What could not be used.
    pub left_out: Vec<LeftOut>,
}

/// Reads a pattern file with the decisions in `source`. `earlier` holds the
/// pieces of the last reading, whose decisions are kept.
///
/// # Errors
///
/// Fails if the file cannot be read or has no usable piece.
pub fn read_patterns(
    content: &[u8],
    source: Source,
    earlier: &[ProjectPiece],
) -> Result<Reading, ProjectError> {
    let layers = source.layers.iter().filter_map(|layer| {
        let lines = match layer.decision? {
            LayerUse::Marks => UnknownLines::Marks,
            LayerUse::Cutouts => UnknownLines::Cutouts,
            LayerUse::Ignore => return None,
        };
        Some((layer.name.clone(), lines))
    });
    let answers = Answers {
        unit: source.unit,
        layers: layers.collect(),
    };
    let report = match import_dxf(content, &answers)? {
        ImportOutcome::Done(report) => *report,
        ImportOutcome::UnitNeeded(question) => return Ok(Reading::UnitNeeded(question)),
    };
    if report.pieces.is_empty() {
        return Err(ProjectError::NoPieces);
    }
    let mut source = source;
    collect_layers(&mut source.layers, &report.warnings);

    let main_material = most_common_material(&report.pieces);
    let ids: BTreeMap<&str, usize> = (0..)
        .zip(&report.blocks)
        .map(|(id, block)| (block.as_str(), id))
        .collect();
    let mut open: Vec<Vec<Question>> = vec![Vec::new(); report.pieces.len()];
    let mut notes = Vec::new();
    for warning in &report.warnings {
        let piece = warning.block.as_deref().and_then(|b| ids.get(b)).copied();
        if let (Some(piece), Some(question)) = (piece, question(&warning.kind)) {
            open[piece].push(question);
        } else if !matches!(warning.kind, WarningKind::UnknownLayer { .. }) {
            notes.push(note(warning, piece));
        }
    }
    let ImportReport {
        pieces,
        rejected,
        file,
        ..
    } = report;
    let same_file = earlier.len() == pieces.len();
    let pieces = pieces
        .into_iter()
        .zip(open)
        .enumerate()
        .map(|(id, (pattern, open))| {
            let included = pattern.material == main_material || pattern.material.is_none();
            let mut entry = ProjectPiece {
                piece: StylePiece {
                    rules: default_rules(&pattern),
                    pattern,
                },
                included,
                open,
                answered: Vec::new(),
            };
            if let Some(earlier) = earlier.get(id).filter(|_| same_file) {
                entry.included = earlier.included;
                let matched = earlier.piece.rules.stripe.is_some();
                entry.piece.rules = PieceRules {
                    stripe: matched.then(|| match_rule(&entry.piece.pattern)),
                    ..earlier.piece.rules
                };
                for (question, answer) in &earlier.answered {
                    match apply(&mut entry, *question, *answer) {
                        // The question does not come up any more, for example
                        // because the unit was changed.
                        Ok(()) | Err(ProjectError::Answer) => {}
                        Err(error) => return Err(error),
                    }
                }
            }
            Ok(entry)
        })
        .collect::<Result<Vec<_>, ProjectError>>()?;
    let left_out = rejected
        .into_iter()
        .map(|r| LeftOut {
            block: r.block,
            reason: reject_name(&r.reason).to_owned(),
        })
        .collect();
    Ok(Reading::Done(Box::new(Patterns {
        style: file.style,
        source,
        pieces,
        notes,
        left_out,
    })))
}

/// Keeps the decided layers and adds the ones that are still open.
fn collect_layers(layers: &mut Vec<UnknownLayer>, warnings: &[Warning]) {
    layers.retain(|layer| layer.decision.is_some());
    for layer in layers.iter_mut() {
        if layer.decision == Some(LayerUse::Ignore) {
            layer.elements = 0;
        }
    }
    for warning in warnings {
        if let WarningKind::UnknownLayer { layer, count } = &warning.kind {
            if let Some(known) = layers.iter_mut().find(|l| l.name == *layer) {
                known.elements += count;
            } else {
                layers.push(UnknownLayer {
                    name: layer.clone(),
                    elements: *count,
                    decision: None,
                });
            }
        }
    }
}

fn most_common_material(pieces: &[PatternPiece]) -> Option<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for material in pieces.iter().filter_map(|p| p.material.as_deref()) {
        *counts.entry(material).or_insert(0) += 1;
    }
    let most = counts.values().max()?;
    let (name, _) = counts.iter().find(|(_, count)| *count == most)?;
    Some((*name).to_owned())
}

fn default_rules(pattern: &PatternPiece) -> PieceRules {
    let marked = !pattern.stripe_points.is_empty() || !pattern.plaid_points.is_empty();
    PieceRules {
        any_quarter_turn: false,
        max_tilt: 0,
        stripe: marked.then(|| match_rule(pattern)),
        min_quality: NORMAL_QUALITY,
    }
}

/// Where a piece meets the pattern of the cloth: at its own marks, or else in
/// the middle. All matched pieces of a garment share one phase.
pub(crate) fn match_rule(pattern: &PatternPiece) -> StripeRule {
    let bounds = pattern.outline.bounds();
    let middle = |a: Um, b: Um| Um(a.0.midpoint(b.0));
    let across = pattern.stripe_points.first();
    let along = pattern.plaid_points.first();
    StripeRule {
        reference: Point {
            x: along.map_or(middle(bounds.min.x, bounds.max.x), |p| p.x),
            y: across.map_or(middle(bounds.min.y, bounds.max.y), |p| p.y),
        },
        target: StripeTarget::Shared(0),
    }
}

/// Applies an answer to a piece as it is in the file.
pub(crate) fn apply(
    entry: &mut ProjectPiece,
    question: Question,
    answer: Answer,
) -> Result<(), ProjectError> {
    let fits = matches!(
        (question, answer),
        (_, Answer::LeaveOut)
            | (Question::Grain, Answer::Grain(_))
            | (Question::Gap { .. }, Answer::GapIsRight)
            | (Question::Quantity, Answer::Quantity(_))
    );
    let position = entry.open.iter().position(|open| *open == question);
    let Some(position) = position.filter(|_| fits) else {
        return Err(ProjectError::Answer);
    };
    match answer {
        Answer::Grain(angle) => {
            turn(&mut entry.piece.pattern, angle)?;
            if entry.piece.rules.stripe.is_some() {
                entry.piece.rules.stripe = Some(match_rule(&entry.piece.pattern));
            }
        }
        Answer::Quantity(quantity) => entry.piece.pattern.quantity = quantity,
        Answer::LeaveOut => entry.included = false,
        Answer::GapIsRight => {}
    }
    entry.open.remove(position);
    entry.answered.push((question, answer));
    Ok(())
}

/// Turns a piece so that a grain line with this angle comes to lie along x.
fn turn(pattern: &mut PatternPiece, angle: i32) -> Result<(), OutlineError> {
    let pose = Pose {
        mirrored: false,
        rotation: Rotation::from_millidegrees(-angle),
        position: Point::default(),
    };
    let move_all = |points: &mut Vec<Point>| {
        for p in points {
            *p = pose.apply(*p);
        }
    };
    pattern.outline = turned(&pattern.outline, &pose)?;
    pattern.grain = Grain::Drawn;
    for notch in &mut pattern.notches {
        notch.at = pose.apply(notch.at);
        notch.direction = notch
            .direction
            .map(|d| Rotation::from_millidegrees(d.millidegrees() - angle));
    }
    for hole in &mut pattern.drill_holes {
        hole.at = pose.apply(hole.at);
    }
    for line in &mut pattern.lines {
        move_all(&mut line.points);
    }
    move_all(&mut pattern.stripe_points);
    move_all(&mut pattern.plaid_points);
    Ok(())
}

fn turned(outline: &Outline, pose: &Pose) -> Result<Outline, OutlineError> {
    pose.apply_to(outline)
}

/// The question behind a warning, if only the user can answer it.
fn question(kind: &WarningKind) -> Option<Question> {
    match kind {
        WarningKind::MissingGrain => Some(Question::Grain),
        WarningKind::GapClosed { at, gap } => Some(Question::Gap { at: *at, gap: *gap }),
        WarningKind::MissingQuantity | WarningKind::BadQuantity(_) => Some(Question::Quantity),
        _ => None,
    }
}

fn note(warning: &Warning, piece: Option<usize>) -> Note {
    let mm = |length: Um| format!("{:.2}", length.to_mm());
    let (kind, values): (_, Vec<(&str, String)>) = match &warning.kind {
        WarningKind::Truncated => ("truncated", vec![]),
        WarningKind::UnknownCodePage(name) => ("unknown_code_page", vec![("name", name.clone())]),
        WarningKind::AssumedCodePage => ("assumed_code_page", vec![]),
        WarningKind::UnknownSection(name) => ("unknown_section", vec![("name", name.clone())]),
        WarningKind::GradingNotApplied(name) => {
            ("grading_not_applied", vec![("name", name.clone())])
        }
        WarningKind::OutsidePieces { layer, count } => (
            "outside_pieces",
            vec![("layer", layer.clone()), ("count", count.to_string())],
        ),
        WarningKind::MissingBlock(name) => ("missing_block", vec![("name", name.clone())]),
        WarningKind::ScaledPlacement => ("scaled_placement", vec![]),
        WarningKind::UnknownLayer { layer, count } => (
            "unknown_layer",
            vec![("layer", layer.clone()), ("count", count.to_string())],
        ),
        WarningKind::ElementSkipped {
            entity,
            layer,
            reason,
        } => (
            "element_skipped",
            vec![
                ("entity", entity.clone()),
                ("layer", layer.clone()),
                ("reason", entity_name(reason).to_owned()),
            ],
        ),
        WarningKind::Meaningless { entity, layer } => (
            "meaningless",
            vec![("entity", entity.clone()), ("layer", layer.clone())],
        ),
        WarningKind::MissingName => ("missing_name", vec![]),
        WarningKind::MissingSize => ("missing_size", vec![]),
        WarningKind::MissingQuantity => ("missing_quantity", vec![]),
        WarningKind::BadQuantity(text) => ("bad_quantity", vec![("text", text.clone())]),
        WarningKind::RepeatedText { key, ignored } => (
            "repeated_text",
            vec![("key", (*key).to_owned()), ("ignored", ignored.clone())],
        ),
        WarningKind::DuplicatePiece => ("duplicate_piece", vec![]),
        WarningKind::MissingGrain => ("missing_grain", vec![]),
        WarningKind::SeveralGrainLines(count) => {
            ("several_grain_lines", vec![("count", count.to_string())])
        }
        WarningKind::GapClosed { gap, .. } => ("gap_closed", vec![("gap", mm(*gap))]),
        WarningKind::RepeatedPoints(count) => {
            ("repeated_points", vec![("count", count.to_string())])
        }
        WarningKind::NotchOffOutline { distance, .. } => {
            ("notch_off_outline", vec![("distance", mm(*distance))])
        }
        WarningKind::Unfolded => ("unfolded", vec![]),
    };
    let line = ("line", warning.line.to_string());
    let block = warning.block.clone().map(|block| ("block", block));
    Note {
        piece: piece.and_then(|p| u32::try_from(p).ok()).map(PieceId),
        kind: kind.to_owned(),
        values: values
            .into_iter()
            .chain([line])
            .chain(block)
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    }
}

fn entity_name(reason: &EntityError) -> &'static str {
    match reason {
        EntityError::BadNumber { .. } => "bad_number",
        EntityError::MissingValue { .. } => "missing_value",
        EntityError::Unsupported => "unsupported",
        EntityError::NotFlat => "not_flat",
        EntityError::Curve(_) => "bad_curve",
    }
}

fn reject_name(reason: &RejectReason) -> &'static str {
    use pastal_geom::CleanError;
    match reason {
        RejectReason::Incomplete => "incomplete",
        RejectReason::NoOutline | RejectReason::Outline(CleanError::Empty) => "no_outline",
        RejectReason::DamagedOutline { .. } | RejectReason::Outline(CleanError::Unit(_)) => {
            "damaged_outline"
        }
        RejectReason::Outline(CleanError::Open { .. }) => "open_outline",
        RejectReason::Outline(CleanError::ExtraPaths { .. }) => "extra_lines",
        RejectReason::Outline(CleanError::Outline(_)) => "crossing_outline",
        RejectReason::MirrorLine => "mirror_line",
        RejectReason::NestedBlock => "nested_block",
        RejectReason::TooComplex => "too_complex",
    }
}
