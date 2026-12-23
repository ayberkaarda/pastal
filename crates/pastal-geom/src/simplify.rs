//! Fewer corners for the solver, without ever cutting into the piece.

use std::cmp::Ordering;

use crate::{
    Outline, Point, RawPoint, Um,
    flatten::distance_to_segment,
    predicates::{on_segment, segments_touch, side},
};

/// A corner and the largest distance between the edge that starts here and the
/// original outline.
#[derive(Clone, Copy)]
struct Corner {
    at: Point,
    error: f64,
}

/// A possible step: replace `removed` corners, starting at `index`.
struct Step {
    index: usize,
    removed: usize,
    insert: Option<Point>,
    error: f64,
}

/// Removes corners while the result still contains the original outline.
///
/// Two steps are used. A corner that points inwards is cut off, which fills a
/// dent. An edge between two outward corners is removed by extending its
/// neighbours until they meet. Both only add area, and every decision about
/// position is made with exact integer arithmetic.
///
/// No point of the result is further than `tolerance` from the original
/// outline. The result is the original if nothing can be removed.
#[must_use]
pub fn simplify_outward(outline: &Outline, tolerance: Um) -> Outline {
    let limit = tolerance.0 as f64;
    let mut ring: Vec<Corner> = outline
        .points()
        .iter()
        .map(|&at| Corner { at, error: 0.0 })
        .collect();

    while ring.len() > 3 {
        let mut steps: Vec<Step> = (0..ring.len())
            .flat_map(|i| [fill_dent(&ring, i), extend_neighbours(&ring, i)])
            .flatten()
            .filter(|step| step.error <= limit)
            .collect();
        steps.sort_by(|a, b| a.error.total_cmp(&b.error).then(a.index.cmp(&b.index)));
        match steps.into_iter().find(|step| is_free(&ring, step)) {
            Some(step) => apply(&mut ring, &step),
            None => break,
        }
    }
    // The steps keep the outline simple, so the fallback is never needed. It
    // would still be a correct answer.
    Outline::new(ring.iter().map(|c| c.at).collect()).unwrap_or_else(|_| outline.clone())
}

fn corner(ring: &[Corner], i: usize) -> Option<Corner> {
    ring.get(i % ring.len()).copied()
}

fn fill_dent(ring: &[Corner], i: usize) -> Option<Step> {
    let (a, b, c) = (corner(ring, i)?, corner(ring, i + 1)?, corner(ring, i + 2)?);
    if side(a.at, b.at, c.at) == Ordering::Greater {
        return None;
    }
    Some(Step {
        index: i,
        removed: 1,
        insert: None,
        error: distance(b.at, a.at, c.at) + a.error.max(b.error),
    })
}

fn extend_neighbours(ring: &[Corner], i: usize) -> Option<Step> {
    let (a, b) = (corner(ring, i)?, corner(ring, i + 1)?);
    let (c, d) = (corner(ring, i + 2)?, corner(ring, i + 3)?);
    if side(a.at, b.at, c.at) != Ordering::Greater || side(b.at, c.at, d.at) != Ordering::Greater {
        return None;
    }
    let meet = meeting_point(a.at, b.at, d.at, c.at)?;
    let error = a.error.max(b.error).max(c.error);
    (-1..=1)
        .flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)))
        .map(|(dx, dy)| Point::new(meet.x.0 + dx, meet.y.0 + dy))
        // The old corners must stay on the inner side of both new edges.
        .filter(|q| {
            q.in_range()
                && side(a.at, *q, b.at) != Ordering::Less
                && side(*q, d.at, c.at) != Ordering::Less
                && side(a.at, *q, d.at) == Ordering::Greater
        })
        .map(|q| Step {
            index: i,
            removed: 2,
            insert: Some(q),
            // The new corner is rounded, which may add up to one micrometre.
            error: error + distance(q, b.at, c.at) + 1.0,
        })
        .min_by(|p, q| p.error.total_cmp(&q.error))
}

/// Where the ray from `a` through `b` meets the ray from `d` through `c`.
fn meeting_point(a: Point, b: Point, d: Point, c: Point) -> Option<Point> {
    let (ux, uy) = ((b.x - a.x).0 as f64, (b.y - a.y).0 as f64);
    let (vx, vy) = ((c.x - d.x).0 as f64, (c.y - d.y).0 as f64);
    let (wx, wy) = ((c.x - b.x).0 as f64, (c.y - b.y).0 as f64);
    let det = ux * vy - uy * vx;
    if det == 0.0 {
        return None;
    }
    // b + s u = c + t v with s and t in the forward direction.
    let s = (wx * vy - wy * vx) / det;
    let t = (wx * uy - wy * ux) / det;
    let (x, y) = (b.x.0 as f64 + s * ux, b.y.0 as f64 + s * uy);
    let usable = s >= 0.0
        && t >= 0.0
        && x.abs() < crate::MAX_COORDINATE as f64
        && y.abs() < crate::MAX_COORDINATE as f64;
    usable.then(|| Point::new(x.round() as i64, y.round() as i64))
}

