//! Turns drawing elements into shapes in millimetres.

use std::f64::consts::{FRAC_PI_2, PI};

use pastal_geom::{Arc, FlattenError, Nurbs, RawPath, RawPoint};
use thiserror::Error;

use super::{
    CHORD_ERROR,
    document::{RawEntity, find},
    tags::Tag,
    text::{plain_lines, unescape},
};

/// Why an element cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EntityError {
    /// A value is not a number or is far too large.
    #[error("the value on line {line} is not a usable number")]
    BadNumber {
        /// Line number in the file.
        line: u32,
    },
    /// A required value is missing.
    #[error("the value with group code {code} is missing")]
    MissingValue {
        /// The group code.
        code: i32,
    },
    /// The kind of element is not supported.
    #[error("this kind of element is not supported")]
    Unsupported,
    /// The element is tilted in space.
    #[error("the element does not lie in the drawing plane")]
    NotFlat,
    /// The curve cannot be computed.
    #[error(transparent)]
    Curve(#[from] FlattenError),
}

/// The meaning of an element.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Shape {
    Path(RawPath),
    Circle {
        path: RawPath,
        center: RawPoint,
        diameter: f64,
    },
    Point {
        at: RawPoint,
        /// The z coordinate, which carries the depth of a notch.
        depth: f64,
        width: f64,
        /// Degrees.
        angle: Option<f64>,
    },
    Text {
        at: RawPoint,
        lines: Vec<String>,
    },
}

/// Largest absolute value in a file. Every larger number is damage.
const MAX_NUMBER: f64 = 1e9;

pub(super) fn number(tag: Tag<'_>) -> Result<f64, EntityError> {
    tag.value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.abs() <= MAX_NUMBER)
        .ok_or(EntityError::BadNumber { line: tag.line })
}

