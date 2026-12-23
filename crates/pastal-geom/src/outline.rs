//! The boundary of a pattern piece or a fabric zone.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    Point, Um,
    predicates::{cross, on_segment, segments_touch, side},
};

/// A simple closed polygon on the micrometre grid, stored counter-clockwise.
///
/// A value of this type never crosses or touches itself, has no repeated
/// neighbouring points and encloses a positive area.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Point>", into = "Vec<Point>")]
pub struct Outline {
    points: Vec<Point>,
}

/// Why a list of points is not an outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum OutlineError {
    /// Fewer than three different points remain.
    #[error("an outline needs at least three different points")]
    TooFewPoints,
    /// A coordinate exceeds one kilometre.
    #[error("point {index} is out of range")]
    OutOfRange {
        /// Position in the list that was passed in.
        index: usize,
    },
    /// All points lie on one line.
    #[error("the outline encloses no area")]
    NoArea,
    /// Two edges cross or touch.
    #[error("the outline touches itself near ({}, {})", near.x, near.y)]
    SelfIntersection {
        /// Start of one of the edges.
        near: Point,
    },
}

/// An axis-aligned bounding box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bounds {
    /// Corner with the smallest coordinates.
    pub min: Point,
    /// Corner with the largest coordinates.
    pub max: Point,
}

impl Bounds {
    /// Extent along the fabric.
    #[must_use]
    pub fn length(self) -> Um {
        self.max.x - self.min.x
    }

    /// Extent across the fabric.
    #[must_use]
    pub fn width(self) -> Um {
        self.max.y - self.min.y
    }

    pub(crate) fn of(points: &[Point]) -> Option<Self> {
        let first = *points.first()?;
        Some(points.iter().fold(
            Self {
                min: first,
                max: first,
            },
            |b, p| Self {
                min: Point {
                    x: b.min.x.min(p.x),
                    y: b.min.y.min(p.y),
                },
                max: Point {
                    x: b.max.x.max(p.x),
                    y: b.max.y.max(p.y),
                },
            },
        ))
    }
}

impl Outline {
    /// Checks the points and stores them counter-clockwise.
    ///
    /// Repeated neighbours and a repeated closing point are removed. Nothing
    /// else is repaired; see [`crate::clean`] for that.
    ///
    /// # Errors
    ///
    /// Returns the first defect that makes the points unusable.
    pub fn new(mut points: Vec<Point>) -> Result<Self, OutlineError> {
        if let Some(index) = points.iter().position(|p| !p.in_range()) {
            return Err(OutlineError::OutOfRange { index });
        }
        points.dedup();
        while points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if points.len() < 3 {
            return Err(OutlineError::TooFewPoints);
        }
        if let Some(near) = self_intersection(&points) {
            return Err(if collinear(&points) {
                OutlineError::NoArea
            } else {
                OutlineError::SelfIntersection { near }
            });
        }
        if doubled_area(&points) < 0 {
            points.reverse();
        }
        Ok(Self { points })
    }

    /// A rectangle between two corners.
    ///
    /// # Errors
    ///
    /// Fails if the rectangle has no area or is out of range.
    pub fn rectangle(a: Point, b: Point) -> Result<Self, OutlineError> {
        Self::new(vec![
            a,
            Point { x: b.x, y: a.y },
            b,
            Point { x: a.x, y: b.y },
        ])
    }

    /// The corner points, counter-clockwise, without a repeated closing point.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// The edges in order.
    pub fn edges(&self) -> impl Iterator<Item = (Point, Point)> + '_ {
        let next = self.points.iter().skip(1).chain(self.points.first());
        self.points.iter().copied().zip(next.copied())
    }

    /// Twice the enclosed area in square micrometres. This value is exact.
    #[must_use]
    pub fn doubled_area(&self) -> i128 {
        doubled_area(&self.points)
    }

    /// The enclosed area in square millimetres.
    #[must_use]
    pub fn area_mm2(&self) -> f64 {
        self.doubled_area() as f64 / 2e6
    }

    /// The bounding box.
    #[must_use]
    pub fn bounds(&self) -> Bounds {
        Bounds::of(&self.points).unwrap_or(Bounds {
            min: Point::default(),
            max: Point::default(),
        })
    }

    /// Whether the point is inside the outline or on its boundary. Exact.
    #[must_use]
    pub fn contains(&self, p: Point) -> bool {
        let mut inside = false;
        for (a, b) in self.edges() {
            if on_segment(a, b, p) {
                return true;
            }
            if (a.y > p.y) != (b.y > p.y) {
                let upwards = b.y > a.y;
                if (side(a, b, p) == Ordering::Greater) == upwards {
                    inside = !inside;
                }
            }
        }
        inside
    }

    /// The distance from a point to the nearest edge, rounded up.
    #[must_use]
    pub fn distance_to_edge(&self, p: Point) -> Um {
        let nearest = self
            .edges()
            .map(|(a, b)| {
                let (px, py) = ((p.x - a.x).0 as f64, (p.y - a.y).0 as f64);
                let (dx, dy) = ((b.x - a.x).0 as f64, (b.y - a.y).0 as f64);
                let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                (px - t * dx).hypot(py - t * dy)
            })
            .fold(f64::INFINITY, f64::min);
        Um(nearest.ceil() as i64)
    }
}

