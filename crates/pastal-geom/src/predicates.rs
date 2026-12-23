//! Exact tests on integer points. There is no rounding in this module.

use std::cmp::Ordering;

use crate::Point;

/// Twice the signed area of the triangle `a b c`; positive for a left turn.
pub(crate) fn cross(a: Point, b: Point, c: Point) -> i128 {
    let (abx, aby) = (
        i128::from(b.x.0) - i128::from(a.x.0),
        i128::from(b.y.0) - i128::from(a.y.0),
    );
    let (acx, acy) = (
        i128::from(c.x.0) - i128::from(a.x.0),
        i128::from(c.y.0) - i128::from(a.y.0),
    );
    abx * acy - aby * acx
}

/// Side of `c` seen from the directed line `a b`: `Greater` is left.
pub(crate) fn side(a: Point, b: Point, c: Point) -> Ordering {
    cross(a, b, c).cmp(&0)
}

/// Whether `p` lies on the closed segment `a b`.
pub(crate) fn on_segment(a: Point, b: Point, p: Point) -> bool {
    side(a, b, p) == Ordering::Equal
        && p.x >= a.x.min(b.x)
        && p.x <= a.x.max(b.x)
        && p.y >= a.y.min(b.y)
        && p.y <= a.y.max(b.y)
}

/// Whether the closed segments `a b` and `c d` share at least one point.
pub(crate) fn segments_touch(a: Point, b: Point, c: Point, d: Point) -> bool {
    let (c_side, d_side) = (side(a, b, c), side(a, b, d));
    let (a_side, b_side) = (side(c, d, a), side(c, d, b));
    (opposite(c_side, d_side) && opposite(a_side, b_side))
        || on_segment(a, b, c)
        || on_segment(a, b, d)
        || on_segment(c, d, a)
        || on_segment(c, d, b)
}

fn opposite(a: Ordering, b: Ordering) -> bool {
    a != Ordering::Equal && a == b.reverse()
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn p(x: i64, y: i64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn segments() {
        assert!(segments_touch(p(0, 0), p(4, 4), p(0, 4), p(4, 0)));
        assert!(segments_touch(p(0, 0), p(4, 0), p(4, 0), p(9, 3)));
        assert!(segments_touch(p(0, 0), p(4, 0), p(2, 0), p(9, 0)));
        assert!(!segments_touch(p(0, 0), p(4, 0), p(5, 0), p(9, 0)));
        assert!(!segments_touch(p(0, 0), p(4, 0), p(2, 1), p(2, 9)));
    }

    #[test]
    fn the_largest_coordinates_do_not_overflow() {
        let m = crate::MAX_COORDINATE;
        assert_eq!(side(p(-m, -m), p(m, m), p(m, m - 1)), Ordering::Less);
        assert_eq!(side(p(-m, -m), p(m, m), p(0, 0)), Ordering::Equal);
    }
}
