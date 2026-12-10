//! Which facets are joined on the sheet: two facets that share a stretch
//! of an edge in paper coordinates, wherever the folds put them. A fold
//! never tears paper (D8), so these pairs are where the paper goes on from
//! one facet to the next, across a crease or a cut that a step made.
//!
//! Also the groups that such links connect, for flaps, the halves of a
//! reverse fold and the layers of a pile.

use paper_geom::{ConvexPolygon, DVec2, LENGTH_EPS, Line2, Side};

use crate::Facet;
use crate::overlap::{Bounds, for_touching};

/// Two facets that share an edge on the sheet.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Joined {
    /// Positions in the list of outlines, `lower < upper`.
    pub lower: usize,
    pub upper: usize,
    /// The shared segment, in paper coordinates.
    pub edge: (DVec2, DVec2),
}

/// Every two of the outlines (in paper coordinates) that share an edge.
pub(crate) fn joined_pairs<'a>(outlines: impl IntoIterator<Item = &'a ConvexPolygon>) -> Vec<Joined> {
    let outlines: Vec<&ConvexPolygon> = outlines.into_iter().collect();
    let bounds: Vec<Bounds> = outlines.iter().map(|outline| Bounds::of(outline)).collect();
    let mut joined = Vec::new();
    for_touching(&bounds, |lower, upper| {
        if let Some(edge) = shared_edge(outlines[lower], outlines[upper]) {
            joined.push(Joined { lower, upper, edge });
        }
    });
    joined
}

/// The rectangle of each facet on the sheet, for [`may_share_edge`].
pub(crate) fn sheet_bounds(facets: &[Facet]) -> Vec<Bounds> {
    facets.iter().map(|facet| Bounds::of(&facet.outline)).collect()
}

/// How far apart, along each axis, [`may_share_edge`] lets the rectangles
/// of two facets on the sheet lie.
///
/// Why this changes no result of [`shared_edge`]: it accepts two edges only
/// if both ends of one lie less than [`LENGTH_EPS`] from the line of the
/// other and the two overlap along that line. A point of the overlap on the
/// one edge then lies less than [`LENGTH_EPS`] from a point of the other
/// edge, so the two rectangles lie less than [`LENGTH_EPS`] apart along
/// each axis. The second [`LENGTH_EPS`] is room for rounding, which on a
/// sheet of a metre is about a million times smaller. So the test never
/// drops a pair that [`shared_edge`] accepts.
const SHARED_EDGE_GAP: f64 = 2.0 * LENGTH_EPS;

/// False only for two facets that cannot share an edge, by their
/// rectangles on the sheet, see [`SHARED_EDGE_GAP`]. It saves the exact
/// test where facets pile up on the packet but lie far apart on the sheet.
pub(crate) fn may_share_edge(a: &Bounds, b: &Bounds) -> bool {
    a.within(b, SHARED_EDGE_GAP)
}

/// The segment that two facets share on the sheet, in paper coordinates.
pub(crate) fn shared_edge(a: &ConvexPolygon, b: &ConvexPolygon) -> Option<(DVec2, DVec2)> {
    for (a1, a2) in a.edges() {
        let length = a1.distance(a2);
        let along = (a2 - a1) / length;
        for (b1, b2) in b.edges() {
            // Neighbouring counter-clockwise polygons run along a shared
            // edge in opposite directions.
            let opposite = (b2 - b1).dot(along) < 0.0;
            let on_line = |p: DVec2| along.perp_dot(p - a1).abs() < LENGTH_EPS;
            if !(opposite && on_line(b1) && on_line(b2)) {
                continue;
            }
            let (t1, t2) = (along.dot(b1 - a1), along.dot(b2 - a1));
            let (lo, hi) = (t1.min(t2).max(0.0), t1.max(t2).min(length));
            if hi - lo > LENGTH_EPS {
                return Some((a1 + along * lo, a1 + along * hi));
            }
        }
    }
    None
}

/// True if the paper segment, placed by `facet`, lies on `line`.
pub(crate) fn lies_on(facet: &Facet, (a, b): (DVec2, DVec2), line: &Line2) -> bool {
    line.side(facet.placement.apply(a)) == Side::On && line.side(facet.placement.apply(b)) == Side::On
}

/// The sets of the numbers `0..count` that `links` connect. Each set is
/// ascending; the sets come in the order of their smallest numbers.
pub(crate) fn components(count: usize, links: impl IntoIterator<Item = (usize, usize)>) -> Vec<Vec<usize>> {
    // Union-find.
    let mut root: Vec<usize> = (0..count).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for (a, b) in links {
        let (a, b) = (find(&mut root, a), find(&mut root, b));
        root[a] = b;
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_of_root = vec![usize::MAX; count];
    for i in 0..count {
        let r = find(&mut root, i);
        if group_of_root[r] == usize::MAX {
            group_of_root[r] = groups.len();
            groups.push(Vec::new());
        }
        groups[group_of_root[r]].push(i);
    }
    groups
}
