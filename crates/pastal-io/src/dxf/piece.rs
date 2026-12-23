//! Builds one piece from the elements of a block.

use std::{collections::BTreeMap, f64::consts::FRAC_PI_2};

use pastal_geom::{CleanOptions, Outline, Point, RawPath, RawPoint, Rotation, Um, clean};
use pastal_model::{
    DrillHole, Grain, InnerLine, LineKind, Notch, NotchKind, PatternPiece, Quantity,
};

use super::{
    EntityError, MAX_OUTLINE_POINTS, MAX_PARTS, MAX_POINTS, RejectReason, Rejected, UnknownLines,
    Warning, WarningKind,
    document::{RawBlock, RawEntity},
    entity::{Shape, shape},
};

/// Layer of the cut line and of the texts with a fixed meaning.
pub(super) const OUTLINE: u32 = 1;
const MIRROR: u32 = 6;
const GRAIN: u32 = 7;
const MARKS: u32 = 8;
const CUTOUTS: u32 = 11;

/// Largest distance of a notch from the cut line, and of a mirror line from
/// the corners that it connects.
const ON_LINE: Um = Um(500);
/// Distance under which two marks are the same.
const SAME_PLACE: Um = Um(50);
const MAX_COPIES: u32 = 1_000;

/// Values that apply to the whole file.
pub(super) struct Context<'a> {
    /// Millimetres per file unit.
    pub scale: f64,
    layers: &'a BTreeMap<String, UnknownLines>,
    pub sample_size: Option<&'a str>,
    /// Points that the file may still use.
    pub points_left: usize,
}

impl<'a> Context<'a> {
    pub fn new(scale: f64, layers: &'a BTreeMap<String, UnknownLines>) -> Self {
        Self {
            scale,
            layers,
            sample_size: None,
            points_left: MAX_POINTS,
        }
    }
}

struct Part<'a> {
    layer: u32,
    kind: &'a str,
    layer_name: &'a str,
    line: u32,
    shape: Shape,
}

type Reject = (u32, RejectReason);

pub(super) fn layer_number(name: &str) -> Option<u32> {
    name.parse().ok()
}

/// Reads a block. Remarks are added to `warnings`, also if it is rejected.
pub(super) fn build(
    block: &RawBlock<'_>,
    context: &mut Context<'_>,
    warnings: &mut Vec<Warning>,
) -> Result<PatternPiece, Rejected> {
    let mut remarks = Remarks {
        block: block.name,
        warnings,
    };
    assemble(block, context, &mut remarks).map_err(|(line, reason)| Rejected {
        block: block.name.to_owned(),
        line,
        reason,
    })
}

struct Remarks<'a> {
    block: &'a str,
    warnings: &'a mut Vec<Warning>,
}

impl Remarks<'_> {
    fn add(&mut self, line: u32, kind: WarningKind) {
        self.warnings.push(Warning {
            block: Some(self.block.to_owned()),
            line,
            kind,
        });
    }

    fn meaningless(&mut self, part: &Part<'_>) {
        self.add(
            part.line,
            WarningKind::Meaningless {
                entity: part.kind.to_owned(),
                layer: part.layer_name.to_owned(),
            },
        );
    }
}

