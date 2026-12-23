//! The lines and texts on a printed marker, in millimetres.

use std::collections::BTreeMap;

use pastal_geom::{
    Outline, Point, Pose, Um,
    validator::{MarkerSpec, PieceId, ValidMarker},
};
use pastal_model::{Notch, NotchKind, PatternPiece};

/// Largest and smallest height of a label.
const LABEL: (f64, f64) = (14.0, 3.0);
/// Width of a letter relative to its height, on average.
const LETTER: f64 = 0.6;
/// Diameter of a drill hole whose size is not stated.
const HOLE: f64 = 3.0;
/// Length of the mark for a notch whose cut is not stated.
const ASSUMED_DEPTH: f64 = 4.0;
/// A base point this close to the outline lies on it.
const ON_OUTLINE: Um = Um(500);
/// Rows and columns in which a place for a label is searched.
const GRID: i64 = 24;

/// What a line means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    /// The knife follows it.
    Cut,
    /// A mark inside a piece.
    Mark,
    /// The end and the sides of the cloth.
    Frame,
}

/// A line through several points.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    /// The meaning.
    pub ink: Ink,
    /// `(x, y)` in millimetres.
    pub points: Vec<(f64, f64)>,
    /// Whether the last point is connected to the first one.
    pub closed: bool,
}

impl Stroke {
    /// Smallest and largest coordinates.
    #[must_use]
    pub fn bounds(&self) -> ((f64, f64), (f64, f64)) {
        let mut min = (f64::INFINITY, f64::INFINITY);
        let mut max = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (x, y) in &self.points {
            min = (min.0.min(*x), min.1.min(*y));
            max = (max.0.max(*x), max.1.max(*y));
        }
        (min, max)
    }

    /// The points, with the first one again at the end of a closed line.
    pub fn path(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        let last = self.points.first().filter(|_| self.closed);
        self.points.iter().chain(last).copied()
    }
}

/// A text.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    /// Its middle.
    pub at: (f64, f64),
    /// Its direction in degrees, from more than -90 to 90.
    pub degrees: f64,
    /// The height of its letters.
    pub height: f64,
    /// The text.
    pub text: String,
}

/// A marker as it is printed. Other crates cannot build one from its fields.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Drawing {
    /// Extent along the cloth.
    pub length: f64,
    /// Extent across the cloth.
    pub width: f64,
    /// All lines.
    pub strokes: Vec<Stroke>,
    /// All texts.
    pub labels: Vec<Label>,
}

