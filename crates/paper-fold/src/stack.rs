//! Layer heights: where each facet lies in the stack while the packet is
//! pressed flat (see "Thickness" in the folding doc).
//!
//! Every facet is flat and gets one height. A facet lies above every facet
//! below it that it overlaps, at least one paper thickness higher. Its place
//! in the stack follows from the longest pile of overlapping facets below it
//! and the longest pile above it, so that a packet folded the same way on
//! both sides comes out the same on both sides, with the middle of the
//! thickest pile at height zero.
//!
//! The parts into which a bend line cuts a facet share the level of the
//! facet: the paper goes on across a bend line, so it has no step there.
//!
//! A facet is not cut where the pile under it changes. Cutting it there
//! would follow the paper more closely, but a facet that `k` edges of other
//! layers cross falls into about `k²` convex pieces, which made hundreds of
//! panels per facet for packets with many layers.

use paper_geom::{ConvexPolygon, Line2, Side};

use crate::split::Bounds;

/// The place of a facet in the stack of the flat packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Level {
    /// The number of facets in the longest pile below this one: facets that
    /// lie on each other, the topmost of them under this facet.
    pub below: u32,
    /// The same above this facet.
    pub above: u32,
}

impl Level {
    /// Height of the middle of the paper above the middle plane of the flat
    /// packet. Two facets that overlap differ by at least one thickness.
    pub fn height(self, thickness: f64) -> f64 {
        (f64::from(self.below) - f64::from(self.above)) / 2.0 * thickness
    }

    /// Height of the lower face of the paper.
    pub fn bottom(self, thickness: f64) -> f64 {
        self.height(thickness) - thickness / 2.0
    }

    /// Height of the upper face of the paper.
    pub fn top(self, thickness: f64) -> f64 {
        self.height(thickness) + thickness / 2.0
    }

    /// The number of facets in the longest pile through this one.
    pub fn pile(self) -> u32 {
        self.below + 1 + self.above
    }
}

/// The level of each facet. `outlines` are the facets in packet coordinates,
/// bottom to top.
#[cfg(test)]
pub(crate) fn levels(outlines: &[ConvexPolygon]) -> Vec<Level> {
    let each_its_own: Vec<usize> = (0..outlines.len()).collect();
    levels_of_parts(outlines, &each_its_own)
}

