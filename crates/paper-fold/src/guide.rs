//! Guide lines: the segments that crease steps leave on the sheet, and the
//! faces into which they divide a facet (D71). The crease pattern is built
//! from these faces, and the rule of the finest detail looks at them too.

use paper_geom::{ConvexPolygon, DVec2, LENGTH_EPS, Line2};

use crate::Packet;
use crate::overlap::Bounds;

/// A guide line on the sheet: a segment that a crease step left on a facet.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GuideLine {
    /// The position of the crease step in the program.
    pub step: usize,
    /// In paper coordinates, from one end of the segment toward the other.
    pub line: Line2,
    length: f64,
    bounds: Bounds,
}

impl GuideLine {
    fn new(step: usize, (from, to): (DVec2, DVec2)) -> Option<Self> {
        Some(GuideLine {
            step,
            line: Line2::through(from, to)?,
            length: from.distance(to),
            bounds: Bounds::around([from, to]),
        })
    }

    /// Every guide line of the packet.
    pub fn all(packet: &Packet) -> Vec<GuideLine> {
        packet.guides().filter_map(|(step, guide)| GuideLine::new(step, guide)).collect()
    }

    /// True if the part of the line inside `polygon` belongs to the segment.
    /// A guide crosses the facet it was creased on from side to side, and
    /// facets only get smaller later, so testing the middle is enough.
    fn crosses(&self, polygon: &ConvexPolygon) -> bool {
        polygon.line_interval(&self.line).is_some_and(|(enter, exit)| {
            let middle = (enter + exit) / 2.0;
            middle > -LENGTH_EPS && middle < self.length + LENGTH_EPS
        })
    }
}

/// The faces into which the guides divide a facet: the faces of the crease
/// pattern that it holds, in paper coordinates.
pub(crate) fn split_by_guides(outline: &ConvexPolygon, guides: &[GuideLine]) -> Vec<ConvexPolygon> {
    let bounds = Bounds::of(outline);
    let crossing: Vec<&GuideLine> =
        guides.iter().filter(|guide| guide.bounds.touches(&bounds) && guide.crosses(outline)).collect();
    let mut faces = Vec::with_capacity(crossing.len() + 1);
    split_into_faces(outline.clone(), &crossing, &mut faces);
    faces
}

/// Divides `piece` along the guides that cross it and adds the faces to
/// `faces`.
///
/// The piece is cut along the middle guide of the list first, and each half
/// goes on with the guides that cross it. A grid of guides is so halved
/// again and again, and each face meets only a few guides on its way down.
/// Cutting along one guide after the other instead tests every face against
/// every later guide.
fn split_into_faces(piece: ConvexPolygon, guides: &[&GuideLine], faces: &mut Vec<ConvexPolygon>) {
    let Some(&guide) = guides.get(guides.len() / 2) else {
        faces.push(piece);
        return;
    };
    let others = || guides.iter().copied().filter(|&other| !std::ptr::eq(other, guide));
    let split = piece.split(&guide.line);
    match (split.left, split.right) {
        (Some(left), Some(right)) => {
            for half in [left, right] {
                let crossing: Vec<&GuideLine> = others().filter(|other| other.crosses(&half)).collect();
                split_into_faces(half, &crossing, faces);
            }
        }
        // Along an edge: nothing to split.
        _ => split_into_faces(piece, &others().collect::<Vec<_>>(), faces),
    }
}