impl Drawing {
    /// Draws a valid marker. `patterns` holds the pieces with their marks,
    /// already enlarged by the shrinkage. Pieces come in their order along the
    /// cloth, so that a plotter does not have to travel far.
    #[must_use]
    pub fn new(
        spec: &MarkerSpec,
        marker: &ValidMarker,
        patterns: &BTreeMap<PieceId, PatternPiece>,
    ) -> Self {
        let layout = marker.marker();
        let (length, width) = (layout.length.to_mm(), spec.fabric().usable_width.to_mm());
        let mut drawing = Self {
            length,
            width,
            strokes: vec![Stroke {
                ink: Ink::Frame,
                points: vec![(0.0, 0.0), (length, 0.0), (length, width), (0.0, width)],
                closed: true,
            }],
            labels: Vec::new(),
        };
        let mut placements: Vec<_> = layout.placements.iter().collect();
        placements.sort_by_key(|p| (p.pose.position.x, p.pose.position.y));
        for p in placements {
            let Some(piece) = spec.pieces().get(&p.piece) else {
                continue;
            };
            drawing.outline(&piece.outline, &p.pose);
            let Some(pattern) = patterns.get(&p.piece) else {
                continue;
            };
            drawing.marks(pattern, &p.pose);
            let garment = piece.copies.iter().find(|c| c.copy == p.copy);
            let number = garment.map_or(0, |c| c.garment + 1);
            let size = pattern.size.as_deref().unwrap_or_default();
            let text = [pattern.name.as_str(), size, &number.to_string()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("  ");
            drawing.label(&piece.outline, &p.pose, text);
        }
        drawing
    }

    fn line(&mut self, ink: Ink, points: impl IntoIterator<Item = (f64, f64)>, closed: bool) {
        self.strokes.push(Stroke {
            ink,
            points: points.into_iter().collect(),
            closed,
        });
    }

    fn outline(&mut self, outline: &Outline, pose: &Pose) {
        let points = outline.points().iter().map(|p| mm(pose.apply(*p)));
        self.line(Ink::Cut, points, true);
    }

    fn marks(&mut self, pattern: &PatternPiece, pose: &Pose) {
        for line in &pattern.lines {
            let ink = if line.kind == pastal_model::LineKind::Cutout {
                Ink::Cut
            } else {
                Ink::Mark
            };
            let points = line.points.iter().map(|p| mm(pose.apply(*p)));
            self.line(ink, points, line.closed);
        }
        for notch in &pattern.notches {
            let (ink, lines) = notch_lines(notch, &pattern.outline);
            for points in lines {
                let points = points.into_iter().map(|p| placed(pose, p));
                self.line(ink, points, false);
            }
        }
        for hole in &pattern.drill_holes {
            let radius = if hole.diameter > Um::ZERO {
                hole.diameter.to_mm() / 2.0
            } else {
                HOLE / 2.0
            };
            let (x, y) = mm(pose.apply(hole.at));
            let circle = (0..16).map(|i| f64::from(i) * std::f64::consts::PI / 8.0);
            let circle = circle.map(|a| (x + radius * a.cos(), y + radius * a.sin()));
            self.line(Ink::Mark, circle, true);
            self.line(Ink::Mark, [(x - radius, y), (x + radius, y)], false);
            self.line(Ink::Mark, [(x, y - radius), (x, y + radius)], false);
        }
    }

    /// Writes the text at the widest place of the piece, along the grain.
    fn label(&mut self, outline: &Outline, pose: &Pose, text: String) {
        let bounds = outline.bounds();
        let mut best = (0.0, Point::default());
        for i in 1..GRID {
            for j in 1..GRID {
                let at = Point {
                    x: Um(bounds.min.x.0 + bounds.length().0 * i / GRID),
                    y: Um(bounds.min.y.0 + bounds.width().0 * j / GRID),
                };
                if outline.contains(at) {
                    let room = outline.distance_to_edge(at).to_mm();
                    if room > best.0 {
                        best = (room, at);
                    }
                }
            }
        }
        let (room, at) = best;
        if room <= 0.0 {
            return;
        }
        // The text fits into the circle around the place.
        let letters = text.chars().count().max(1) as f64;
        let by_width = 1.8 * room / (LETTER * letters);
        let height = by_width.min(0.8 * room).clamp(LABEL.1, LABEL.0);
        // Never upside down.
        let turned = f64::from(pose.rotation.millidegrees()) / 1_000.0;
        let degrees = (turned + 90.0).rem_euclid(180.0) - 90.0;
        self.labels.push(Label {
            at: mm(pose.apply(at)),
            degrees: if degrees <= -90.0 { 90.0 } else { degrees },
            height,
            text,
        });
    }
}

fn mm(p: Point) -> (f64, f64) {
    (p.x.to_mm(), p.y.to_mm())
}

/// A point of the piece in millimetres on the cloth.
fn placed(pose: &Pose, (x, y): (f64, f64)) -> (f64, f64) {
    mm(pose.apply(point(x, y)))
}

/// The lines of a notch in the coordinates of the piece.
///
/// A pattern may leave out the direction or the depth. The notch is then drawn
/// as a short mark at a right angle to the outline, not as a cut: a notch must
/// neither disappear nor become a cut of a made-up depth.
fn notch_lines(notch: &Notch, outline: &Outline) -> (Ink, Vec<Vec<(f64, f64)>>) {
    let (x, y) = mm(notch.at);
    let stated = notch.direction.filter(|_| notch.depth > Um::ZERO);
    let (angle, depth, ink) = match stated {
        Some(direction) => {
            let angle = (f64::from(direction.millidegrees()) / 1_000.0).to_radians();
            (angle, notch.depth.to_mm(), Ink::Cut)
        }
        None => (inwards(notch.at, outline), ASSUMED_DEPTH, Ink::Mark),
    };
    let (sin, cos) = angle.sin_cos();
    let half = notch.width.to_mm() / 2.0;
    // `along` runs into the piece, `side` at a right angle to it.
    let at = |along: f64, side: f64| (x + along * cos - side * sin, y + along * sin + side * cos);
    let slit = vec![at(0.0, 0.0), at(depth, 0.0)];
    if half <= 0.0 || stated.is_none() {
        return (ink, vec![slit]);
    }
    let lines = match notch.kind {
        NotchKind::SlitOrV => vec![vec![at(0.0, -half), at(depth, 0.0), at(0.0, half)]],
        NotchKind::T => {
            let to_edge = |along: f64| {
                let (x, y) = at(along, 0.0);
                outline.distance_to_edge(point(x, y))
            };
            // The base point of a T notch is its inner end, where the bar is.
            // Some files put it on the outline like that of other notches.
            let (bar, edge) = if to_edge(0.0) <= ON_OUTLINE {
                (depth, 0.0)
            } else if to_edge(depth) <= to_edge(-depth) {
                (0.0, depth)
            } else {
                (0.0, -depth)
            };
            vec![
                vec![at(edge, 0.0), at(bar, 0.0)],
                vec![at(bar, -half), at(bar, half)],
            ]
        }
        NotchKind::Castle => vec![vec![
            at(0.0, -half),
            at(depth, -half),
            at(depth, half),
            at(0.0, half),
        ]],
        NotchKind::Check => vec![vec![at(0.0, 0.0), at(depth, 0.0), at(0.0, 2.0 * half)]],
        NotchKind::U => {
            let straight = (depth - half).max(0.0);
            let arc = (0..=8).map(|i| {
                let a = f64::from(i) * std::f64::consts::PI / 8.0;
                at(straight + half * a.sin(), -half * a.cos())
            });
            let start = std::iter::once(at(0.0, -half));
            vec![start.chain(arc).chain([at(0.0, half)]).collect()]
        }
    };
    (ink, lines)
}

/// The angle that leads from the closest edge into the piece.
fn inwards(at: Point, outline: &Outline) -> f64 {
    let (x, y) = mm(at);
    let points = outline.points();
    let next = points.iter().cycle().skip(1);
    let edges = points.iter().zip(next).map(|(a, b)| (mm(*a), mm(*b)));
    let distance = |(a, b): &((f64, f64), (f64, f64))| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let square = (dx * dx + dy * dy).max(f64::MIN_POSITIVE);
        let t = (((x - a.0) * dx + (y - a.1) * dy) / square).clamp(0.0, 1.0);
        (a.0 + t * dx - x).hypot(a.1 + t * dy - y)
    };
    let closest = edges.min_by(|a, b| distance(a).total_cmp(&distance(b)));
    let Some((a, b)) = closest else { return 0.0 };
    let normal = (b.1 - a.1).atan2(b.0 - a.0) + std::f64::consts::FRAC_PI_2;
    let inside = point(x + normal.cos(), y + normal.sin());
    if outline.contains(inside) {
        normal
    } else {
        normal + std::f64::consts::PI
    }
}

fn point(x: f64, y: f64) -> Point {
    let um = |v: f64| Um((v * 1_000.0).round() as i64);
    Point { x: um(x), y: um(y) }
}
