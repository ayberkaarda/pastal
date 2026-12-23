//! Builds one outline from the lines of a pattern file.

use thiserror::Error;

use crate::{Outline, OutlineError, Point, RawPoint, Um, UnitError};

/// A line or closed loop in millimetres, with curves already flattened.
#[derive(Debug, Clone, PartialEq)]
pub struct RawPath {
    /// The points in drawing order.
    pub points: Vec<RawPoint>,
    /// Whether the last point is connected to the first one.
    pub closed: bool,
}

/// Limits for repairs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CleanOptions {
    /// The largest gap between two line ends that is closed.
    pub join_tolerance: Um,
}

impl Default for CleanOptions {
    fn default() -> Self {
        Self {
            join_tolerance: Um(500),
        }
    }
}

/// What was changed. Every repair is visible to the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CleanReport {
    /// Gaps between line ends that were closed: where, and how wide.
    pub joined_gaps: Vec<(Point, Um)>,
    /// Number of repeated points that were removed.
    pub removed_duplicates: usize,
}

/// An outline together with the repairs that led to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleaned {
    /// The result.
    pub outline: Outline,
    /// The repairs.
    pub report: CleanReport,
}

/// Why no outline can be built.
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum CleanError {
    /// There is no line with at least two points.
    #[error("there is no line to build an outline from")]
    Empty,
    /// A coordinate is not a usable length.
    #[error(transparent)]
    Unit(#[from] UnitError),
    /// The lines do not form a loop.
    #[error("the contour is open: the gap at ({}, {}) is {gap}", at.x, at.y)]
    Open {
        /// The loose end.
        at: Point,
        /// Distance to the nearest other line end.
        gap: Um,
    },
    /// A loop was found, but other lines are left over.
    #[error("{count} lines do not belong to the contour")]
    ExtraPaths {
        /// How many lines are left over.
        count: usize,
    },
    /// The loop is not a usable outline.
    #[error(transparent)]
    Outline(#[from] OutlineError),
}

/// Joins paths into a single loop, removes repeated points and normalises the
/// winding. Where a gap is closed, the start of the following line is moved to
/// the end of the previous one.
///
/// # Errors
///
/// Fails if the paths do not form exactly one simple loop.
pub fn clean(paths: &[RawPath], options: CleanOptions) -> Result<Cleaned, CleanError> {
    let mut report = CleanReport::default();
    let mut rest = Vec::with_capacity(paths.len());
    for path in paths {
        let mut points = to_grid(&path.points)?;
        let before = points.len();
        points.dedup();
        report.removed_duplicates += before - points.len();
        if points.len() >= 2 {
            rest.push((points, path.closed));
        }
    }
    if rest.is_empty() {
        return Err(CleanError::Empty);
    }

    let (mut ring, closed) = rest.remove(0);
    if !closed {
        join(&mut ring, &mut rest, options.join_tolerance, &mut report)?;
    }
    if !rest.is_empty() {
        return Err(CleanError::ExtraPaths { count: rest.len() });
    }
    if ring.first() == ring.last() {
        ring.pop();
    }
    Ok(Cleaned {
        outline: Outline::new(ring)?,
        report,
    })
}

fn to_grid(points: &[RawPoint]) -> Result<Vec<Point>, UnitError> {
    points
        .iter()
        .map(|p| {
            Ok(Point {
                x: Um::from_mm_f64(p.x)?,
                y: Um::from_mm_f64(p.y)?,
            })
        })
        .collect()
}

/// Appends the nearest open path again and again until the ring closes.
fn join(
    ring: &mut Vec<Point>,
    rest: &mut Vec<(Vec<Point>, bool)>,
    tolerance: Um,
    report: &mut CleanReport,
) -> Result<(), CleanError> {
    loop {
        let (Some(&start), Some(&end)) = (ring.first(), ring.last()) else {
            return Err(CleanError::Empty);
        };
        let nearest = rest
            .iter()
            .enumerate()
            .filter(|(_, (_, closed))| !closed)
            .flat_map(|(i, (points, _))| {
                [(points.first(), false), (points.last(), true)]
                    .into_iter()
                    .filter_map(move |(p, reversed)| Some((distance(end, *p?), i, reversed)))
            })
            .min();
        let closing = distance(end, start);

        match nearest {
            Some((gap, i, reversed)) if gap <= tolerance && (gap <= closing || ring.len() < 3) => {
                let (mut points, _) = rest.remove(i);
                if reversed {
                    points.reverse();
                }
                note_gap(report, end, gap);
                ring.extend(points.into_iter().skip(1));
            }
            _ if closing <= tolerance && ring.len() >= 3 => {
                note_gap(report, end, closing);
                ring.pop();
                return Ok(());
            }
            other => {
                let gap = other.map_or(closing, |(gap, ..)| gap.min(closing));
                return Err(CleanError::Open { at: end, gap });
            }
        }
    }
}

fn note_gap(report: &mut CleanReport, at: Point, gap: Um) {
    if gap > Um::ZERO {
        report.joined_gaps.push((at, gap));
    }
}

fn distance(a: Point, b: Point) -> Um {
    let (dx, dy) = ((a.x - b.x).0 as f64, (a.y - b.y).0 as f64);
    Um(dx.hypot(dy).ceil() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(points: &[(f64, f64)], closed: bool) -> RawPath {
        RawPath {
            points: points.iter().map(|&(x, y)| RawPoint { x, y }).collect(),
            closed,
        }
    }

    #[test]
    fn four_loose_lines_become_a_rectangle() -> Result<(), CleanError> {
        let paths = [
            path(&[(0.0, 0.0), (100.0, 0.0)], false),
            path(&[(0.0, 50.0), (0.0, 0.0)], false),
            path(&[(100.0, 50.0), (100.0, 0.3)], false),
            path(&[(100.0, 50.0), (0.0, 50.0)], false),
        ];
        let cleaned = clean(&paths, CleanOptions::default())?;
        assert_eq!(cleaned.outline.area_mm2(), 5_000.0);
        assert_eq!(
            cleaned.report.joined_gaps,
            [(Point::from_mm(100, 0), Um(300))]
        );
        Ok(())
    }

    #[test]
    fn repeated_points_are_counted() -> Result<(), CleanError> {
        let square = path(
            &[
                (0.0, 0.0),
                (9.0, 0.0),
                (9.0, 0.000_1),
                (9.0, 9.0),
                (0.0, 9.0),
                (0.0, 0.0),
            ],
            true,
        );
        let cleaned = clean(&[square], CleanOptions::default())?;
        assert_eq!(cleaned.report.removed_duplicates, 1);
        assert_eq!(cleaned.outline.points().len(), 4);
        Ok(())
    }

    #[test]
    fn gaps_over_the_tolerance_stay_open() {
        let open = path(&[(0.0, 0.0), (9.0, 0.0), (9.0, 9.0), (0.0, 1.0)], false);
        assert_eq!(
            clean(&[open], CleanOptions::default()),
            Err(CleanError::Open {
                at: Point::from_mm(0, 1),
                gap: Um(1_000)
            })
        );
    }

    #[test]
    fn nothing_is_dropped_silently() {
        let square = path(&[(0.0, 0.0), (9.0, 0.0), (9.0, 9.0), (0.0, 9.0)], true);
        let stray = path(&[(20.0, 0.0), (30.0, 0.0)], false);
        assert_eq!(
            clean(&[square, stray], CleanOptions::default()),
            Err(CleanError::ExtraPaths { count: 1 })
        );
        assert_eq!(clean(&[], CleanOptions::default()), Err(CleanError::Empty));
        let bad = path(&[(f64::NAN, 0.0), (1.0, 1.0)], false);
        assert_eq!(
            clean(&[bad], CleanOptions::default()),
            Err(CleanError::Unit(UnitError::NotFinite))
        );
    }
}
