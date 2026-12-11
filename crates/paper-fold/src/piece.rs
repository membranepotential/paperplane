//! A packet cut along a line: each facet that the line crosses split into
//! its two parts, before any rule looks at them. The cut of a step
//! (`cut`), the rule of the finest detail (`detail`) and the rules of a
//! step (`rules`) all work on these pieces.

use paper_geom::{ConvexPolygon, Line2, Split};

use crate::Facet;

/// A facet after the cut, or one part of it.
#[derive(Debug, Clone)]
pub(crate) struct Piece {
    pub facet: Facet,
    /// Position of the facet it came from, in the uncut list.
    pub origin: usize,
    /// True if the piece lies on the left of the line, the side that moves.
    pub left: bool,
}

/// Splits every facet that `line` (in packet coordinates) crosses. The order
/// stays bottom to top; the parts of one facet sit next to each other.
pub(crate) fn cut(facets: &[Facet], line: &Line2) -> Vec<Piece> {
    let mut pieces = Vec::with_capacity(facets.len() + 4);
    for (origin, facet) in facets.iter().enumerate() {
        let to_paper = facet.placement.inverse();
        // The line in paper coordinates. A rigid motion keeps a direction a
        // direction, so this fails only for a line too far away to compute
        // with; such a line does not cut the facet.
        let parts: Vec<ConvexPolygon> = match line.transformed(&to_paper) {
            Some(paper_line) => {
                let Split { left, right } = facet.outline.split(&paper_line);
                left.into_iter().chain(right).collect()
            }
            None => Vec::new(),
        };
        // A facet thinner than the area tolerance can lose both parts; it
        // then stays whole, on the side of its centre.
        let parts = if parts.is_empty() { vec![facet.outline.clone()] } else { parts };
        for outline in parts {
            // A mirrored placement swaps left and right, so the side is
            // decided in packet coordinates.
            let left = line.signed_distance(facet.placement.apply(outline.centroid())) > 0.0;
            let facet = Facet { outline, placement: facet.placement, moved_by: facet.moved_by.clone() };
            pieces.push(Piece { facet, origin, left });
        }
    }
    pieces
}