impl TryFrom<Vec<Point>> for Outline {
    type Error = OutlineError;
    fn try_from(points: Vec<Point>) -> Result<Self, Self::Error> {
        Self::new(points)
    }
}

impl From<Outline> for Vec<Point> {
    fn from(outline: Outline) -> Self {
        outline.points
    }
}

fn doubled_area(points: &[Point]) -> i128 {
    let origin = points.first().copied().unwrap_or_default();
    points
        .windows(2)
        .map(|w| match w {
            [a, b] => cross(origin, *a, *b),
            _ => 0,
        })
        .sum()
}

fn collinear(points: &[Point]) -> bool {
    match points {
        [a, b, rest @ ..] => rest.iter().all(|p| side(*a, *b, *p) == Ordering::Equal),
        _ => true,
    }
}

/// Finds two edges that share a point they should not share.
///
/// Edges are swept by their smallest x, so only edges that overlap along the
/// fabric are compared.
fn self_intersection(points: &[Point]) -> Option<Point> {
    let n = points.len();
    let mut edges: Vec<(usize, Point, Point)> = points
        .iter()
        .zip(points.iter().skip(1).chain(points.first()))
        .enumerate()
        .map(|(i, (a, b))| (i, *a, *b))
        .collect();
    edges.sort_unstable_by_key(|(i, a, b)| (a.x.min(b.x), *i));

    for (k, &(i, a, b)) in edges.iter().enumerate() {
        let end = a.x.max(b.x);
        for &(j, c, d) in edges.iter().skip(k + 1) {
            if c.x.min(d.x) > end {
                break;
            }
            let bad = if (i + 1) % n == j {
                folds_back(a, b, d)
            } else if (j + 1) % n == i {
                folds_back(c, d, b)
            } else {
                segments_touch(a, b, c, d)
            };
            if bad {
                return Some(a);
            }
        }
    }
    None
}

/// Whether `a b` followed by `b c` returns along itself.
fn folds_back(a: Point, b: Point, c: Point) -> bool {
    on_segment(a, b, c) || on_segment(b, c, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(points: &[(i64, i64)]) -> Result<Outline, OutlineError> {
        Outline::new(points.iter().map(|&(x, y)| Point::new(x, y)).collect())
    }

    #[test]
    fn distance_is_measured_to_the_nearest_edge() -> Result<(), OutlineError> {
        let square = Outline::rectangle(Point::from_mm(0, 0), Point::from_mm(10, 10))?;
        assert_eq!(square.distance_to_edge(Point::from_mm(5, 0)), Um::ZERO);
        assert_eq!(
            square.distance_to_edge(Point::from_mm(5, 3)),
            Um::from_mm(3)
        );
        assert_eq!(
            square.distance_to_edge(Point::from_mm(13, 14)),
            Um::from_mm(5)
        );
        Ok(())
    }

    #[test]
    fn winding_is_normalised_and_area_is_exact() {
        let clockwise = outline(&[(0, 0), (0, 3), (5, 3), (5, 0)]);
        assert_eq!(clockwise.map(|o| o.doubled_area()), Ok(30));
    }

    #[test]
    fn repeated_points_are_removed() {
        let o = outline(&[(0, 0), (0, 0), (5, 0), (5, 3), (0, 3), (0, 0)]);
        assert_eq!(o.map(|o| o.points().len()), Ok(4));
    }

    #[test]
    fn defects_are_named() {
        assert_eq!(outline(&[(0, 0), (1, 1)]), Err(OutlineError::TooFewPoints));
        assert_eq!(
            outline(&[(0, 0), (1, 1), (5, 5)]),
            Err(OutlineError::NoArea)
        );
        assert_eq!(
            outline(&[(0, 0), (2_000_000_000, 0), (0, 5)]),
            Err(OutlineError::OutOfRange { index: 1 })
        );
        let bow_tie = outline(&[(0, 0), (9, 9), (9, 0), (0, 9)]);
        assert!(matches!(
            bow_tie,
            Err(OutlineError::SelfIntersection { .. })
        ));
        let spike = outline(&[(0, 0), (9, 0), (5, 0), (5, 5)]);
        assert!(matches!(spike, Err(OutlineError::SelfIntersection { .. })));
        let pinch = outline(&[(0, 0), (4, 4), (8, 0), (8, 8), (4, 4), (0, 8)]);
        assert!(matches!(pinch, Err(OutlineError::SelfIntersection { .. })));
    }

    #[test]
    fn containment_includes_the_boundary() -> Result<(), OutlineError> {
        let o = outline(&[(0, 0), (10, 0), (10, 10), (5, 5), (0, 10)])?;
        for (x, y) in [(5, 5), (0, 0), (10, 3), (1, 8), (5, 0)] {
            assert!(o.contains(Point::new(x, y)), "{x} {y}");
        }
        for (x, y) in [(5, 6), (11, 5), (-1, 0), (5, 10), (20, 10)] {
            assert!(!o.contains(Point::new(x, y)), "{x} {y}");
        }
        Ok(())
    }
}
