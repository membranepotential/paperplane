//! Convex polygons: the facets of folded paper, and the cuts, overlaps and
//! moves that folding needs.
//!
//! Invariant: a [`ConvexPolygon`] has at least three corners, no two
//! neighbouring corners closer than [`LENGTH_EPS`], its corners in
//! counter-clockwise order, convexity up to [`LENGTH_EPS`] (no corner turns
//! right by more than that), and an area of at least [`AREA_EPS`]. [`ConvexPolygon::new`] checks all of this,
//! and every operation that makes a new polygon either goes through it or
//! keeps the invariant by construction ([`ConvexPolygon::transformed`]).
//!
//! Corners are in metres, in whatever plane frame the caller works in.

use crate::{AREA_EPS, DVec2, Isometry2, LENGTH_EPS, Line2, PARALLEL_EPS, Side};

/// A convex polygon with its corners in counter-clockwise order.
///
/// Guaranteed by construction: at least three corners, no two neighbouring
/// corners at the same place, convex, and an area above [`AREA_EPS`].
///
/// Facets of folded paper are convex polygons: the sheet is a rectangle, and a
/// straight fold line cuts a convex polygon into two convex polygons.
#[derive(Debug, Clone, PartialEq)]
pub struct ConvexPolygon {
    vertices: Vec<DVec2>,
}

/// Why a list of points is not a [`ConvexPolygon`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PolygonError {
    #[error("a polygon needs at least three distinct corners")]
    TooFewVertices,
    #[error("the polygon has no area")]
    NoArea,
    #[error("the polygon is not convex")]
    NotConvex,
}

/// The two parts of a polygon cut by a line. A part is `None` if the polygon
/// lies entirely on the other side.
#[derive(Debug, Clone, PartialEq)]
pub struct Split {
    pub left: Option<ConvexPolygon>,
    pub right: Option<ConvexPolygon>,
}

impl ConvexPolygon {
    /// Builds a polygon from its corners, given in either turning direction.
    /// Corners that repeat their neighbour (closer than [`LENGTH_EPS`]) are
    /// dropped first; then the corners must make a valid polygon (see the
    /// module documentation), or the error says which rule they break.
    pub fn new(mut vertices: Vec<DVec2>) -> Result<Self, PolygonError> {
        dedup_ring(&mut vertices);
        if vertices.len() < 3 {
            return Err(PolygonError::TooFewVertices);
        }
        let area = signed_area(&vertices);
        if area.abs() < AREA_EPS {
            return Err(PolygonError::NoArea);
        }
        if area < 0.0 {
            vertices.reverse();
        }
        let n = vertices.len();
        let convex = (0..n).all(|i| {
            let (a, b, c) = (vertices[i], vertices[(i + 1) % n], vertices[(i + 2) % n]);
            let (ab, bc) = (b - a, c - b);
            // A right turn by more than the length tolerance breaks convexity.
            ab.perp_dot(bc) >= -LENGTH_EPS * (ab.length() + bc.length())
        });
        if !convex {
            return Err(PolygonError::NotConvex);
        }
        Ok(ConvexPolygon { vertices })
    }

    /// The rectangle with one corner at the origin and the opposite corner at
    /// (`width`, `height`).
    ///
    /// # Panics
    /// If the rectangle has no area.
    pub fn rect(width: f64, height: f64) -> Self {
        ConvexPolygon::new(vec![
            DVec2::ZERO,
            DVec2::new(width, 0.0),
            DVec2::new(width, height),
            DVec2::new(0.0, height),
        ])
        .expect("a rectangle needs a positive width and height")
    }

    /// The corners, counter-clockwise.
    pub fn vertices(&self) -> &[DVec2] {
        &self.vertices
    }