/// Whether the new edges stay clear of the rest of the outline.
fn is_free(ring: &[Corner], step: &Step) -> bool {
    let n = ring.len();
    let (Some(first), Some(last)) = (
        corner(ring, step.index),
        corner(ring, step.index + step.removed + 1),
    ) else {
        return false;
    };
    let chain: Vec<Point> = std::iter::once(first.at)
        .chain(step.insert)
        .chain(std::iter::once(last.at))
        .collect();
    (step.removed + 1..n).all(|k| {
        let (Some(u), Some(v)) = (
            corner(ring, step.index + k),
            corner(ring, step.index + k + 1),
        ) else {
            return false;
        };
        chain.windows(2).all(|w| match w {
            [s, t] => edges_are_compatible(*s, *t, u.at, v.at),
            _ => false,
        })
    })
}

fn edges_are_compatible(s: Point, t: Point, u: Point, v: Point) -> bool {
    match (t == u, v == s) {
        (true, true) => false,
        (true, false) => !on_segment(s, t, v) && !on_segment(t, v, s),
        (false, true) => !on_segment(u, v, t) && !on_segment(s, t, u),
        (false, false) => !segments_touch(s, t, u, v),
    }
}

fn apply(ring: &mut Vec<Corner>, step: &Step) {
    // Rotate so that the step does not wrap around the end.
    let start = step.index % ring.len();
    ring.rotate_left(start);
    let inserted = step.insert.map(|at| Corner {
        at,
        error: step.error,
    });
    ring.splice(1..=step.removed, inserted);
    if let Some(first) = ring.first_mut() {
        first.error = step.error;
    }
}

fn distance(p: Point, a: Point, b: Point) -> f64 {
    let raw = |p: Point| RawPoint {
        x: p.x.0 as f64,
        y: p.y.0 as f64,
    };
    distance_to_segment(raw(p), raw(a), raw(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OutlineError;

    fn outline(points: &[(i64, i64)]) -> Result<Outline, OutlineError> {
        Outline::new(points.iter().map(|&(x, y)| Point::new(x, y)).collect())
    }

    #[test]
    fn a_small_dent_is_filled_and_a_small_corner_cut_is_restored() -> Result<(), OutlineError> {
        let dent = outline(&[
            (0, 0),
            (5_000, 90),
            (10_000, 0),
            (10_000, 9_000),
            (0, 9_000),
        ])?;
        let simple = simplify_outward(&dent, Um(100));
        assert_eq!(simple.points().len(), 4);
        assert_eq!(simple.doubled_area(), 2 * 10_000 * 9_000);

        let cut = outline(&[
            (0, 0),
            (9_950, 0),
            (10_000, 50),
            (10_000, 9_000),
            (0, 9_000),
        ])?;
        let simple = simplify_outward(&cut, Um(100));
        assert_eq!(simple.points().len(), 4);
        assert!(simple.contains(Point::new(10_000, 0)));
        Ok(())
    }

    #[test]
    fn details_over_the_tolerance_are_kept() -> Result<(), OutlineError> {
        let notch = outline(&[
            (0, 0),
            (5_000, 900),
            (10_000, 0),
            (10_000, 9_000),
            (0, 9_000),
        ])?;
        assert_eq!(simplify_outward(&notch, Um(100)), notch);
        Ok(())
    }

    #[test]
    fn a_corner_is_not_restored_over_another_part_of_the_piece() -> Result<(), OutlineError> {
        // The tip of a finger reaches into the cut corner of the block below it.
        // The dent in the lower edge can still go.
        let piece = outline(&[
            (0, 0),
            (15_000, 50),
            (30_000, 0),
            (30_000, 20_000),
            (28_000, 20_000),
            (9_900, 9_900),
            (28_000, 15_000),
            (28_000, 2_000),
            (10_000, 2_000),
            (10_000, 9_000),
            (9_000, 10_000),
            (0, 10_000),
        ])?;
        let simple = simplify_outward(&piece, Um(800));
        assert_eq!(simple.points().len(), piece.points().len() - 1);
        assert!(simple.points().contains(&Point::new(10_000, 9_000)));
        assert!(!simple.contains(Point::new(10_000, 10_000)));
        Ok(())
    }
}
