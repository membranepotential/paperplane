//! The collision check of the shaping stage (decision D9): in the finished
//! shape, no paper may pass through other paper or lie in the same place.
//!
//! The check works on the middle surface of the paper. Layers that lie on
//! each other are one paper thickness apart, so two surfaces that come closer
//! than half a thickness collide. Close to the edges of a facet the model is
//! not exact (a crease is a sharp line here, on real paper a rounded strip),
//! so the surfaces are compared only a margin away from the facet's edges.
//! What happens inside the margin along a crease is decided in `shape` from
//! the order of the layers: paper that lies on a flap at its crease is in
//! the way of the flap.

use paper_geom::{ConvexPolygon, DVec2, DVec3, LENGTH_EPS, Line2};

use super::joint::{Root, Turn};

/// Two layers of paper collide if their middle surfaces come closer than
/// this many paper thicknesses. Layers lying on each other are a whole
/// thickness apart, so a half tells the two cases apart with equal room for
/// rounding on both sides.
const MIN_GAP_IN_THICKNESSES: f64 = 0.5;

/// A facet is compared with other paper only this many thicknesses inside
/// its own edges. The model places a flap about one straight axis, which is
/// off by up to the thickness of the stack near a crease; two thicknesses
/// cover that for the stacks of ordinary planes and stay far below anything
/// visible.
pub(super) const EDGE_MARGIN_IN_THICKNESSES: f64 = 2.0;

/// A flat convex piece of the paper's middle surface in space.
#[derive(Debug, Clone)]
pub(super) struct Sheet {
    /// Sheets of one rigid body are never compared: they lie stacked as in
    /// the flat packet.
    pub body: usize,
    corners: Vec<DVec3>,
    /// `None` if the corners span no area.
    normal: Option<DVec3>,
    min: DVec3,
    max: DVec3,
}

impl Sheet {
    pub fn new(body: usize, corners: Vec<DVec3>) -> Self {
        let n = corners.len();
        // Newell's method: the area vector of a closed polygon in space.
        let area: DVec3 = (0..n).map(|i| corners[i].cross(corners[(i + 1) % n])).sum();
        let (min, max) = corners
            .iter()
            .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(lo, hi), &corner| (lo.min(corner), hi.max(corner)));
        Sheet { body, normal: area.try_normalize(), corners, min, max }
    }

    fn edges(&self) -> impl Iterator<Item = (DVec3, DVec3)> + '_ {
        let n = self.corners.len();
        (0..n).map(move |i| (self.corners[i], self.corners[(i + 1) % n]))
    }

    /// True if `point`, which lies in the plane of the sheet, lies inside it.
    fn holds(&self, normal: DVec3, point: DVec3) -> bool {
        self.edges().all(|(a, b)| normal.cross(b - a).dot(point - a) >= 0.0)
    }
}

/// The positions of the first two sheets of different bodies that collide, if any.
pub(super) fn find_collision(sheets: &[Sheet], thickness: f64) -> Option<(usize, usize)> {
    let reach = MIN_GAP_IN_THICKNESSES * thickness;
    sheets.iter().enumerate().find_map(|(i, a)| {
        let hit = sheets[i + 1..].iter().position(|b| a.body != b.body && closer_than(a, b, reach))?;
        Some((i, i + 1 + hit))
    })
}

/// True if some point of `a` lies closer than `reach` to some point of `b`.
fn closer_than(a: &Sheet, b: &Sheet, reach: f64) -> bool {
    let apart = (a.min - b.max).max(b.min - a.max).max_element() >= reach;
    if apart {
        return false;
    }
    passes_through(a, b)
        || passes_through(b, a)
        || corner_near_face(a, b, reach)
        || corner_near_face(b, a, reach)
        || a.edges().any(|(p, q)| b.edges().any(|(r, s)| segment_distance(p, q, r, s) < reach))
}

/// True if an edge of `a` crosses the plane of `b` inside `b`.
fn passes_through(a: &Sheet, b: &Sheet) -> bool {
    let Some(normal) = b.normal else { return false };
    let height = |point: DVec3| normal.dot(point - b.corners[0]);
    a.edges().any(|(p, q)| {
        let (hp, hq) = (height(p), height(q));
        (hp < 0.0) != (hq < 0.0) && b.holds(normal, p + (q - p) * (hp / (hp - hq)))
    })
}

/// True if a corner of `a` lies closer than `reach` above or below the
/// inside of `b`.
fn corner_near_face(a: &Sheet, b: &Sheet, reach: f64) -> bool {
    let Some(normal) = b.normal else { return false };
    a.corners.iter().any(|&corner| {
        let height = normal.dot(corner - b.corners[0]);
        height.abs() < reach && b.holds(normal, corner - normal * height)
    })
}