/// The level of each part of a facet. `outlines` are the parts in packet
/// coordinates, bottom to top, and `whole[part]` names the facet that the
/// part is cut from.
///
/// The parts of one facet share its level, as the paper goes on across the
/// line that cuts them: a facet that a bend line cuts has no step there. A
/// facet lies on another if a part of it lies on a part of the other.
pub(crate) fn levels_of_parts(outlines: &[ConvexPolygon], whole: &[usize]) -> Vec<Level> {
    let bounds: Vec<Bounds> = outlines.iter().map(Bounds::of).collect();
    let edges: Vec<Vec<Line2>> = outlines.iter().map(edge_lines).collect();
    let lies_on = |upper: usize, lower: usize| {
        bounds[upper].overlaps(&bounds[lower])
            && overlap((&outlines[upper], &edges[upper]), (&outlines[lower], &edges[lower]))
    };
    // The facets, numbered in the order in which their first parts lie.
    let mut facets: Vec<usize> = Vec::new();
    let facet_of: Vec<usize> = whole
        .iter()
        .map(|name| {
            facets.iter().position(|seen| seen == name).unwrap_or_else(|| {
                facets.push(*name);
                facets.len() - 1
            })
        })
        .collect();
    // Each pair of a facet and a facet on which it lies, once: `known` marks
    // the pairs found, so the parts of two facets are compared until one
    // part lies on another and no further.
    let count = facets.len();
    let mut known = vec![false; count * count];
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for upper in 0..outlines.len() {
        for lower in 0..upper {
            let pair = (facet_of[upper], facet_of[lower]);
            if pair.0 != pair.1 && !known[pair.0 * count + pair.1] && lies_on(upper, lower) {
                known[pair.0 * count + pair.1] = true;
                pairs.push(pair);
            }
        }
    }
    // The longest pile below and above each facet. The pairs are in the
    // order of their upper parts, so one round from the bottom settles the
    // piles below and one from the top the piles above, unless the parts of
    // a facet lie far apart in the order. A pile is no longer than the
    // facets are many, so that many rounds settle every order; the bound
    // also ends the loop for parts that lie on each other both ways, which
    // a packet does not have.
    let mut levels = vec![Level { below: 0, above: 0 }; count];
    for _ in 0..count {
        let mut settled = true;
        for &(upper, lower) in &pairs {
            if levels[upper].below <= levels[lower].below {
                levels[upper].below = levels[lower].below + 1;
                settled = false;
            }
        }
        for &(upper, lower) in pairs.iter().rev() {
            if levels[lower].above <= levels[upper].above {
                levels[lower].above = levels[upper].above + 1;
                settled = false;
            }
        }
        if settled {
            break;
        }
    }
    facet_of.into_iter().map(|facet| levels[facet]).collect()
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
    use paper_geom::DVec2;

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

    fn heights(outlines: &[ConvexPolygon]) -> Vec<f64> {
        levels(outlines).into_iter().map(|level| level.height(1.0)).collect()
    }

    #[test]
    fn overlapping_facets_lie_a_thickness_apart() {
        // A square on the corner of another.
        assert_eq!(heights(&[rect(0.0, 0.0, 0.2, 0.2), rect(0.1, 0.1, 0.2, 0.2)]), [-0.5, 0.5]);
        // Side by side, they share one height.
        assert_eq!(heights(&[rect(0.0, 0.0, 0.1, 0.2), rect(0.1, 0.0, 0.1, 0.2)]), [0.0, 0.0]);
    }

    #[test]
    fn a_facet_lies_on_the_highest_pile_below_it() {
        // Three small squares piled up at the left, one at the right, and a
        // sheet over all of them.
        let pile = rect(0.0, 0.0, 0.05, 0.05);
        let outlines = [pile.clone(), pile.clone(), pile, rect(0.1, 0.0, 0.05, 0.05), rect(0.0, 0.0, 0.2, 0.2)];
        let levels = levels(&outlines);
        assert_eq!(levels[4], Level { below: 3, above: 0 });
        // The single square lies anywhere under the sheet; its place is the
        // middle between the bottom and the sheet.
        assert_eq!(levels[3], Level { below: 0, above: 1 });
        assert_eq!(heights(&outlines), [-1.5, -0.5, 0.5, -0.5, 1.5]);
    }

    #[test]
    fn a_stack_is_the_same_from_both_sides() {
        // A wide sheet, two narrow strips on it, and a wide sheet on top:
        // the mirror image of itself.
        let (sheet, strip) = (rect(0.0, 0.0, 0.2, 0.2), rect(0.0, 0.0, 0.2, 0.05));
        assert_eq!(heights(&[sheet.clone(), strip.clone(), strip, sheet]), [-1.5, -0.5, 0.5, 1.5]);
    }

    #[test]
    fn the_parts_of_one_facet_share_its_height() {
        // A long sheet whose left half lies on a pile of two squares, cut in
        // the middle: the right part lies on nothing and keeps the height of
        // the left part.
        let pile = rect(0.0, 0.0, 0.1, 0.1);
        let outlines = [pile.clone(), pile, rect(0.0, 0.0, 0.2, 0.1), rect(0.2, 0.0, 0.2, 0.1)];
        let heights = |whole: &[usize]| -> Vec<f64> {
            levels_of_parts(&outlines, whole).into_iter().map(|level| level.height(1.0)).collect()
        };
        assert_eq!(heights(&[0, 1, 2, 2]), [-1.0, 0.0, 1.0, 1.0]);
        // As a facet of its own, the right part lies beside the pile, two
        // thicknesses lower: the step that a bend line must not make.
        assert_eq!(heights(&[0, 1, 2, 3]), [-1.0, 0.0, 1.0, 0.0]);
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
