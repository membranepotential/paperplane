//! Plane geometry on the flat paper and in a panel's own 2D frame: the
//! frame itself ([`PanelFrame`]), boxes to skip polygons that cannot meet,
//! distances to a convex outline, and cutting convex polygons along others.
//! Pure functions of their arguments; everything here is in metres.

use glam::DMat2;
use paper_fold::Panel;
use paper_geom::{ConvexPolygon, DVec2, DVec3, LENGTH_EPS, Line2};

/// A 2D frame in a panel's plane, for cutting its faces.
#[derive(Debug, Clone, Copy)]
pub(super) struct PanelFrame {
    pub(super) origin: DVec3,
    pub(super) u: DVec3,
    pub(super) v: DVec3,
}

impl PanelFrame {
    pub(super) fn new(panel: &Panel) -> Self {
        let outline = panel.outline();
        let u = (outline[1] - outline[0]).normalize();
        PanelFrame { origin: outline[0], u, v: panel.normal().cross(u) }
    }

    /// A point of the panel's plane in its 2D frame. Counter-clockwise seen
    /// from the normal stays counter-clockwise.
    pub(super) fn flat(&self, point: DVec3) -> DVec2 {
        let d = point - self.origin;
        DVec2::new(d.dot(self.u), d.dot(self.v))
    }

    /// A point anywhere in this frame: its place in the panel's plane, and
    /// its height along the panel's normal.
    pub(super) fn seen(&self, point: DVec3) -> DVec3 {
        let d = point - self.origin;
        DVec3::new(d.dot(self.u), d.dot(self.v), d.dot(self.u.cross(self.v)))
    }

    /// A polygon in the frame `from` of a panel parallel to this one, in
    /// this frame.
    pub(super) fn carried(&self, from: &PanelFrame, polygon: &ConvexPolygon) -> Option<ConvexPolygon> {
        let corners =
            polygon.vertices().iter().map(|point| self.flat(from.origin + from.u * point.x + from.v * point.y));
        ConvexPolygon::new(corners.collect()).ok()
    }

    /// A polygon on the paper of `panel`, the panel this frame belongs to,
    /// in the frame. Folding keeps lengths, so the map is a turn, perhaps
    /// mirrored, and a shift; three corners of the panel fix it.
    pub(super) fn paper_polygon(&self, panel: &Panel, polygon: &ConvexPolygon) -> Option<ConvexPolygon> {
        let (paper, outline) = (panel.paper_points(), panel.outline());
        let spread = |i: usize| (paper[1] - paper[0]).perp_dot(paper[i] - paper[0]).abs();
        let far = (2..paper.len()).max_by(|&i, &j| spread(i).total_cmp(&spread(j)))?;
        // The frame starts at the panel's first corner.
        let from = DMat2::from_cols(paper[1] - paper[0], paper[far] - paper[0]);
        let to = DMat2::from_cols(self.flat(outline[1]), self.flat(outline[far]));
        let turn = to * from.inverse();
        ConvexPolygon::new(polygon.vertices().iter().map(|&point| turn * (point - paper[0])).collect()).ok()
    }
}

/// The lines through the sides of a convex polygon, counter-clockwise, for
/// [`distance_outside`].
pub(super) fn sides(polygon: &ConvexPolygon) -> Vec<Line2> {
    polygon.edges().filter_map(|(a, b)| Line2::through(a, b)).collect()
}

/// Distance from `point` to the outside of a convex polygon with these
/// [`sides`], 0 inside it: the largest distance beyond one of its sides.
/// Near a corner this is a little less than the true distance, which only
/// rounds the corner of the darkened band.
pub(super) fn distance_outside(sides: &[Line2], point: DVec2) -> f64 {
    sides.iter().map(|side| -side.signed_distance(point)).fold(0.0, f64::max)
}

/// `polygon` grown outward by `by` on every side.
pub(super) fn widened(polygon: &ConvexPolygon, by: f64) -> Option<ConvexPolygon> {
    let vertices = polygon.vertices();
    let n = vertices.len();
    // Edges run counter-clockwise, so the outward normal is on the right.
    let outward = |i: usize| -(vertices[(i + 1) % n] - vertices[i]).normalize().perp();
    let grown = (0..n).map(|i| {
        let (before, after) = (outward((i + n - 1) % n), outward(i));
        // The corner moves along the bisector so both edges move by `by`.
        vertices[i] + (before + after) * by / (1.0 + before.dot(after)).max(0.1)
    });
    ConvexPolygon::new(grown.collect()).ok()
}