fn optional(tags: &[Tag<'_>], code: i32) -> Result<Option<f64>, EntityError> {
    find(tags, code).map(number).transpose()
}

fn required(tags: &[Tag<'_>], code: i32) -> Result<f64, EntityError> {
    optional(tags, code)?.ok_or(EntityError::MissingValue { code })
}

fn point(tags: &[Tag<'_>], x: i32) -> Result<RawPoint, EntityError> {
    Ok(RawPoint {
        x: required(tags, x)?,
        y: required(tags, x + 10)?,
    })
}

fn flags(tags: &[Tag<'_>]) -> Result<u32, EntityError> {
    Ok(optional(tags, 70)?.unwrap_or(0.0).max(0.0) as u32)
}

/// Reads one element. `scale` is the number of millimetres per file unit.
pub(super) fn shape(entity: &RawEntity<'_>, scale: f64) -> Result<Shape, EntityError> {
    let tags = &entity.tags;
    let scaled = |p: RawPoint| RawPoint {
        x: p.x * scale,
        y: p.y * scale,
    };
    let path = |points, closed| Shape::Path(RawPath { points, closed });
    // These elements are drawn in their own plane, which may be seen from
    // behind. The others always use the coordinates of the drawing.
    let flipped = match entity.kind {
        "LINE" | "POINT" | "SPLINE" | "ELLIPSE" => {
            facing(tags)?;
            false
        }
        _ => facing(tags)?,
    };
    let shape = match entity.kind {
        "LINE" => path(
            vec![scaled(point(tags, 10)?), scaled(point(tags, 11)?)],
            false,
        ),
        "POINT" => Shape::Point {
            at: scaled(point(tags, 10)?),
            depth: optional(tags, 30)?.unwrap_or(0.0).abs() * scale,
            width: optional(tags, 39)?.unwrap_or(0.0).abs() * scale,
            angle: optional(tags, 50)?,
        },
        "TEXT" => Shape::Text {
            at: scaled(point(tags, 10)?),
            lines: vec![unescape(entity.value(1).unwrap_or_default())],
        },
        "MTEXT" => Shape::Text {
            at: scaled(point(tags, 10)?),
            lines: plain_lines(
                &tags
                    .iter()
                    .filter(|t| t.code == 3 || t.code == 1)
                    .map(|t| t.value)
                    .collect::<String>(),
            ),
        },
        "CIRCLE" => {
            let center = scaled(point(tags, 10)?);
            let radius = required(tags, 40)? * scale;
            let mut points = Arc {
                center,
                radius,
                start: 0.0,
                sweep: 2.0 * PI,
            }
            .flatten(CHORD_ERROR)?;
            points.pop();
            Shape::Circle {
                path: RawPath {
                    points,
                    closed: true,
                },
                center,
                diameter: 2.0 * radius,
            }
        }
        "ARC" => {
            let start = required(tags, 50)?;
            let sweep = (required(tags, 51)? - start).rem_euclid(360.0);
            let arc = Arc {
                center: scaled(point(tags, 10)?),
                radius: required(tags, 40)? * scale,
                start: start.to_radians(),
                sweep: if sweep == 0.0 { 360.0 } else { sweep }.to_radians(),
            };
            path(arc.flatten(CHORD_ERROR)?, false)
        }
        "LWPOLYLINE" => {
            let closed = flags(tags)? & 1 != 0;
            let mut corners: Vec<Corner> = Vec::new();
            for (i, tag) in tags.iter().enumerate() {
                match (tag.code, corners.last_mut()) {
                    (10, _) => corners.push(Corner {
                        at: scaled(point(tags.get(i..).unwrap_or_default(), 10)?),
                        bulge: 0.0,
                    }),
                    (42, Some(corner)) => corner.bulge = number(*tag)?,
                    _ => {}
                }
            }
            path(with_bulges(&corners, closed)?, closed)
        }
        "POLYLINE" => {
            let flags_ = flags(tags)?;
            // Meshes and polyface surfaces are not lines.
            if flags_ & (16 | 64) != 0 {
                return Err(EntityError::Unsupported);
            }
            let closed = flags_ & 1 != 0;
            let mut corners = Vec::with_capacity(entity.vertices.len());
            for vertex in &entity.vertices {
                // The control frame of a smoothed line is not part of it.
                if flags(vertex)? & 16 != 0 {
                    continue;
                }
                corners.push(Corner {
                    at: scaled(point(vertex, 10)?),
                    bulge: optional(vertex, 42)?.unwrap_or(0.0),
                });
            }
            path(with_bulges(&corners, closed)?, closed)
        }
        "SPLINE" => {
            let all = |code| {
                tags.iter()
                    .filter(move |t| t.code == code)
                    .map(|t| number(*t))
                    .collect::<Result<Vec<f64>, _>>()
            };
            let control: Vec<RawPoint> = all(10)?
                .into_iter()
                .zip(all(20)?)
                .map(|(x, y)| scaled(RawPoint { x, y }))
                .collect();
            if control.is_empty() {
                return Err(EntityError::MissingValue { code: 10 });
            }
            let spline = Nurbs {
                degree: required(tags, 71)?.max(0.0) as usize,
                knots: all(40)?,
                control,
                weights: all(41)?,
            };
            path(spline.flatten(CHORD_ERROR)?, false)
        }
        "ELLIPSE" => path(ellipse(tags, scale)?.flatten(CHORD_ERROR)?, false),
        _ => return Err(EntityError::Unsupported),
    };
    Ok(if flipped { flip(shape) } else { shape })
}

/// Whether the plane of the element is seen from behind.
fn facing(tags: &[Tag<'_>]) -> Result<bool, EntityError> {
    let x = optional(tags, 210)?.unwrap_or(0.0);
    let y = optional(tags, 220)?.unwrap_or(0.0);
    let z = optional(tags, 230)?.unwrap_or(1.0);
    if x.abs() > 1e-6 || y.abs() > 1e-6 || z == 0.0 {
        return Err(EntityError::NotFlat);
    }
    Ok(z < 0.0)
}

fn flip(shape: Shape) -> Shape {
    let point = |p: RawPoint| RawPoint { x: -p.x, y: p.y };
    let path = |mut path: RawPath| {
        path.points.iter_mut().for_each(|p| *p = point(*p));
        path
    };
    match shape {
        Shape::Path(p) => Shape::Path(path(p)),
        Shape::Circle {
            path: p,
            center,
            diameter,
        } => Shape::Circle {
            path: path(p),
            center: point(center),
            diameter,
        },
        Shape::Text { at, lines } => Shape::Text {
            at: point(at),
            lines,
        },
        point @ Shape::Point { .. } => point,
    }
}

struct Corner {
    at: RawPoint,
    /// Tangent of a quarter of the angle of the arc to the next corner.
    bulge: f64,
}

fn with_bulges(corners: &[Corner], closed: bool) -> Result<Vec<RawPoint>, EntityError> {
    let mut points = Vec::with_capacity(corners.len());
    points.extend(corners.first().map(|c| c.at));
    let next = corners
        .iter()
        .skip(1)
        .chain(corners.first().filter(|_| closed));
    for (from, to) in corners.iter().zip(next) {
        let (dx, dy) = (to.at.x - from.at.x, to.at.y - from.at.y);
        let chord = dx.hypot(dy);
        if from.bulge != 0.0 && chord > 0.0 {
            let b = from.bulge;
            let radius = chord * (1.0 + b * b) / (4.0 * b.abs());
            // Distance from the middle of the chord to the centre, to the left.
            let offset = chord * (1.0 - b * b) / (4.0 * b);
            let center = RawPoint {
                x: f64::midpoint(from.at.x, to.at.x) - dy / chord * offset,
                y: f64::midpoint(from.at.y, to.at.y) + dx / chord * offset,
            };
            let arc = Arc {
                center,
                radius,
                start: (from.at.y - center.y).atan2(from.at.x - center.x),
                sweep: 4.0 * b.atan(),
            }
            .flatten(CHORD_ERROR)?;
            let inner = arc.len().saturating_sub(2);
            points.extend(arc.into_iter().skip(1).take(inner));
        }
        points.push(to.at);
    }
    if closed && points.len() > 1 {
        points.pop();
    }
    Ok(points)
}

/// An elliptical arc is an exact rational spline: quarter circles, stretched.
fn ellipse(tags: &[Tag<'_>], scale: f64) -> Result<Nurbs, EntityError> {
    let center = point(tags, 10)?;
    let major = point(tags, 11)?;
    let ratio = required(tags, 40)?;
    let start = optional(tags, 41)?.unwrap_or(0.0);
    let end = optional(tags, 42)?.unwrap_or(2.0 * PI);
    let sweep = (end - start).rem_euclid(2.0 * PI);
    let sweep = if sweep < 1e-9 { 2.0 * PI } else { sweep };
    let count = (sweep / FRAC_PI_2 - 1e-9).ceil().max(1.0);
    let half = sweep / count / 2.0;
    let at = |angle: f64, stretch: f64| {
        let (sin, cos) = angle.sin_cos();
        let (u, v) = (cos * stretch, sin * stretch * ratio);
        RawPoint {
            x: (center.x + u * major.x - v * major.y) * scale,
            y: (center.y + u * major.y + v * major.x) * scale,
        }
    };
    let mut spline = Nurbs {
        degree: 2,
        knots: vec![0.0; 3],
        control: vec![at(start, 1.0)],
        weights: vec![1.0],
    };
    for i in 1..=count as usize {
        let to = start + 2.0 * half * i as f64;
        spline
            .control
            .extend([at(to - half, 1.0 / half.cos()), at(to, 1.0)]);
        spline.weights.extend([half.cos(), 1.0]);
        spline.knots.extend([i as f64; 2]);
    }
    spline.knots.push(count);
    Ok(spline)
}
