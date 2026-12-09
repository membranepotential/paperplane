//! Layer heights: how many layers of paper lie below each part of a facet
//! while the packet is pressed flat (see "Thickness" in the folding doc).

use paper_geom::{ConvexPolygon, Line2};

/// A part of one facet that lies on the same number of layers everywhere.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    /// In packet coordinates.
    pub outline: ConvexPolygon,
    /// The number of layers below this piece in the flat packet.
    pub rank: u32,
}

impl Piece {
    /// Height of the middle of the paper above the bottom of the flat packet.
    pub fn height(&self, thickness: f64) -> f64 {
        (f64::from(self.rank) + 0.5) * thickness
    }

    /// Height of the lower face of the paper.
    pub fn bottom(&self, thickness: f64) -> f64 {
        f64::from(self.rank) * thickness
    }

    /// Height of the upper face of the paper.
    pub fn top(&self, thickness: f64) -> f64 {
        (f64::from(self.rank) + 1.0) * thickness
    }
}

/// Splits each facet into pieces of one height.
///
/// `outlines` are the facets in packet coordinates, bottom to top. A facet
/// that partly overlaps one below it is cut along that facet's edges.
pub(crate) fn stacked_pieces(outlines: &[ConvexPolygon]) -> Vec<Vec<Piece>> {
    outlines
        .iter()
        .enumerate()
        .map(|(i, outline)| {
            let below: Vec<&ConvexPolygon> = outlines[..i].iter().filter(|b| b.overlaps(outline)).collect();
            let pieces = below.iter().fold(vec![outline.clone()], |pieces, b| {
                pieces.into_iter().flat_map(|piece| carve(piece, b)).collect()
            });
            pieces
                .into_iter()
                .map(|outline| {
                    let rank = below.iter().filter(|b| b.overlaps(&outline)).count();
                    Piece { outline, rank: u32::try_from(rank).unwrap_or(u32::MAX) }
                })
                .collect()
        })
        .collect()
}

/// Cuts `piece` into the part inside `other` and the parts outside it.
fn carve(piece: ConvexPolygon, other: &ConvexPolygon) -> Vec<ConvexPolygon> {
    if !piece.overlaps(other) {
        return vec![piece];
    }
    let mut parts = Vec::new();
    let mut rest = piece;
    for (a, b) in other.edges() {
        let Some(edge) = Line2::through(a, b) else { continue };
        let split = rest.split(&edge);
        parts.extend(split.right);
        match split.left {
            Some(left) => rest = left,
            None => return parts,
        }
    }
    parts.push(rest);
    parts
}