/// Cuts each piece that overlaps `outline` into the part inside it and
/// convex parts outside it. A piece that does not overlap stays whole, so
/// pieces multiply only where layers actually overlap.
///
/// The hot loop of [`super::Stacking::analyse`]: the lines through the
/// outline's sides are worked out once, and a piece that stays whole is
/// moved, not put into a vector of its own.
pub(super) fn cut_along(pieces: Vec<ConvexPolygon>, outline: &ConvexPolygon) -> Vec<ConvexPolygon> {
    let outline_box = Box2::around(outline.vertices());
    let edges: Vec<Line2> = outline.edges().filter_map(|(a, b)| Line2::through(a, b)).collect();
    let mut cut = Vec::with_capacity(pieces.len());
    for piece in pieces {
        if !outline_box.overlaps(&Box2::around(piece.vertices())) || !crosses(&piece, &edges) {
            cut.push(piece);
            continue;
        }
        let mut parts = Vec::new();
        let mut rest = Some(piece.clone());
        for edge in &edges {
            let split = rest.as_ref().map(|rest| rest.split(edge));
            rest = split.and_then(|split| {
                parts.extend(split.right);
                split.left
            });
        }
        match rest {
            Some(rest) if !parts.is_empty() => {
                cut.extend(parts);
                cut.push(rest);
            }
            _ => cut.push(piece),
        }
    }
    cut
}

/// True if the outline with these side `edges` cuts `piece`: the piece is
/// neither wholly inside nor wholly beyond one side. Most pieces are one or
/// the other, and this test allocates nothing.
fn crosses(piece: &ConvexPolygon, edges: &[Line2]) -> bool {
    let mut inside = true;
    for edge in edges {
        let distances = piece.vertices().iter().map(|&v| edge.signed_distance(v));
        let (low, high) = distances.fold((f64::MAX, f64::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
        if high <= LENGTH_EPS {
            return false;
        }
        inside &= low >= -LENGTH_EPS;
    }
    !inside
}

/// Barycentric coordinates of `point` in the 2D triangle `t`.
pub(super) fn barycentric(t: [DVec2; 3], point: DVec2) -> [f64; 3] {
    let area = (t[1] - t[0]).perp_dot(t[2] - t[0]);
    let b = (point - t[0]).perp_dot(t[2] - t[0]) / area;
    let c = (t[1] - t[0]).perp_dot(point - t[0]) / area;
    [1.0 - b - c, b, c]
}

/// The ends of an edge in paper coordinates.
pub(super) fn paper_edge(panel: &Panel, edge: usize) -> (DVec2, DVec2) {
    let points = panel.paper_points();
    (points[edge], points[(edge + 1) % points.len()])
}

pub(super) fn paper_centre(panel: &Panel) -> DVec2 {
    panel.paper_points().iter().sum::<DVec2>() / panel.paper_points().len() as f64
}

/// An axis-aligned box around 2D points, to skip polygons that cannot meet.
#[derive(Debug, Clone, Copy)]
pub(super) struct Box2 {
    min: DVec2,
    max: DVec2,
}

impl Box2 {
    pub(super) fn around(points: &[DVec2]) -> Self {
        let start = Box2 { min: DVec2::splat(f64::INFINITY), max: DVec2::splat(f64::NEG_INFINITY) };
        points.iter().fold(start, |b, &p| Box2 { min: b.min.min(p), max: b.max.max(p) })
    }

    /// True if `point` lies inside or on the boundary.
    pub(super) fn contains(&self, point: DVec2) -> bool {
        (self.min.x..=self.max.x).contains(&point.x) && (self.min.y..=self.max.y).contains(&point.y)
    }

    /// True if the boxes share more than a boundary.
    pub(super) fn overlaps(&self, other: &Box2) -> bool {
        self.min.x < other.max.x && other.min.x < self.max.x && self.min.y < other.max.y && other.min.y < self.max.y
    }
}
