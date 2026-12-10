//! Triangles for one convex polygon and the points inside it: the
//! constrained Delaunay triangulation, whose constrained edges are the edges
//! of the polygon.
//!
//! The polygon is first cut into ears, then every inner point is inserted
//! and the edges are flipped until each triangle's circumcircle holds no
//! neighbour (Lawson's algorithm). The polygon edges are never flipped, so
//! the triangles cover the polygon exactly.

use std::collections::BTreeMap;

use paper_geom::DVec2;

/// Orientations and circle tests closer to zero than this share of the
/// polygon's size (squared, or to the fourth for circles) count as zero.
/// Points of the mesh lie a sizeable share of a mesh edge apart; only
/// rounding comes this close.
const DEGENERATE: f64 = 1e-12;

/// The triangles that cover the convex polygon `outline` and have the points
/// `inside` as further corners, counter-clockwise, as indices into `outline`
/// followed by `inside`. `outline` lists the corners in order, either way
/// round, and may hold further points on its edges. `None` if the outline
/// spans no area.
pub(super) fn triangulate(outline: &[DVec2], inside: &[DVec2]) -> Option<Vec<[usize; 3]>> {
    let points: Vec<DVec2> = outline.iter().chain(inside).copied().collect();
    let low = points.iter().fold(DVec2::INFINITY, |a, &p| a.min(p));
    let high = points.iter().fold(DVec2::NEG_INFINITY, |a, &p| a.max(p));
    let size = (high - low).max_element();
    let mut mesh = Triangles {
        points: &points,
        triangles: Vec::new(),
        edges: BTreeMap::new(),
        flat: DEGENERATE * size * size,
        round: DEGENERATE * size.powi(4),
    };
    let signed_area: f64 = (0..outline.len()).map(|i| outline[i].perp_dot(outline[(i + 1) % outline.len()])).sum();
    if signed_area.abs() <= 2.0 * mesh.flat {
        return None;
    }
    let mut ring: Vec<usize> = (0..outline.len()).collect();
    if signed_area < 0.0 {
        ring.reverse();
    }
    mesh.cut_ears(ring)?;
    let mut pending: Vec<(usize, usize)> = mesh.edges.keys().copied().collect();
    mesh.flip_all(&mut pending);
    for point in outline.len()..points.len() {
        mesh.insert(point)?;
    }
    Some(mesh.triangles)
}

struct Triangles<'a> {
    points: &'a [DVec2],
    /// Counter-clockwise.
    triangles: Vec<[usize; 3]>,
    /// Each directed edge `(a, b)` of a triangle, to the triangle.
    edges: BTreeMap<(usize, usize), usize>,
    /// [`DEGENERATE`] scaled to the polygon, m² and m⁴.
    flat: f64,
    round: f64,
}