fn assemble(
    block: &RawBlock<'_>,
    context: &mut Context<'_>,
    remarks: &mut Remarks<'_>,
) -> Result<PatternPiece, Reject> {
    if !block.complete {
        return Err((block.line, RejectReason::Incomplete));
    }
    let parts = read_parts(&block.entities, block.line, context, remarks)?;
    let texts = Texts::read(&parts, remarks);

    let (turn, grain) = grain(&parts, block.line, remarks);
    let place = |p: RawPoint| -> Option<Point> {
        let p = turn.apply(p);
        Some(Point {
            x: Um::from_mm_f64(p.x).ok()?,
            y: Um::from_mm_f64(p.y).ok()?,
        })
    };

    let mut outline = cut_line(&parts, turn, block.line, remarks)?;
    let mut marks = Marks::read(&parts, turn, place, remarks);
    for (line, notch) in &marks.notches {
        let distance = outline.distance_to_edge(notch.at);
        // The base point of a T notch is its inner end.
        if notch.kind != NotchKind::T && distance > ON_LINE {
            remarks.add(
                *line,
                WarningKind::NotchOffOutline {
                    at: notch.at,
                    distance,
                },
            );
        }
    }

    let mut mirrors = parts.iter().filter(|p| p.layer == MIRROR);
    if let Some(mirror) = mirrors.find(|p| !matches!(p.shape, Shape::Text { .. })) {
        let reject = || (mirror.line, RejectReason::MirrorLine);
        let axis = match &mirror.shape {
            Shape::Path(path) => ends(path)
                .and_then(|(a, b)| Some((place(a)?, place(b)?)))
                .ok_or_else(reject)?,
            _ => return Err(reject()),
        };
        let unfolded = unfold(&outline, axis).ok_or_else(reject)?;
        if mirrors.any(|p| !matches!(p.shape, Shape::Text { .. })) {
            return Err(reject());
        }
        outline = unfolded.outline;
        marks.unfold(unfolded.axis, &fixed_places(&parts, place));
        remarks.add(mirror.line, WarningKind::Unfolded);
    }

    let line = block.line;
    let name = texts.name.unwrap_or_else(|| {
        remarks.add(line, WarningKind::MissingName);
        block.name.to_owned()
    });
    let size = texts
        .size
        .or_else(|| context.sample_size.map(str::to_owned));
    if size.is_none() {
        remarks.add(line, WarningKind::MissingSize);
    }
    Ok(PatternPiece {
        name,
        size,
        material: texts.material,
        quantity: quantity(texts.quantity.as_deref(), line, remarks),
        outline,
        grain,
        notches: marks.notches.into_iter().map(|(_, n)| n).collect(),
        drill_holes: marks.drill_holes,
        lines: marks.lines,
        stripe_points: marks.stripe_points,
        plaid_points: marks.plaid_points,
        notes: texts.notes,
    })
}

fn read_parts<'a>(
    entities: &[RawEntity<'a>],
    block_line: u32,
    context: &mut Context<'_>,
    remarks: &mut Remarks<'_>,
) -> Result<Vec<Part<'a>>, Reject> {
    let mut unknown: BTreeMap<&str, (usize, u32)> = BTreeMap::new();
    let mut parts = Vec::new();
    for entity in entities {
        if entity.kind == "INSERT" {
            return Err((entity.line, RejectReason::NestedBlock));
        }
        let layer = match layer_number(entity.layer()) {
            // Turn and curve points, grading references and the copies for
            // quality checks repeat what the other layers say.
            Some(2 | 3 | 5 | 84..=87) => continue,
            Some(layer @ (1 | 4 | 6..=11 | 13..=15 | 80..=83)) => layer,
            _ => match context.layers.get(entity.layer()) {
                Some(UnknownLines::Marks) => MARKS,
                Some(UnknownLines::Cutouts) => CUTOUTS,
                None => {
                    unknown.entry(entity.layer()).or_insert((0, entity.line)).0 += 1;
                    continue;
                }
            },
        };
        let shape = match shape(entity, context.scale) {
            Ok(shape) => shape,
            Err(reason) => {
                let text = matches!(entity.kind, "TEXT" | "MTEXT");
                if layer == OUTLINE && !text && reason != EntityError::Unsupported {
                    let line = entity.line;
                    return Err((line, RejectReason::DamagedOutline { line, reason }));
                }
                remarks.add(
                    entity.line,
                    WarningKind::ElementSkipped {
                        entity: entity.kind.to_owned(),
                        layer: entity.layer().to_owned(),
                        reason,
                    },
                );
                continue;
            }
        };
        let used = match &shape {
            Shape::Path(path) | Shape::Circle { path, .. } => path.points.len(),
            _ => 1,
        };
        context.points_left = context.points_left.saturating_sub(used);
        if context.points_left == 0 || parts.len() >= MAX_PARTS {
            return Err((block_line, RejectReason::TooComplex));
        }
        parts.push(Part {
            layer,
            kind: entity.kind,
            layer_name: entity.layer(),
            line: entity.line,
            shape,
        });
    }
    for (layer, (count, line)) in unknown {
        remarks.add(
            line,
            WarningKind::UnknownLayer {
                layer: layer.to_owned(),
                count,
            },
        );
    }
    Ok(parts)
}

