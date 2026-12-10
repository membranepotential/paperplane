//! Which polygons touch or share area: a quick test on bounding rectangles
//! that rules out most pairs, a sweep that finds the pairs worth testing,
//! and the exact test for two convex polygons.
//!
//! Every rule that asks "does this paper lie on that paper" or "are these
//! two facets neighbours" goes through these, in packet or in paper
//! coordinates alike.

use paper_geom::{ConvexPolygon, DVec2, LENGTH_EPS, Line2, Side};

/// The smallest rectangle along the coordinate axes that holds a polygon.
/// Two polygons whose rectangles lie apart share neither area nor an edge,
/// which saves the exact test for most pairs of facets.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bounds {
    min: DVec2,
    max: DVec2,
}

impl Bounds {
    pub fn of(polygon: &ConvexPolygon) -> Self {
        Bounds::around(polygon.vertices().iter().copied())
    }

    /// The smallest rectangle that holds all the points.
    pub fn around(points: impl IntoIterator<Item = DVec2>) -> Self {
        let none = (DVec2::INFINITY, DVec2::NEG_INFINITY);
        let (min, max) = points.into_iter().fold(none, |(lo, hi), point| (lo.min(point), hi.max(point)));
        Bounds { min, max }
    }

    /// True if the rectangles overlap or touch.
    pub fn touches(&self, other: &Bounds) -> bool {
        self.within(other, LENGTH_EPS)
    }

    /// True if the rectangles lie at most `gap` apart along each axis.
    pub fn within(&self, other: &Bounds, gap: f64) -> bool {
        (self.min - other.max).max_element() <= gap && (other.min - self.max).max_element() <= gap
    }

    /// True if the rectangles share some area.
    pub fn overlaps(&self, other: &Bounds) -> bool {
        (self.min - other.max).max_element() < -LENGTH_EPS && (other.min - self.max).max_element() < -LENGTH_EPS
    }
}

/// Calls `found` with the positions of every two rectangles that touch or
/// overlap, the lower position first.
///
/// The rectangles are sorted along one axis and each is compared only with
/// those that begin before it ends. Facets on the sheet lie side by side, so
/// the cost grows about in step with their number, not with its square.
/// Rectangles that all lie on each other, as the layers of a pile do on the
/// packet, are still compared each with each.
pub(crate) fn for_touching(bounds: &[Bounds], mut found: impl FnMut(usize, usize)) {
    // Sweep along the axis on which the rectangles are short compared with
    // the whole: long strips side by side all overlap along their length.
    let all = Bounds::around(bounds.iter().flat_map(|b| [b.min, b.max]));
    let lengths: DVec2 = bounds.iter().map(|b| b.max - b.min).sum();
    let share = lengths / (all.max - all.min).max(DVec2::splat(LENGTH_EPS));
    let along = |point: DVec2| if share.x <= share.y { point.x } else { point.y };
    let mut order: Vec<usize> = (0..bounds.len()).collect();
    order.sort_by(|&a, &b| along(bounds[a].min).total_cmp(&along(bounds[b].min)));
    for (at, &first) in order.iter().enumerate() {
        for &second in &order[at + 1..] {
            if along(bounds[second].min) - along(bounds[first].max) > LENGTH_EPS {
                break;
            }
            if bounds[first].touches(&bounds[second]) {
                found(first.min(second), first.max(second));
            }
        }
    }
}

/// The lines of a polygon's edges. The inside is on the left of each.
pub(crate) fn edge_lines(outline: &ConvexPolygon) -> Vec<Line2> {
    outline.edges().filter_map(|(a, b)| Line2::through(a, b)).collect()
}

/// True if two convex polygons share some area. Each is given with the
/// lines of its edges. Polygons that only touch do not overlap.
///
/// Two convex polygons lie apart exactly if an edge of one has the other
/// polygon on its outer side.
pub(crate) fn overlap(a: (&ConvexPolygon, &[Line2]), b: (&ConvexPolygon, &[Line2])) -> bool {
    let apart = |(_, edges): (&ConvexPolygon, &[Line2]), (other, _): (&ConvexPolygon, &[Line2])| {
        edges.iter().any(|edge| other.vertices().iter().all(|&corner| edge.side(corner) != Side::Left))
    };
    !apart(a, b) && !apart(b, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> ConvexPolygon {
        ConvexPolygon::new(vec![
            DVec2::new(x, y),
            DVec2::new(x + width, y),
            DVec2::new(x + width, y + height),
            DVec2::new(x, y + height),
        ])
        .unwrap()
    }

    #[test]
    fn touching_polygons_do_not_overlap() {
        let lines = |polygon: &ConvexPolygon| edge_lines(polygon);
        let (a, b, c) = (rect(0.0, 0.0, 0.1, 0.1), rect(0.1, 0.0, 0.1, 0.1), rect(0.05, 0.05, 0.1, 0.1));
        assert!(!overlap((&a, &lines(&a)), (&b, &lines(&b))));
        assert!(overlap((&a, &lines(&a)), (&c, &lines(&c))));
        assert!(overlap((&c, &lines(&c)), (&b, &lines(&b))));
    }
}
