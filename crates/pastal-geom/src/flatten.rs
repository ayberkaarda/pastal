//! Turns curves into line segments with a bounded chord error.

use thiserror::Error;

/// A point in millimetres as read from a file, before rounding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawPoint {
    /// Position along the first axis of the file.
    pub x: f64,
    /// Position along the second axis of the file.
    pub y: f64,
}

/// Why a curve cannot be turned into segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FlattenError {
    /// A parameter is NaN or infinite, or the allowed error is not positive.
    #[error("the curve has a value that is not usable")]
    BadNumber,
    /// The radius of an arc is not positive.
    #[error("the arc has no radius")]
    NoRadius,
    /// Degree, knots, weights and control points do not fit together.
    #[error("the spline definition is inconsistent")]
    BadSpline,
    /// The curve needs more segments than the limit allows.
    #[error("the curve needs too many segments")]
    TooManySegments,
}

const MAX_SEGMENTS: usize = 100_000;
const MAX_DEGREE: usize = 11;
const MAX_DEPTH: u32 = 32;

/// A circular arc in millimetres and radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arc {
    /// Centre of the circle.
    pub center: RawPoint,
    /// Radius of the circle.
    pub radius: f64,
    /// Angle of the first point.
    pub start: f64,
    /// Signed angle from the first to the last point; positive is
    /// counter-clockwise.
    pub sweep: f64,
}

impl Arc {
    /// Points on the arc, both ends included, with a chord error of at most
    /// `max_error` millimetres.
    ///
    /// # Errors
    ///
    /// Fails for unusable numbers and for arcs that need too many segments.
    pub fn flatten(&self, max_error: f64) -> Result<Vec<RawPoint>, FlattenError> {
        let numbers = [
            self.center.x,
            self.center.y,
            self.radius,
            self.start,
            self.sweep,
        ];
        if numbers.iter().any(|n| !n.is_finite()) || !positive(max_error) {
            return Err(FlattenError::BadNumber);
        }
        if self.radius <= 0.0 {
            return Err(FlattenError::NoRadius);
        }
        // The sagitta of a chord with angle s is r (1 - cos(s / 2)).
        let half = (1.0 - max_error / self.radius).clamp(-1.0, 1.0).acos();
        let step = (2.0 * half).min(std::f64::consts::FRAC_PI_2);
        let count = (self.sweep.abs() / step).ceil().max(1.0);
        if count > MAX_SEGMENTS as f64 {
            return Err(FlattenError::TooManySegments);
        }
        let count = count as usize;
        Ok((0..=count)
            .map(|i| {
                let (sin, cos) = (self.start + self.sweep * i as f64 / count as f64).sin_cos();
                RawPoint {
                    x: self.center.x + self.radius * cos,
                    y: self.center.y + self.radius * sin,
                }
            })
            .collect())
    }
}

/// A non-uniform rational B-spline in millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct Nurbs {
    /// Polynomial degree, at least 1.
    pub degree: usize,
    /// Knot vector with `control.len() + degree + 1` values.
    pub knots: Vec<f64>,
    /// Control points.
    pub control: Vec<RawPoint>,
    /// One positive weight per control point, or empty for a plain spline.
    pub weights: Vec<f64>,
}

type Homogeneous = [f64; 3];

impl Nurbs {
    /// Points on the curve, both ends included, with a chord error of at most
    /// `max_error` millimetres.
    ///
    /// The spline is split into Bézier pieces. Such a piece lies inside the
    /// convex hull of its control points, so it is flat enough as soon as all
    /// of them are close to the chord. This makes the bound a proof and not a
    /// result of sampling.
    ///
    /// # Errors
    ///
    /// Fails for an inconsistent definition and for curves that need too many
    /// segments.
    pub fn flatten(&self, max_error: f64) -> Result<Vec<RawPoint>, FlattenError> {
        self.check(max_error)?;
        let mut points = Vec::new();
        for piece in self.bezier_pieces() {
            if points.is_empty() {
                points.extend(piece.first().map(|p| project(*p)));
            }
            subdivide(piece, max_error, &mut points)?;
        }
        if points.len() < 2 {
            return Err(FlattenError::BadSpline);
        }
        Ok(points)
    }