/// A turn that lays the grain line along x.
#[derive(Clone, Copy)]
struct Turn {
    sin: f64,
    cos: f64,
    /// Degrees.
    angle: f64,
}

impl Turn {
    const NONE: Self = Self {
        sin: 0.0,
        cos: 1.0,
        angle: 0.0,
    };

    /// The smallest turn that brings the direction onto the x axis. It never
    /// turns a piece upside down, so that all pieces of a style keep their
    /// common direction.
    fn undoing(dx: f64, dy: f64) -> Self {
        let mut angle = dy.atan2(dx);
        if angle > FRAC_PI_2 {
            angle -= std::f64::consts::PI;
        } else if angle <= -FRAC_PI_2 {
            angle += std::f64::consts::PI;
        }
        if angle == 0.0 {
            return Self::NONE;
        }
        // Exact for the common case of a vertical grain line.
        let (sin, cos) = if dx == 0.0 {
            (-1.0, 0.0)
        } else {
            (-angle).sin_cos()
        };
        Self {
            sin,
            cos,
            angle: -angle.to_degrees(),
        }
    }

    fn apply(self, p: RawPoint) -> RawPoint {
        RawPoint {
            x: p.x * self.cos - p.y * self.sin,
            y: p.x * self.sin + p.y * self.cos,
        }
    }

    fn direction(self, degrees: f64) -> Rotation {
        Rotation::from_millidegrees(
            ((degrees + self.angle).rem_euclid(360.0) * 1_000.0).round() as i32
        )
    }
}

fn ends(path: &RawPath) -> Option<(RawPoint, RawPoint)> {
    let (first, last) = (*path.points.first()?, *path.points.last()?);
    (first != last).then_some((first, last))
}