impl Triangles<'_> {
    /// Twice the signed area of `a b c`: positive if counter-clockwise.
    fn orient(&self, a: usize, b: usize, c: usize) -> f64 {
        let p = self.points;
        (p[b] - p[a]).perp_dot(p[c] - p[a])
    }

    /// Positive if `d` lies inside the circle through the counter-clockwise
    /// triangle `a b c`.
    fn in_circle(&self, a: usize, b: usize, c: usize, d: usize) -> f64 {
        let p = self.points;
        let [u, v, w] = [p[a] - p[d], p[b] - p[d], p[c] - p[d]];
        u.length_squared() * v.perp_dot(w) - v.length_squared() * u.perp_dot(w) + w.length_squared() * u.perp_dot(v)
    }

    fn set(&mut self, index: usize, triangle: [usize; 3]) {
        if index == self.triangles.len() {
            self.triangles.push(triangle);
        } else {
            // An edge that a neighbour took over in the same change stays.
            let old = self.triangles[index];
            for k in 0..3 {
                let edge = (old[k], old[(k + 1) % 3]);
                if self.edges.get(&edge) == Some(&index) {
                    self.edges.remove(&edge);
                }
            }
            self.triangles[index] = triangle;
        }
        for k in 0..3 {
            self.edges.insert((triangle[k], triangle[(k + 1) % 3]), index);
        }
    }

    /// Cuts the counter-clockwise convex `ring` into triangles, one corner
    /// that turns at a real angle at a time. The new edge of an ear must not
    /// run along the outline through a further point of it, which happens
    /// where the rest of the ring lies on one line.
    fn cut_ears(&mut self, mut ring: Vec<usize>) -> Option<()> {
        while ring.len() > 3 {
            let n = ring.len();
            let ear = (0..n).find(|&k| {
                let (prev, next) = (ring[(k + n - 1) % n], ring[(k + 1) % n]);
                let chord = self.points[next] - self.points[prev];
                let on_chord = |&w: &usize| {
                    let t = chord.dot(self.points[w] - self.points[prev]);
                    w != prev
                        && w != next
                        && self.orient(prev, next, w).abs() <= self.flat
                        && t > 0.0
                        && t < chord.length_squared()
                };
                self.orient(prev, ring[k], next) > self.flat && !ring.iter().any(on_chord)
            })?;
            self.set(self.triangles.len(), [ring[(ear + n - 1) % n], ring[ear], ring[(ear + 1) % n]]);
            ring.remove(ear);
        }
        (self.orient(ring[0], ring[1], ring[2]) > self.flat)
            .then(|| self.set(self.triangles.len(), [ring[0], ring[1], ring[2]]))
    }

    /// Flips edges from `pending` until every inner edge is locally Delaunay.
    fn flip_all(&mut self, pending: &mut Vec<(usize, usize)>) {
        while let Some((a, b)) = pending.pop() {
            let (Some(&first), Some(&second)) = (self.edges.get(&(a, b)), self.edges.get(&(b, a))) else {
                // An edge of the polygon, or one that a flip removed.
                continue;
            };
            let c = opposite(self.triangles[first], a, b);
            let d = opposite(self.triangles[second], b, a);
            // `a d b c` is the quadrilateral, counter-clockwise; the new
            // edge `c d` must cross the old one.
            let convex = self.orient(a, d, c) > self.flat && self.orient(d, b, c) > self.flat;
            if convex && self.in_circle(a, b, c, d) > self.round {
                self.set(first, [a, d, c]);
                self.set(second, [d, b, c]);
                pending.extend([(a, d), (d, b), (b, c), (c, a)]);
            }
        }
    }

    /// Inserts `point`, which lies inside the polygon, and restores the
    /// Delaunay property around it. `None` if it lies on the polygon's edge
    /// or outside.
    fn insert(&mut self, point: usize) -> Option<()> {
        let (index, sides) = self.triangles.iter().enumerate().find_map(|(index, &[a, b, c])| {
            let sides = [self.orient(a, b, point), self.orient(b, c, point), self.orient(c, a, point)];
            sides.iter().all(|&s| s >= -self.flat).then_some((index, sides))
        })?;
        let [a, b, c] = self.triangles[index];
        let mut pending = Vec::new();
        match sides.iter().position(|&s| s.abs() <= self.flat) {
            None => {
                self.set(index, [a, b, point]);
                self.set(self.triangles.len(), [b, c, point]);
                self.set(self.triangles.len(), [c, a, point]);
                pending.extend([(a, b), (b, c), (c, a)]);
            }
            Some(edge) => {
                // On an edge: split the two triangles that share it.
                let corners = [a, b, c];
                let (from, to, apex) = (corners[edge], corners[(edge + 1) % 3], corners[(edge + 2) % 3]);
                let other = *self.edges.get(&(to, from))?;
                let far = opposite(self.triangles[other], to, from);
                self.set(index, [from, point, apex]);
                self.set(self.triangles.len(), [point, to, apex]);
                self.set(other, [to, point, far]);
                self.set(self.triangles.len(), [point, from, far]);
                pending.extend([(to, apex), (apex, from), (from, far), (far, to)]);
            }
        }
        self.flip_all(&mut pending);
        Some(())
    }
}

/// The corner of `triangle` that is neither `a` nor `b`.
fn opposite(triangle: [usize; 3], a: usize, b: usize) -> usize {
    triangle.into_iter().find(|&k| k != a && k != b).expect("a triangle has three corners")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(points: &[DVec2], triangle: [usize; 3]) -> f64 {
        let [a, b, c] = triangle.map(|k| points[k]);
        (b - a).perp_dot(c - a) / 2.0
    }

    #[test]
    fn a_square_with_edge_points_and_a_lattice_inside_is_covered_once() {
        // Clockwise, with points on two of its edges.
        let outline = [
            DVec2::new(0.0, 0.0),
            DVec2::new(0.0, 1.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(1.0, 0.5),
            DVec2::new(1.0, 0.0),
            DVec2::new(0.5, 0.0),
        ];
        let inside: Vec<DVec2> =
            (1..4).flat_map(|i| (1..4).map(move |j| DVec2::new(i as f64 * 0.25, j as f64 * 0.25))).collect();
        let triangles = triangulate(&outline, &inside).unwrap();
        let points: Vec<DVec2> = outline.iter().chain(&inside).copied().collect();
        // Euler: a triangulated polygon with b points on its boundary and i
        // inside has 2i + b − 2 triangles.
        assert_eq!(triangles.len(), 2 * inside.len() + outline.len() - 2);
        let total: f64 = triangles.iter().map(|&t| area(&points, t)).sum();
        assert!((total - 1.0).abs() < 1e-12, "{total}");
        assert!(triangles.iter().all(|&t| area(&points, t) > 1e-3), "no slivers: {triangles:?}");
    }

    #[test]
    fn a_polygon_without_area_has_no_triangles() {
        let line = [DVec2::ZERO, DVec2::X, DVec2::X * 2.0];
        assert!(triangulate(&line, &[]).is_none());
    }
}