    fn check(&self, max_error: f64) -> Result<(), FlattenError> {
        let finite = self
            .knots
            .iter()
            .chain(&self.weights)
            .all(|n| n.is_finite())
            && self
                .control
                .iter()
                .all(|p| p.x.is_finite() && p.y.is_finite());
        if !finite || !positive(max_error) {
            return Err(FlattenError::BadNumber);
        }
        let consistent = (1..=MAX_DEGREE).contains(&self.degree)
            && self.control.len() > self.degree
            && self.knots.len() == self.control.len() + self.degree + 1
            && self.knots.is_sorted()
            && (self.weights.is_empty() || self.weights.len() == self.control.len())
            && self.weights.iter().all(|w| *w > 0.0);
        if !consistent {
            return Err(FlattenError::BadSpline);
        }
        if self.control.len() > MAX_SEGMENTS {
            return Err(FlattenError::TooManySegments);
        }
        Ok(())
    }

    /// Control points of each non-empty knot span, found by blossoming.
    fn bezier_pieces(&self) -> impl Iterator<Item = Vec<Homogeneous>> + '_ {
        let p = self.degree;
        let points: Vec<Homogeneous> = self
            .control
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let w = self.weights.get(i).copied().unwrap_or(1.0);
                [c.x * w, c.y * w, w]
            })
            .collect();
        (p..self.control.len()).filter_map(move |span| {
            let (from, to) = (*self.knots.get(span)?, *self.knots.get(span + 1)?);
            if to <= from {
                return None;
            }
            (0..=p)
                .map(|j| self.blossom(&points, span, |r| if r < j { to } else { from }))
                .collect()
        })
    }

    /// De Boor's algorithm with a separate parameter for every level.
    fn blossom(
        &self,
        points: &[Homogeneous],
        span: usize,
        parameter: impl Fn(usize) -> f64,
    ) -> Option<Homogeneous> {
        let p = self.degree;
        let mut d = points.get(span - p..=span)?.to_vec();
        for level in 1..=p {
            let t = parameter(level - 1);
            for i in (level..=p).rev() {
                let low = *self.knots.get(span - p + i)?;
                let high = *self.knots.get(span + 1 + i - level)?;
                let alpha = (t - low) / (high - low);
                let previous = *d.get(i - 1)?;
                let current = d.get_mut(i)?;
                *current = lerp(previous, *current, alpha);
            }
        }
        d.get(p).copied()
    }
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn lerp(a: Homogeneous, b: Homogeneous, t: f64) -> Homogeneous {
    let [ax, ay, aw] = a;
    let [bx, by, bw] = b;
    [ax + (bx - ax) * t, ay + (by - ay) * t, aw + (bw - aw) * t]
}

fn project([x, y, w]: Homogeneous) -> RawPoint {
    RawPoint { x: x / w, y: y / w }
}

/// Halves a Bézier piece until it is flat and appends the end points.
fn subdivide(
    piece: Vec<Homogeneous>,
    max_error: f64,
    out: &mut Vec<RawPoint>,
) -> Result<(), FlattenError> {
    let mut stack = vec![(piece, 0)];
    while let Some((piece, depth)) = stack.pop() {
        if depth >= MAX_DEPTH || is_flat(&piece, max_error) {
            out.extend(piece.last().map(|p| project(*p)));
            if out.len() > MAX_SEGMENTS {
                return Err(FlattenError::TooManySegments);
            }
            continue;
        }
        let (mut left, mut right) = (Vec::new(), Vec::new());
        let mut level = piece;
        while let (Some(first), Some(last)) = (level.first(), level.last()) {
            left.push(*first);
            right.push(*last);
            level = level
                .windows(2)
                .filter_map(|w| match w {
                    [a, b] => Some(lerp(*a, *b, 0.5)),
                    _ => None,
                })
                .collect();
        }
        right.reverse();
        stack.push((right, depth + 1));
        stack.push((left, depth + 1));
    }
    Ok(())
}

