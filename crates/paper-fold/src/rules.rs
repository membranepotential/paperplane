//! The rules of a fold step (D8) that look at the cut packet: no tear, no
//! paper in the way of a flap, no flap too narrow for its layers, and no
//! step that folds nothing or cuts the paper into too many facets.

use std::collections::BTreeSet;

use paper_geom::{ConvexPolygon, LENGTH_EPS, Line2, Side, Thickness};

use crate::cut::Part;
use crate::joined::{Joined, lies_on};
use crate::overlap::{Bounds, edge_lines, overlap};
use crate::piece::Piece;
use crate::{Direction, FoldError, Location, Mark, Packet};

/// A flap must reach at least this many bend radii past the fold line. A flap
/// of `k` layers bends around a radius of about `k` paper thicknesses
/// (decision D8). The value is a guess; see the open points of the folding doc.
const MIN_FLAP_WIDTH_IN_RADII: f64 = 3.0;

/// A fold or bend must not cut the paper into more facets than a packet
/// can hold.
pub(crate) fn require_few_facets(parts: &[Part]) -> Result<(), FoldError> {
    if parts.len() > Packet::MAX_FACETS { Err(FoldError::TooManyFacets { facets: parts.len() }) } else { Ok(()) }
}

/// A crease line must have paper on both sides, or it marks nothing.
pub(crate) fn require_paper_on_both_sides(pieces: &[Piece]) -> Result<(), FoldError> {
    if pieces.iter().any(|p| p.left) && pieces.iter().any(|p| !p.left) {
        Ok(())
    } else {
        Err(FoldError::LineMissesPaper)
    }
}

/// A fold must move some paper and leave some in place. A line with no
/// paper on its left folds nothing, and moving all the paper would only turn
/// the packet over.
///
/// Paper on the right of the line is not required: a flap that lies folded
/// along the line can be folded back, although everything lies on the left.
pub(crate) fn require_a_fold(pieces: &[Piece], moving: &BTreeSet<usize>) -> Result<(), FoldError> {
    if moving.is_empty() || moving.len() == pieces.len() { Err(FoldError::LineMissesPaper) } else { Ok(()) }
}

/// Every connection between a moving and a staying facet must lie on the
/// fold line, or the paper would tear.
pub(crate) fn check_tear(parts: &[Part], joined: &[Joined], line: &Line2) -> Result<(), FoldError> {
    for joined in joined {
        let (lower, upper) = (&parts[joined.lower], &parts[joined.upper]);
        let (moving, staying) = if lower.moving { (lower, upper) } else { (upper, lower) };
        if lower.moving != upper.moving && !lies_on(&moving.facet, joined.edge, line) {
            let at = Location { facet: moving.origin, on_sheet: Mark::Segment(joined.edge.0, joined.edge.1) };
            return Err(FoldError::WouldTear { at, held_by: staying.origin });
        }
    }
    Ok(())
}

/// Paper that stays where it is and lies in the way of a flap.
#[derive(Debug, Clone, Copy)]
pub(crate) struct InTheWay {
    /// Position of the facet in the way.
    pub by: usize,
    /// A point of the flap that the facet covers.
    pub at: Location,
}

impl From<InTheWay> for FoldError {
    fn from(InTheWay { by, at }: InTheWay) -> Self {
        FoldError::Blocked { by, at }
    }
}