    /// The edges as (start, end), counter-clockwise. The inside is on the left
    /// of every edge.
    pub fn edges(&self) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
        ring_edges(&self.vertices)
    }

    /// The area in m², always at least [`AREA_EPS`].
    pub fn area(&self) -> f64 {
        signed_area(&self.vertices)
    }

    /// The centre of area.
    pub fn centroid(&self) -> DVec2 {
        let weighted: DVec2 = self.edges().map(|(a, b)| (a + b) * a.perp_dot(b)).sum();
        weighted / (6.0 * self.area())
    }

    /// True if `p` lies inside or on the boundary. A point counts as on the
    /// boundary if it lies outside an edge by at most [`LENGTH_EPS`].
    pub fn contains(&self, p: DVec2) -> bool {
        self.edges().all(|(a, b)| {
            let inside = (b - a).perp_dot(p - a);
            // The same test as `inside >= -LENGTH_EPS * length`, but a point
            // strictly inside needs no square root. This is the hot path of
            // the stiffness check, which asks it about a million times.
            inside >= 0.0 || inside >= -LENGTH_EPS * (b - a).length()
        })
    }

    /// Triangles that together cover the polygon. All share the first corner.
    pub fn triangles(&self) -> impl Iterator<Item = [DVec2; 3]> + '_ {
        let first = self.vertices[0];
        self.vertices[1..].windows(2).map(move |pair| [first, pair[0], pair[1]])
    }

    /// Cuts the polygon along `line`. Corners closer to the line than
    /// [`LENGTH_EPS`] go into both parts; a part with less area than
    /// [`AREA_EPS`], or one that is no valid polygon, is `None`.
    pub fn split(&self, line: &Line2) -> Split {
        let mut left = Vec::with_capacity(self.vertices.len() + 2);
        let mut right = Vec::with_capacity(self.vertices.len() + 2);
        for (a, b) in self.edges() {
            let (side_a, side_b) = (line.side(a), line.side(b));
            if side_a != Side::Right {
                left.push(a);
            }
            if side_a != Side::Left {
                right.push(a);
            }
            let crosses = matches!((side_a, side_b), (Side::Left, Side::Right) | (Side::Right, Side::Left));
            if crosses {
                let (da, db) = (line.signed_distance(a), line.signed_distance(b));
                let cut = a + (b - a) * (da / (da - db));
                left.push(cut);
                right.push(cut);
            }
        }
        Split { left: ConvexPolygon::new(left).ok(), right: ConvexPolygon::new(right).ok() }
    }

    /// The part both polygons cover, or `None` if they do not overlap.
    /// Polygons that only touch along an edge or at a corner do not overlap.
    pub fn intersection(&self, other: &ConvexPolygon) -> Option<ConvexPolygon> {
        let mut rest = self.clone();
        for (a, b) in other.edges() {
            let edge = Line2::through(a, b)?;
            rest = rest.split(&edge).left?;
        }
        Some(rest)
    }

    /// True if the polygons share some area.
    pub fn overlaps(&self, other: &ConvexPolygon) -> bool {
        self.intersection(other).is_some()
    }

    /// The part of `line` inside the polygon, as a range of positions along
    /// the line (see [`Line2::param`]). `None` if the line misses the polygon
    /// or only touches it.
    pub fn line_interval(&self, line: &Line2) -> Option<(f64, f64)> {
        let (mut enter, mut exit) = (f64::NEG_INFINITY, f64::INFINITY);
        for (a, b) in self.edges() {
            let inward = (b - a).perp().normalize();
            let distance = inward.dot(line.point() - a);
            let rate = inward.dot(line.dir());
            if rate.abs() < PARALLEL_EPS {
                // Parallel to this edge: either inside for all positions or for none.
                if distance < -LENGTH_EPS {
                    return None;
                }
            } else if rate > 0.0 {
                enter = enter.max(-distance / rate);
            } else {
                exit = exit.min(-distance / rate);
            }
        }
        (exit - enter > LENGTH_EPS).then_some((enter, exit))
    }

    /// The polygon moved by `motion`, still counter-clockwise: a mirror would
    /// turn the order around, so the corners are then reversed.
    pub fn transformed(&self, motion: &Isometry2) -> ConvexPolygon {
        let mut vertices: Vec<DVec2> = self.vertices.iter().map(|&v| motion.apply(v)).collect();
        if motion.is_mirrored() {
            // A mirror turns counter-clockwise into clockwise.
            vertices.reverse();
        }
        ConvexPolygon { vertices }
    }
}

/// The area enclosed by the ring of `vertices`, in m² (shoelace formula):
/// positive for counter-clockwise order, negative for clockwise.
fn signed_area(vertices: &[DVec2]) -> f64 {
    ring_edges(vertices).map(|(a, b)| a.perp_dot(b)).sum::<f64>() / 2.0
}