fn grain(parts: &[Part<'_>], block_line: u32, remarks: &mut Remarks<'_>) -> (Turn, Grain) {
    let mut found: Option<(u32, Turn)> = None;
    let mut count = 0;
    for part in parts.iter().filter(|p| p.layer == GRAIN) {
        match &part.shape {
            Shape::Path(path) if ends(path).is_some() => {
                count += 1;
                if let (None, Some((a, b))) = (found, ends(path)) {
                    found = Some((part.line, Turn::undoing(b.x - a.x, b.y - a.y)));
                }
            }
            Shape::Text { .. } => {}
            _ => remarks.meaningless(part),
        }
    }
    let Some((line, turn)) = found else {
        remarks.add(block_line, WarningKind::MissingGrain);
        return (Turn::NONE, Grain::Assumed);
    };
    if count > 1 {
        remarks.add(line, WarningKind::SeveralGrainLines(count));
    }
    (turn, Grain::Drawn)
}

fn cut_line(
    parts: &[Part<'_>],
    turn: Turn,
    block_line: u32,
    remarks: &mut Remarks<'_>,
) -> Result<Outline, Reject> {
    let mut paths = Vec::new();
    let mut line = None;
    let mut points = 0;
    for part in parts.iter().filter(|p| p.layer == OUTLINE) {
        match &part.shape {
            Shape::Path(path) | Shape::Circle { path, .. } => {
                line = line.or(Some(part.line));
                points += path.points.len();
                if points > MAX_OUTLINE_POINTS {
                    return Err((part.line, RejectReason::TooComplex));
                }
                paths.push(RawPath {
                    points: path.points.iter().map(|p| turn.apply(*p)).collect(),
                    closed: path.closed,
                });
            }
            Shape::Text { .. } => {}
            Shape::Point { .. } => remarks.meaningless(part),
        }
    }
    let Some(line) = line else {
        return Err((block_line, RejectReason::NoOutline));
    };
    let cleaned = clean(&paths, CleanOptions::default())
        .map_err(|reason| (line, RejectReason::Outline(reason)))?;
    for (at, gap) in cleaned.report.joined_gaps {
        remarks.add(line, WarningKind::GapClosed { at, gap });
    }
    if cleaned.report.removed_duplicates > 0 {
        remarks.add(
            line,
            WarningKind::RepeatedPoints(cleaned.report.removed_duplicates),
        );
    }
    Ok(cleaned.outline)
}

#[derive(Default)]
struct Texts {
    name: Option<String>,
    size: Option<String>,
    material: Option<String>,
    quantity: Option<String>,
    notes: Vec<String>,
}

/// Splits `Key: value`. The key is returned in lower case.
pub(super) fn key_value(line: &str) -> Option<(String, &str)> {
    let (key, value) = line.split_once(':')?;
    Some((key.trim().to_lowercase(), value.trim()))
}

/// Stores a value unless one is there already.
pub(super) fn set(slot: &mut Option<String>, value: &str) -> Result<(), String> {
    match slot {
        _ if value.is_empty() => Ok(()),
        Some(old) if old == value => Ok(()),
        Some(_) => Err(value.to_owned()),
        None => {
            *slot = Some(value.to_owned());
            Ok(())
        }
    }
}

impl Texts {
    fn read(parts: &[Part<'_>], remarks: &mut Remarks<'_>) -> Self {
        let mut texts = Self::default();
        for part in parts {
            let Shape::Text { lines, .. } = &part.shape else {
                continue;
            };
            for line in lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
                let known = key_value(line).filter(|_| part.layer == OUTLINE);
                let (slot, key, value) = match &known {
                    Some((key, value)) => match key.as_str() {
                        "piece name" | "piece" => (&mut texts.name, "Piece Name", *value),
                        "size" => (&mut texts.size, "Size", *value),
                        "material" | "fabric" => (&mut texts.material, "Material", *value),
                        "quantity" => (&mut texts.quantity, "Quantity", *value),
                        _ => {
                            texts.notes.push(line.to_owned());
                            continue;
                        }
                    },
                    None => {
                        if line != NOT_MIRRORED {
                            texts.notes.push(line.to_owned());
                        }
                        continue;
                    }
                };
                if let Err(ignored) = set(slot, value) {
                    remarks.add(part.line, WarningKind::RepeatedText { key, ignored });
                }
            }
        }
        texts
    }
}

/// `right,left` or a single number.
fn quantity(text: Option<&str>, line: u32, remarks: &mut Remarks<'_>) -> Quantity {
    let one = Quantity {
        as_drawn: 1,
        mirrored: 0,
    };
    let Some(text) = text else {
        remarks.add(line, WarningKind::MissingQuantity);
        return one;
    };
    let numbers: Option<Vec<u32>> = text
        .split(',')
        .map(|n| n.trim().parse().ok().filter(|n| *n <= MAX_COPIES))
        .collect();
    let quantity = match numbers.as_deref() {
        Some([n]) => Some((*n, 0)),
        Some([right, left]) => Some((*right, *left)),
        _ => None,
    };
    match quantity {
        Some((as_drawn, mirrored)) if as_drawn + mirrored > 0 => Quantity { as_drawn, mirrored },
        _ => {
            remarks.add(line, WarningKind::BadQuantity(text.to_owned()));
            one
        }
    }
}

/// Text next to an element that a mirror line does not repeat.
const NOT_MIRRORED: &str = "NM";

fn fixed_places(
    parts: &[Part<'_>],
    place: impl Fn(RawPoint) -> Option<Point>,
) -> Vec<(u32, Point)> {
    parts
        .iter()
        .filter_map(|part| match &part.shape {
            Shape::Text { at, lines } if lines.iter().any(|l| l.trim() == NOT_MIRRORED) => {
                Some((part.layer, place(*at)?))
            }
            _ => None,
        })
        .collect()
}

#[derive(Default)]
struct Marks {
    /// With their line numbers in the file.
    notches: Vec<(u32, Notch)>,
    drill_holes: Vec<DrillHole>,
    lines: Vec<InnerLine>,
    stripe_points: Vec<Point>,
    plaid_points: Vec<Point>,
}

impl Marks {
    fn read(
        parts: &[Part<'_>],
        turn: Turn,
        place: impl Fn(RawPoint) -> Option<Point>,
        remarks: &mut Remarks<'_>,
    ) -> Self {
        let mut marks = Self::default();
        for part in parts {
            if !marks.add(part, turn, &place, remarks) {
                remarks.add(
                    part.line,
                    WarningKind::ElementSkipped {
                        entity: part.kind.to_owned(),
                        layer: part.layer_name.to_owned(),
                        reason: EntityError::BadNumber { line: part.line },
                    },
                );
            }
        }
        marks
    }

    /// Returns `false` if a coordinate is out of range.
    fn add(
        &mut self,
        part: &Part<'_>,
        turn: Turn,
        place: &impl Fn(RawPoint) -> Option<Point>,
        remarks: &mut Remarks<'_>,
    ) -> bool {
        let line_kind = match part.layer {
            MARKS => Some(LineKind::Internal),
            9 => Some(LineKind::Stripe),
            10 => Some(LineKind::Plaid),
            CUTOUTS => Some(LineKind::Cutout),
            14 => Some(LineKind::Sew),
            _ => None,
        };
        let notch_kind = match part.layer {
            4 => Some(NotchKind::SlitOrV),
            80 => Some(NotchKind::T),
            81 => Some(NotchKind::Castle),
            82 => Some(NotchKind::Check),
            83 => Some(NotchKind::U),
            _ => None,
        };
        let length = |mm: f64| Um::from_mm_f64(mm).ok();
        match (&part.shape, part.layer) {
            // Read elsewhere.
            (_, OUTLINE | MIRROR | GRAIN) | (Shape::Text { .. }, _) => Some(()),
            (Shape::Point { at, .. }, 9) => place(*at).map(|p| self.stripe_points.push(p)),
            (Shape::Point { at, .. }, 10) => place(*at).map(|p| self.plaid_points.push(p)),
            (Shape::Point { at, depth, .. }, 13) => place(*at)
                .zip(length(*depth))
                .map(|(at, diameter)| self.drill_holes.push(DrillHole { at, diameter })),
            (
                Shape::Circle {
                    center, diameter, ..
                },
                13,
            ) => place(*center)
                .zip(length(*diameter))
                .map(|(at, diameter)| self.drill_holes.push(DrillHole { at, diameter })),
            (Shape::Path(path) | Shape::Circle { path, .. }, _) if line_kind.is_some() => {
                let points: Option<Vec<Point>> = path.points.iter().map(|p| place(*p)).collect();
                points.zip(line_kind).map(|(points, kind)| {
                    self.lines.push(InnerLine {
                        kind,
                        points,
                        closed: path.closed,
                    });
                })
            }
            (
                Shape::Point {
                    at,
                    depth,
                    width,
                    angle,
                },
                _,
            ) if notch_kind.is_some() => (|| {
                let notch = Notch {
                    kind: notch_kind?,
                    at: place(*at)?,
                    direction: angle.map(|a| turn.direction(a)),
                    depth: length(*depth)?,
                    width: length(*width)?,
                };
                self.notches.push((part.line, notch));
                Some(())
            })(),
            // Some programs draw a slit as a line from the edge inwards.
            (Shape::Path(path), 4) if path.points.len() == 2 && ends(path).is_some() => (|| {
                let (a, b) = ends(path)?;
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let notch = Notch {
                    kind: NotchKind::SlitOrV,
                    at: place(a)?,
                    direction: Some(turn.direction(dy.atan2(dx).to_degrees())),
                    depth: length(dx.hypot(dy))?,
                    width: Um::ZERO,
                };
                self.notches.push((part.line, notch));
                Some(())
            })(
            ),
            _ => {
                remarks.meaningless(part);
                Some(())
            }
        }
        .is_some()
    }

    /// Repeats the marks on the other side of the mirror line.
    fn unfold(&mut self, axis: Axis, fixed: &[(u32, Point)]) {
        let stays = |layers: &[u32], at: Point| {
            fixed
                .iter()
                .any(|(layer, p)| layers.contains(layer) && near(*p, at, SAME_PLACE))
        };
        let mirrored = |layers: &[u32], at: Point| -> Option<Point> {
            let other = axis.reflect(at);
            (!stays(layers, at) && !near(other, at, SAME_PLACE)).then_some(other)
        };
        let notches: Vec<_> = self
            .notches
            .iter()
            .filter_map(|(line, notch)| {
                let at = mirrored(&[4, 80, 81, 82, 83], notch.at)?;
                let direction = notch.direction.map(|d| axis.reflect_direction(d));
                Some((
                    *line,
                    Notch {
                        at,
                        direction,
                        ..*notch
                    },
                ))
            })
            .collect();
        self.notches.extend(notches);
        let holes: Vec<_> = self
            .drill_holes
            .iter()
            .filter_map(|hole| {
                Some(DrillHole {
                    at: mirrored(&[13], hole.at)?,
                    ..*hole
                })
            })
            .collect();
        self.drill_holes.extend(holes);
        let lines: Vec<_> = self
            .lines
            .iter()
            .filter(|line| {
                let layer = match line.kind {
                    LineKind::Internal => MARKS,
                    LineKind::Cutout => CUTOUTS,
                    LineKind::Sew => 14,
                    LineKind::Stripe | LineKind::Plaid => return false,
                };
                let first = line.points.first().copied().unwrap_or_default();
                let on_axis = line
                    .points
                    .iter()
                    .all(|p| near(axis.reflect(*p), *p, SAME_PLACE));
                !stays(&[layer], first) && !on_axis
            })
            .map(|line| InnerLine {
                points: line.points.iter().map(|p| axis.reflect(*p)).collect(),
                ..line.clone()
            })
            .collect();
        self.lines.extend(lines);
    }
}

fn near(a: Point, b: Point, tolerance: Um) -> bool {
    (a.x - b.x).abs() <= tolerance && (a.y - b.y).abs() <= tolerance
}

/// A mirror line through two different points.
#[derive(Clone, Copy)]
struct Axis {
    a: Point,
    b: Point,
}

impl Axis {
    fn direction(self) -> (f64, f64) {
        (
            (self.b.x - self.a.x).0 as f64,
            (self.b.y - self.a.y).0 as f64,
        )
    }

    fn reflect(self, p: Point) -> Point {
        let (dx, dy) = self.direction();
        let (px, py) = ((p.x - self.a.x).0 as f64, (p.y - self.a.y).0 as f64);
        let t = 2.0 * (px * dx + py * dy) / (dx * dx + dy * dy);
        Point::new(
            self.a.x.0 + (t * dx - px).round() as i64,
            self.a.y.0 + (t * dy - py).round() as i64,
        )
    }

    fn reflect_direction(self, direction: Rotation) -> Rotation {
        let (dx, dy) = self.direction();
        let doubled = (2.0 * dy.atan2(dx).to_degrees()).rem_euclid(360.0) * 1_000.0;
        Rotation::from_millidegrees(
            (doubled.round() as i32 - direction.millidegrees()).rem_euclid(360_000),
        )
    }

    /// Whether the point lies on the line between both ends.
    fn holds(self, p: Point) -> bool {
        let (dx, dy) = self.direction();
        let (px, py) = ((p.x - self.a.x).0 as f64, (p.y - self.a.y).0 as f64);
        let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (px - t * dx).hypot(py - t * dy) <= ON_LINE.0 as f64
    }
}

struct Unfolded {
    outline: Outline,
    axis: Axis,
}

/// Completes a half piece. The mirror line has to run along the cut line from
/// one corner to another.
fn unfold(outline: &Outline, (a, b): (Point, Point)) -> Option<Unfolded> {
    if a == b {
        return None;
    }
    let drawn = Axis { a, b };
    let points = outline.points();
    let on: Vec<bool> = points.iter().map(|p| drawn.holds(*p)).collect();
    let before = on.iter().cycle().skip(on.len() - 1);
    let start = on
        .iter()
        .zip(before)
        .position(|(now, before)| *now && !before)?;
    let ring: Vec<(Point, bool)> = points
        .iter()
        .copied()
        .zip(on)
        .cycle()
        .skip(start)
        .take(points.len())
        .collect();
    let run = ring.iter().take_while(|(_, on)| *on).count();
    if run < 2 || ring.iter().skip(run).any(|(_, on)| *on) {
        return None;
    }
    let (from, to) = (ring.first()?.0, ring.get(run - 1)?.0);
    let reaches = |p: Point| near(p, from, ON_LINE) || near(p, to, ON_LINE);
    if !reaches(a) || !reaches(b) || near(from, to, ON_LINE) {
        return None;
    }
    let axis = Axis { a: from, b: to };
    let half: Vec<Point> = ring.iter().skip(run).map(|(p, _)| *p).collect();
    let mut whole = vec![to];
    whole.extend(&half);
    whole.push(from);
    whole.extend(half.iter().rev().map(|p| axis.reflect(*p)));
    Some(Unfolded {
        outline: Outline::new(whole).ok()?,
        axis,
    })
}