fn is_flat(piece: &[Homogeneous], max_error: f64) -> bool {
    let (Some(first), Some(last)) = (piece.first(), piece.last()) else {
        return true;
    };
    let (a, b) = (project(*first), project(*last));
    piece
        .iter()
        .all(|p| distance_to_segment(project(*p), a, b) <= max_error)
}

pub(crate) fn distance_to_segment(p: RawPoint, a: RawPoint, b: RawPoint) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length2 = dx * dx + dy * dy;
    let t = if length2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(x: f64, y: f64) -> RawPoint {
        RawPoint { x, y }
    }

    /// Largest distance between the unit circle and a chain of chords.
    fn circle_error(points: &[RawPoint]) -> f64 {
        points
            .windows(2)
            .filter_map(|w| match w {
                [a, b] => Some(1.0 - ((a.x + b.x) / 2.0).hypot((a.y + b.y) / 2.0)),
                _ => None,
            })
            .fold(0.0, f64::max)
    }

    #[test]
    fn arcs_keep_the_chord_error() -> Result<(), FlattenError> {
        for error in [0.3, 0.05, 0.001] {
            let points = Arc {
                center: raw(0.0, 0.0),
                radius: 1.0,
                start: 0.3,
                sweep: -5.0,
            }
            .flatten(error)?;
            assert!(circle_error(&points) <= error + 1e-12);
        }
        Ok(())
    }

    #[test]
    fn a_rational_quarter_circle_is_a_circle() -> Result<(), FlattenError> {
        let points = Nurbs {
            degree: 2,
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            control: vec![raw(1.0, 0.0), raw(1.0, 1.0), raw(0.0, 1.0)],
            weights: vec![1.0, std::f64::consts::FRAC_1_SQRT_2, 1.0],
        }
        .flatten(0.001)?;
        assert!(points.iter().all(|p| (p.x.hypot(p.y) - 1.0).abs() < 1e-12));
        assert!(circle_error(&points) <= 0.001);
        assert_eq!(points.last().map(|p| p.x.abs() < 1e-12), Some(true));
        Ok(())
    }

    #[test]
    fn inner_knots_are_respected() -> Result<(), FlattenError> {
        // A polyline is a spline of degree one.
        let control = vec![raw(0.0, 0.0), raw(3.0, 4.0), raw(6.0, 0.0)];
        let line = Nurbs {
            degree: 1,
            knots: vec![0.0, 0.0, 0.4, 1.0, 1.0],
            control: control.clone(),
            weights: vec![],
        };
        assert_eq!(line.flatten(0.01)?, control);

        // Uniform cubic: the first point is (p0 + 4 p1 + p2) / 6.
        let cubic = Nurbs {
            degree: 3,
            knots: (0..9).map(f64::from).collect(),
            control: vec![
                raw(0.0, 0.0),
                raw(6.0, 6.0),
                raw(12.0, 0.0),
                raw(18.0, 6.0),
                raw(24.0, 0.0),
            ],
            weights: vec![],
        };
        let points = cubic.flatten(0.01)?;
        let first = points.first().copied().unwrap_or(raw(0.0, 0.0));
        assert!((first.x - 6.0).abs() < 1e-12 && (first.y - 4.0).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn unusable_curves_are_errors() {
        let mut arc = Arc {
            center: raw(0.0, 0.0),
            radius: 0.0,
            start: 0.0,
            sweep: 1.0,
        };
        assert_eq!(arc.flatten(0.05), Err(FlattenError::NoRadius));
        arc.radius = 1e12;
        arc.sweep = 6.0;
        assert_eq!(arc.flatten(1e-3), Err(FlattenError::TooManySegments));
        arc.sweep = f64::NAN;
        assert_eq!(arc.flatten(0.05), Err(FlattenError::BadNumber));
        let spline = Nurbs {
            degree: 3,
            knots: vec![0.0; 4],
            control: vec![raw(0.0, 0.0); 4],
            weights: vec![],
        };
        assert_eq!(spline.flatten(0.05), Err(FlattenError::BadSpline));
    }
}