/// The edges of the closed ring of `vertices` as (start, end): each corner
/// with the next one, and the last corner with the first.
fn ring_edges(vertices: &[DVec2]) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
    let n = vertices.len();
    (0..n).map(move |i| (vertices[i], vertices[(i + 1) % n]))
}

/// Removes corners that coincide with the corner before them, treating the
/// list as a closed ring.
fn dedup_ring(vertices: &mut Vec<DVec2>) {
    vertices.dedup_by(|b, a| a.distance(*b) < LENGTH_EPS);
    while vertices.len() > 1 && vertices[0].distance(vertices[vertices.len() - 1]) < LENGTH_EPS {
        vertices.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn a4() -> ConvexPolygon {
        ConvexPolygon::rect(0.210, 0.297)
    }

    #[test]
    fn rect_has_area_and_centroid() {
        let sheet = a4();
        assert!((sheet.area() - 0.210 * 0.297).abs() < 1e-15);
        assert!(sheet.centroid().distance(DVec2::new(0.105, 0.1485)) < 1e-12);
    }

    #[test]
    fn clockwise_input_is_turned_around() {
        let cw = vec![DVec2::ZERO, DVec2::Y, DVec2::ONE, DVec2::X];
        let polygon = ConvexPolygon::new(cw).unwrap();
        assert!(polygon.area() > 0.0);
    }

    #[test]
    fn bad_input_is_rejected() {
        assert_eq!(ConvexPolygon::new(vec![DVec2::ZERO, DVec2::X]), Err(PolygonError::TooFewVertices));
        assert_eq!(ConvexPolygon::new(vec![DVec2::ZERO, DVec2::X, DVec2::X * 2.0]), Err(PolygonError::NoArea));
        let dart = vec![DVec2::ZERO, DVec2::new(2.0, 0.0), DVec2::new(0.5, 0.5), DVec2::new(0.0, 2.0)];
        assert_eq!(ConvexPolygon::new(dart), Err(PolygonError::NotConvex));
    }

    #[test]
    fn split_through_two_corners_gives_two_triangles() {
        let square = ConvexPolygon::rect(1.0, 1.0);
        let diagonal = Line2::through(DVec2::ZERO, DVec2::ONE).unwrap();
        let Split { left, right } = square.split(&diagonal);
        let (left, right) = (left.unwrap(), right.unwrap());
        assert_eq!(left.vertices().len(), 3);
        assert_eq!(right.vertices().len(), 3);
        assert!((left.area() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn split_along_an_edge_keeps_one_part() {
        let square = ConvexPolygon::rect(1.0, 1.0);
        let bottom = Line2::through(DVec2::ZERO, DVec2::X).unwrap();
        let split = square.split(&bottom);
        assert_eq!(split.left, Some(square));
        assert_eq!(split.right, None);
    }

    #[test]
    fn touching_polygons_do_not_overlap() {
        let a = ConvexPolygon::rect(1.0, 1.0);
        let shift =
            |dx: f64| ConvexPolygon::new(a.vertices().iter().map(|v| *v + DVec2::new(dx, 0.0)).collect()).unwrap();
        assert!(!a.overlaps(&shift(1.0)));
        assert!(a.overlaps(&shift(0.5)));
        assert!((a.intersection(&shift(0.5)).unwrap().area() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn line_interval_of_a_rectangle() {
        let sheet = a4();
        let across = Line2::new(DVec2::new(-1.0, 0.1), DVec2::X).unwrap();
        let (enter, exit) = sheet.line_interval(&across).unwrap();
        assert!((enter - 1.0).abs() < 1e-12 && (exit - 1.210).abs() < 1e-12);
        let outside = Line2::new(DVec2::new(0.0, 0.5), DVec2::X).unwrap();
        assert!(sheet.line_interval(&outside).is_none());
        let along_edge = Line2::new(DVec2::ZERO, DVec2::X).unwrap();
        assert!(sheet.line_interval(&along_edge).is_some());
    }

    /// The fan of triangles covers the polygon once: their areas add up to
    /// its area, and each has the same turning direction as the polygon.
    #[test]
    fn triangles_cover_the_polygon() {
        let hexagon: Vec<DVec2> =
            (0..6).map(|i| DVec2::from_angle(f64::from(i) * std::f64::consts::FRAC_PI_3) * 0.1).collect();
        let polygon = ConvexPolygon::new(hexagon).unwrap();
        let areas: Vec<f64> = polygon.triangles().map(|[a, b, c]| (b - a).perp_dot(c - a) / 2.0).collect();
        assert_eq!(areas.len(), 4);
        assert!(areas.iter().all(|&area| area > 0.0));
        assert!((areas.iter().sum::<f64>() - polygon.area()).abs() < 1e-15);
    }

    /// The boundary belongs to the polygon, up to [`LENGTH_EPS`] outside it.
    #[test]
    fn contains_takes_the_boundary_and_a_hair_beyond() {
        let square = ConvexPolygon::rect(1.0, 1.0);
        assert!(square.contains(DVec2::new(0.5, 0.5)));
        assert!(square.contains(DVec2::new(1.0, 0.3)) && square.contains(DVec2::ONE));
        assert!(square.contains(DVec2::new(1.0 + 0.5 * LENGTH_EPS, 0.3)));
        assert!(!square.contains(DVec2::new(1.0 + 2.0 * LENGTH_EPS, 0.3)));
        assert!(!square.contains(DVec2::new(-0.1, 0.5)));
    }

    #[test]
    fn mirrored_polygon_stays_counter_clockwise() {
        let mirror = Isometry2::reflection(&Line2::new(DVec2::ZERO, DVec2::Y).unwrap());
        let moved = a4().transformed(&mirror);
        assert!((moved.area() - a4().area()).abs() < 1e-15);
        assert!(moved.contains(DVec2::new(-0.1, 0.1)));
    }

    fn any_line() -> impl Strategy<Value = Line2> {
        (-0.1..0.4_f64, -0.1..0.4_f64, 0.0..std::f64::consts::TAU)
            .prop_map(|(x, y, angle)| Line2::new(DVec2::new(x, y), DVec2::from_angle(angle)).unwrap())
    }

    proptest! {
        #[test]
        fn split_keeps_the_area(lines in prop::collection::vec(any_line(), 1..6)) {
            let mut pieces = vec![a4()];
            for line in &lines {
                pieces = pieces
                    .iter()
                    .flat_map(|piece| {
                        let Split { left, right } = piece.split(line);
                        left.into_iter().chain(right)
                    })
                    .collect();
            }
            let total: f64 = pieces.iter().map(ConvexPolygon::area).sum();
            prop_assert!((total - a4().area()).abs() < 1e-10);
        }

        #[test]
        fn split_parts_lie_on_their_side(line in any_line()) {
            let Split { left, right } = a4().split(&line);
            for v in left.iter().flat_map(|p| p.vertices()) {
                prop_assert!(line.signed_distance(*v) > -1e-8);
            }
            for v in right.iter().flat_map(|p| p.vertices()) {
                prop_assert!(line.signed_distance(*v) < 1e-8);
            }
        }

        #[test]
        fn line_interval_matches_split(line in any_line()) {
            let sheet = a4();
            if let Some((enter, exit)) = sheet.line_interval(&line) {
                prop_assert!(sheet.contains(line.at((enter + exit) / 2.0)));
                let Split { left, right } = sheet.split(&line);
                prop_assert!(left.is_some() && right.is_some());
            }
        }

        /// `contains` skips the square root for points strictly inside an
        /// edge; the answer is the one of the plain test, also for points
        /// within a hair of an edge.
        #[test]
        fn contains_answers_as_the_plain_edge_test(
            line in any_line(),
            x in -0.05..0.3_f64,
            y in -0.05..0.35_f64,
            hair in -2e-9..2e-9_f64,
        ) {
            let Some(part) = a4().split(&line).left else { return Ok(()); };
            let plain = |p: DVec2| part.edges().all(|(a, b)| (b - a).perp_dot(p - a) >= -LENGTH_EPS * (b - a).length());
            let (a, b) = part.edges().next().unwrap();
            let near_an_edge = a.lerp(b, 0.5) - (b - a).perp().normalize() * hair;
            for p in [DVec2::new(x, y), near_an_edge] {
                prop_assert_eq!(part.contains(p), plain(p));
            }
        }

        #[test]
        fn intersection_is_no_larger_than_either(a in any_line(), b in any_line()) {
            let (Some(p), Some(q)) = (a4().split(&a).left, a4().split(&b).left) else { return Ok(()); };
            if let Some(both) = p.intersection(&q) {
                prop_assert!(both.area() <= p.area().min(q.area()) + 1e-10);
            }
        }
    }
}