/// A valley fold lifts the flap, so nothing that stays may lie on top of it;
/// a mountain fold lowers it, so nothing that stays may lie below it.
///
/// `flap` are the positions of the moving parts that turn this way. A
/// staying part for which `passes` is true is not in the way: it stays on
/// the same side of the flap after the fold, as the roof of a pocket stays
/// on a tucked flap (D43).
pub(crate) fn check_blocked(
    parts: &[Part],
    outlines: &[ConvexPolygon],
    line: &Line2,
    direction: Direction,
    flap: &[usize],
    passes: impl Fn(usize) -> bool,
) -> Result<(), InTheWay> {
    // The flap lies on the left of the line, so only paper that reaches
    // over the line can lie on it or under it. A fold of all flaps leaves
    // no such paper, and most others leave little.
    let reaches_left = |part: usize| outlines[part].vertices().iter().any(|&v| line.signed_distance(v) > LENGTH_EPS);
    let staying: Vec<usize> = (0..parts.len()).filter(|&s| !parts[s].moving && reaches_left(s) && !passes(s)).collect();
    if staying.is_empty() {
        return Ok(());
    }
    let prepared = |part: usize| (Bounds::of(&outlines[part]), edge_lines(&outlines[part]));
    let staying: Vec<(usize, Bounds, Vec<Line2>)> = staying
        .into_iter()
        .map(|s| {
            let (bounds, edges) = prepared(s);
            (s, bounds, edges)
        })
        .collect();
    for &m in flap {
        let (bounds, edges) = prepared(m);
        let in_the_way = staying.iter().find(|(s, staying_bounds, staying_edges)| {
            let on_its_path = match direction {
                Direction::Valley => *s > m,
                Direction::Mountain => *s < m,
            };
            on_its_path
                && staying_bounds.overlaps(&bounds)
                && overlap((&outlines[*s], staying_edges), (&outlines[m], &edges))
        });
        if let Some((s, ..)) = in_the_way {
            // A point of the flap under the facet in the way.
            let shared = outlines[m].intersection(&outlines[*s]).map_or(outlines[m].centroid(), |both| both.centroid());
            let on_sheet = Mark::Point(parts[m].facet.placement.inverse().apply(shared));
            return Err(InTheWay { by: parts[*s].origin, at: Location { facet: parts[m].origin, on_sheet } });
        }
    }
    Ok(())
}

/// Counts the layers that bend at the fold line, where most of them lie on
/// top of each other, and refuses a flap that is too narrow for their bend.
///
/// The width is the farthest reach of any moving part past the line, also
/// of a part that bends elsewhere along the line or that is joined to the
/// stack only through paper that stays. So a deep stack of narrow layers
/// passes if other moving paper reaches far. The exact rule, not built:
/// at each place along the line, the layers that bend there form a stack of
/// `k`; the moving paper joined on the sheet to these layers must reach
/// `MIN_FLAP_WIDTH_IN_RADII · k` thicknesses past the line at that place,
/// measured across the line there, not at the farthest corner of the flap.
/// A narrow layer squeezed between wider ones of its stack bends with them;
/// asking each layer's own flap to be wide refuses ordinary folds that
/// catch a thin corner of an inner layer.
pub(crate) fn check_thickness(
    parts: &[Part],
    outlines: &[ConvexPolygon],
    line: &Line2,
    thickness: Thickness,
) -> Result<(), FoldError> {
    let moving = || parts.iter().zip(outlines).filter(|(part, _)| part.moving);
    // Each bending layer covers an interval of the line, between two
    // positions along it.
    let bending: Vec<(&Part, f64, f64)> = moving()
        .filter_map(|(part, outline)| {
            let (a, b) = outline.edges().find(|&(a, b)| line.side(a) == Side::On && line.side(b) == Side::On)?;
            let (at_a, at_b) = (line.param(a), line.param(b));
            Some((part, at_a.min(at_b), at_a.max(at_b)))
        })
        .collect();
    // The bend is as thick as the deepest stack of intervals.
    let mut events: Vec<(f64, i32)> = bending.iter().flat_map(|&(_, from, to)| [(from, 1), (to, -1)]).collect();
    // At equal positions an interval ends before the next begins: touching
    // layers do not stack.
    events.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut depth = 0_i32;
    // The deepest stack and where it begins.
    let mut deepest = (0_i32, 0.0);
    for &(position, change) in &events {
        depth += change;
        if depth > deepest.0 {
            deepest = (depth, position);
        }
    }
    let layers = usize::try_from(deepest.0).unwrap_or(0);
    let width = moving()
        .flat_map(|(_, outline)| outline.vertices().iter().map(|&v| line.signed_distance(v).abs()))
        .fold(0.0, f64::max);
    if layers == 0 || width >= MIN_FLAP_WIDTH_IN_RADII * layers as f64 * thickness.metres() {
        return Ok(());
    }
    // The stack ends where the next interval ends.
    let from = deepest.1;
    let to = events
        .iter()
        .find(|&&(position, change)| change < 0 && position > from)
        .map_or(from, |&(position, _)| position);
    let middle = (from + to) / 2.0;
    let layer = bending.iter().find(|&&(_, start, end)| start <= middle && middle <= end);
    let Some(&(part, ..)) = layer else { return Ok(()) };
    let to_paper = part.facet.placement.inverse();
    let on_sheet = Mark::Segment(to_paper.apply(line.at(from)), to_paper.apply(line.at(to)));
    Err(FoldError::TooThick { layers, at: Location { facet: part.origin, on_sheet } })
}