/// The smallest distance between the segments `p`–`q` and `r`–`s`.
fn segment_distance(p: DVec3, q: DVec3, r: DVec3, s: DVec3) -> f64 {
    let (d1, d2, between) = (q - p, s - r, p - r);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(between));
    // Positions along the two segments, each from 0 to 1, of the closest points.
    let (along1, along2);
    if a <= f64::MIN_POSITIVE && e <= f64::MIN_POSITIVE {
        (along1, along2) = (0.0, 0.0);
    } else if a <= f64::MIN_POSITIVE {
        (along1, along2) = (0.0, (f / e).clamp(0.0, 1.0));
    } else {
        let c = d1.dot(between);
        if e <= f64::MIN_POSITIVE {
            (along1, along2) = ((-c / a).clamp(0.0, 1.0), 0.0);
        } else {
            let b = d1.dot(d2);
            let denominator = a * e - b * b;
            // Parallel segments: any point of the first will do.
            let first = if denominator > 0.0 { ((b * f - c * e) / denominator).clamp(0.0, 1.0) } else { 0.0 };
            let second = (b * first + f) / e;
            if second < 0.0 {
                (along1, along2) = ((-c / a).clamp(0.0, 1.0), 0.0);
            } else if second > 1.0 {
                (along1, along2) = (((b - c) / a).clamp(0.0, 1.0), 1.0);
            } else {
                (along1, along2) = (first, second);
            }
        }
    }
    (p + d1 * along1).distance(r + d2 * along2)
}

/// The line of a joint, moved by `distance` into its flap.
pub(super) fn beside_crease(turn: &Turn, distance: f64) -> Option<Line2> {
    let into_flap = turn.line.left_normal() * if turn.left { distance } else { -distance };
    Line2::new(turn.line.point() + into_flap, turn.line.dir())
}

/// A point just beside the crease of `root`, on the flap, that `outline`
/// covers. `beside` is the joint's line moved a little into the flap.
pub(super) fn covered_point(beside: &Line2, root: &Root, outline: &ConvexPolygon) -> Option<DVec2> {
    let (enter, exit) = outline.line_interval(beside)?;
    let (from, to) = (enter.max(root.from), exit.min(root.to));
    (to - from > LENGTH_EPS).then(|| beside.at((from + to) / 2.0))
}

/// The polygon made smaller by `margin` on every side. `None` if nothing is left.
pub(super) fn inset(outline: &ConvexPolygon, margin: f64) -> Option<ConvexPolygon> {
    outline.edges().try_fold(outline.clone(), |rest, (a, b)| {
        // The inside lies on the left of every edge.
        let edge = Line2::through(a, b)?;
        let moved = Line2::new(edge.point() + edge.left_normal() * margin, edge.dir())?;
        rest.split(&moved).left
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: f64 = 1e-4;

    /// A square of side 0.1 in the plane `z = height`, shifted along x.
    fn floor(body: usize, x: f64, height: f64) -> Sheet {
        let corners = [(0.0, 0.0), (0.1, 0.0), (0.1, 0.1), (0.0, 0.1)].map(|(u, v)| DVec3::new(x + u, v, height));
        Sheet::new(body, corners.to_vec())
    }

    /// A square of side 0.1 standing in the plane `x = at`, from `z = foot` upward.
    fn wall(body: usize, at: f64, foot: f64) -> Sheet {
        let corners = [(0.0, 0.0), (0.1, 0.0), (0.1, 0.1), (0.0, 0.1)].map(|(v, w)| DVec3::new(at, v, foot + w));
        Sheet::new(body, corners.to_vec())
    }

    #[test]
    fn stacked_layers_do_not_collide() {
        let layers = [floor(0, 0.0, 0.5 * T), floor(1, 0.03, 1.5 * T)];
        assert_eq!(find_collision(&layers, T), None);
    }

    #[test]
    fn two_layers_in_the_same_place_collide() {
        let layers = [floor(0, 0.0, 0.5 * T), floor(1, 0.03, 0.9 * T)];
        assert_eq!(find_collision(&layers, T), Some((0, 1)));
        // One inside the other, with no edges near each other.
        let small = [(0.04, 0.04), (0.06, 0.04), (0.05, 0.06)].map(|(x, y)| DVec3::new(x, y, 0.0));
        let inside = [floor(0, 0.0, 0.0), Sheet::new(1, small.to_vec())];
        assert_eq!(find_collision(&inside, T), Some((0, 1)));
        // Sheets of one body are never compared.
        let same_body = [floor(0, 0.0, 0.5 * T), floor(0, 0.03, 0.9 * T)];
        assert_eq!(find_collision(&same_body, T), None);
    }

    #[test]
    fn a_wall_through_a_floor_collides() {
        let crossing = [floor(0, 0.0, 0.0), wall(1, 0.05, -0.05)];
        assert_eq!(find_collision(&crossing, T), Some((0, 1)));
        // A wall that ends a thickness above the floor does not.
        let above = [floor(0, 0.0, 0.0), wall(1, 0.05, T)];
        assert_eq!(find_collision(&above, T), None);
    }

    #[test]
    fn neighbours_do_not_collide() {
        // Next to each other in one plane, a margin apart on both sides.
        let side_by_side = [floor(0, 0.0, 0.0), floor(1, 0.1 + 4.0 * T, 0.0)];
        assert_eq!(find_collision(&side_by_side, T), None);
    }

    #[test]
    fn segment_distances() {
        let (o, x, y, z) = (DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::Z);
        // Crossing above each other.
        assert!((segment_distance(-x, x, z - y, z + y) - 1.0).abs() < 1e-12);
        // Parallel.
        assert!((segment_distance(o, x, y, x + y) - 1.0).abs() < 1e-12);
        // End to end.
        assert!((segment_distance(o, x, x * 3.0, x * 4.0) - 2.0).abs() < 1e-12);
        // A point and a segment.
        assert!((segment_distance(y, y, -x, x) - 1.0).abs() < 1e-12);
    }
}
