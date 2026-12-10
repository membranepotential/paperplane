//! The rule that no paper passes through paper (D43): the order of the
//! layers after a tuck or a reverse fold must be one in which paper can lie.
//!
//! A plain fold needs no such check: its flap lands outside all paper, and
//! the rule against blocked flaps keeps its way free. A move that lands
//! inside the packet can put a layer inside a fold that the layer runs
//! across, or between the two halves of a layer that lies flat across a
//! crease.
//!
//! The check works on **seams**: two facets joined on the sheet, as they lie
//! on the packet. A seam is **folded** if both facets lie on one side of its
//! line, and **flat** if they lie side by side, on opposite sides. Paper
//! joined flat is one layer: what lies across the seam lies above both of
//! its facets or below both, as it would for one facet. The placement of
//! moved paper in `motion` keeps that rule with [`lie_flat`]. These are the
//! noncrossing conditions of a flat folding (Akitaya, Demaine and Ku,
//! "Computing Flat-Folded States", taco-tortilla, tortilla-tortilla and
//! taco-taco), for every seam and every two seams on one stretch of a line:
//!
//! 1. paper that runs across a seam, folded or flat, does not lie between
//!    its two facets;
//! 2. two folded seams on the same side of one line nest or lie apart;
//! 3. flat paper on the line of a folded seam does not lie between its layers;
//! 4. two flat seams on one line do not cross each other.
//!
//! Two folded seams on opposite sides of one line ask nothing of each other.
//! Only conditions that involve a moved facet are checked: the staying
//! paper keeps its order, which was legal before the step. The fuzz test
//! checks the order with a check of its own, built from sample points.

use paper_geom::{ConvexPolygon, DVec2, Isometry2, Line2};

use crate::Facet;
use crate::detail::FINEST_DETAIL;
use crate::joined::Joined;
use crate::overlap::Bounds;

/// A corner this close to the line of a crease lies on it. A fold puts the
/// corners of its paper on its line up to rounding, some nanometres; nothing
/// that a fold makes is narrower than [`FINEST_DETAIL`].
const ON_THE_LINE: f64 = FINEST_DETAIL / 100.0;

/// Two stretches of a line that share less than this only touch.
const TOUCH: f64 = FINEST_DETAIL / 10.0;

/// Paper that would pass through a fold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Crossing {
    /// Position of the facet whose paper passes through.
    pub by: usize,
    /// Position of a facet of the crease that it passes through, and the
    /// stretch of that crease on the sheet, in its paper coordinates.
    pub crease: usize,
    pub stretch: (DVec2, DVec2),
}

/// Two facets joined on the sheet, as they lie on the packet.
#[derive(Debug, Clone, Copy)]
struct Seam {
    /// Positions of the two facets, the lower one first.
    lower: usize,
    upper: usize,
    /// The line of the shared edge on the packet, and the edge as positions
    /// along it.
    line: Line2,
    from: f64,
    to: f64,
    /// Whether each facet lies on the left of `line`.
    lower_left: bool,
    upper_left: bool,
    /// The shared edge on the sheet.
    edge: (DVec2, DVec2),
}

impl Seam {
    fn is_folded(&self) -> bool {
        self.lower_left == self.upper_left
    }

    fn holds_between(&self, facet: usize) -> bool {
        self.lower < facet && facet < self.upper
    }

    fn crossing(&self, by: usize) -> Crossing {
        Crossing { by, crease: self.lower, stretch: self.edge }
    }

    /// The part of `line` that this seam shares with the stretch from
    /// `from` to `to` along it, as a length.
    fn shares(&self, from: f64, to: f64) -> f64 {
        to.max(from).min(self.to) - from.min(to).max(self.from)
    }
}

/// The first place where the paper of `facets` (bottom to top) would pass
/// through paper. `moved` marks the facets that the step moved; `joined` are
/// the pairs of facets that share an edge on the sheet.
pub(crate) fn passes_through(facets: &[Facet], moved: &[bool], joined: &[Joined]) -> Option<Crossing> {
    let outlines: Vec<ConvexPolygon> = facets.iter().map(Facet::packet_outline).collect();
    let seams: Vec<Seam> =
        joined.iter().filter_map(|joined| seam(&facets[joined.lower].placement, &outlines, joined)).collect();
    let moved_positions: Vec<usize> = (0..facets.len()).filter(|&facet| moved[facet]).collect();

    // 1. Paper between the two facets of a seam that runs across it.
    for seam in &seams {
        let between: Box<dyn Iterator<Item = usize>> = if moved[seam.lower] || moved[seam.upper] {
            Box::new(seam.lower + 1..seam.upper)
        } else {
            Box::new(moved_positions.iter().copied().filter(|&facet| seam.holds_between(facet)))
        };
        let seam_bounds = Bounds::around([seam.line.at(seam.from), seam.line.at(seam.to)]);
        for facet in between {
            if Bounds::of(&outlines[facet]).touches(&seam_bounds) && runs_across(&outlines[facet], seam) {
                return Some(seam.crossing(facet));
            }
        }
    }

    // 2 to 4. Two creases on one stretch of a line.
    let involves_moved = |seam: &Seam| moved[seam.lower] || moved[seam.upper];
    let bounds: Vec<Bounds> =
        seams.iter().map(|seam| Bounds::around([seam.line.at(seam.from), seam.line.at(seam.to)])).collect();
    for (index, seam) in seams.iter().enumerate() {
        for (other_index, other) in seams.iter().enumerate().skip(index + 1) {
            if !(involves_moved(seam) || involves_moved(other)) || !bounds[index].touches(&bounds[other_index]) {
                continue;
            }
            if let Some(crossing) = conflict(seam, other) {
                return Some(crossing);
            }
        }
    }
    None
}

/// True if two joined facets lie side by side on the packet: one layer of
/// paper, which nothing may lie between where it runs across their seam.
/// `outlines` are the facets on the packet, `placement` that of the lower
/// facet of `joined`.
pub(crate) fn lie_flat(placement: &Isometry2, outlines: &[ConvexPolygon], joined: &Joined) -> bool {
    seam(placement, outlines, joined).is_some_and(|seam| !seam.is_folded())
}

/// The seam of two joined facets, or `None` if their edge is too short to
/// give a line. `placement` is that of the lower facet.
fn seam(placement: &Isometry2, outlines: &[ConvexPolygon], joined: &Joined) -> Option<Seam> {
    let (a, b) = (placement.apply(joined.edge.0), placement.apply(joined.edge.1));
    let line = Line2::through(a, b)?;
    // The corner farthest from the line tells the side.
    let left = |facet: usize| {
        let distances = outlines[facet].vertices().iter().map(|&corner| line.signed_distance(corner));
        distances.max_by(|x, y| x.abs().total_cmp(&y.abs())).is_some_and(|farthest| farthest > 0.0)
    };
    let (at_a, at_b) = (line.param(a), line.param(b));
    Some(Seam {
        lower: joined.lower,
        upper: joined.upper,
        line,
        from: at_a.min(at_b),
        to: at_a.max(at_b),
        lower_left: left(joined.lower),
        upper_left: left(joined.upper),
        edge: joined.edge,
    })
}

/// True if the outline reaches to both sides of the seam's line, across the
/// stretch of the seam.
fn runs_across(outline: &ConvexPolygon, seam: &Seam) -> bool {
    let distances = || outline.vertices().iter().map(|&corner| seam.line.signed_distance(corner));
    let both_sides = distances().any(|d| d > ON_THE_LINE) && distances().any(|d| d < -ON_THE_LINE);
    both_sides && outline.line_interval(&seam.line).is_some_and(|(enter, exit)| seam.shares(enter, exit) > TOUCH)
}

/// The facet that passes through paper where two seams lie on one stretch
/// of a line, if one does.
fn conflict(seam: &Seam, other: &Seam) -> Option<Crossing> {
    let (p, q) = (other.line.at(other.from), other.line.at(other.to));
    if seam.line.signed_distance(p).abs() > ON_THE_LINE || seam.line.signed_distance(q).abs() > ON_THE_LINE {
        return None;
    }
    let (at_p, at_q) = (seam.line.param(p), seam.line.param(q));
    if seam.shares(at_p, at_q) <= TOUCH {
        return None;
    }
    // The sides of the other seam, as seen along the line of this one.
    let turned = seam.line.dir().dot(other.line.dir()) < 0.0;
    let other_lower_left = other.lower_left != turned;
    match (seam.is_folded(), other.is_folded()) {
        (true, true) => {
            let (a, b, c, d) = (seam.lower, seam.upper, other.lower, other.upper);
            let interleaved = (a < c && c < b && b < d) || (c < a && a < d && d < b);
            (seam.lower_left == other_lower_left && interleaved).then(|| seam.crossing(if a < c { c } else { a }))
        }
        // The flat paper lies inside the folded crease: the place is that
        // crease, which the paper passes through.
        (true, false) => {
            let inside = if other_lower_left == seam.lower_left { other.lower } else { other.upper };
            seam.holds_between(inside).then(|| seam.crossing(inside))
        }
        (false, true) => {
            let inside = if seam.lower_left == other_lower_left { seam.lower } else { seam.upper };
            other.holds_between(inside).then(|| other.crossing(inside))
        }
        (false, false) => {
            let sides = |lower_left: bool, seam: &Seam| {
                if lower_left { (seam.lower, seam.upper) } else { (seam.upper, seam.lower) }
            };
            let ((left, right), (other_left, other_right)) =
                (sides(seam.lower_left, seam), sides(other_lower_left, other));
            ((left < other_left) != (right < other_right)).then(|| seam.crossing(other.lower))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A seam along the x axis from 0 to 1 cm, its facets on the given sides.
    fn seam(lower: usize, upper: usize, lower_left: bool, upper_left: bool, edge: (DVec2, DVec2)) -> Seam {
        let line = Line2::through(DVec2::ZERO, DVec2::X).expect("a line");
        Seam { lower, upper, line, from: 0.0, to: 0.01, lower_left, upper_left, edge }
    }

    /// Flat paper on the line of a folded crease, between its layers: the
    /// place is the folded crease, whichever of the two seams comes first.
    #[test]
    fn flat_paper_inside_a_folded_crease_is_placed_on_the_folded_crease() {
        let (flat_edge, folded_edge) = ((DVec2::ZERO, DVec2::X), (DVec2::Y, DVec2::ONE));
        let flat = seam(2, 3, true, false, flat_edge);
        let folded = seam(0, 4, true, true, folded_edge);
        let wanted = Crossing { by: 2, crease: 0, stretch: folded_edge };
        assert_eq!(conflict(&flat, &folded), Some(wanted), "the flat seam first");
        assert_eq!(conflict(&folded, &flat), Some(wanted), "the folded seam first");
    }

    /// A tucked corner put between the two facets of a layer that lies flat
    /// across x = 0.105, as the engine once placed it (review of the tucks,
    /// finding 1): it runs across their seam, so it passes through the layer.
    #[test]
    fn paper_between_the_facets_of_a_flat_seam_passes_through_it() {
        let text = include_str!("../tests/fuzz_findings/tuck_between_a_flat_seam.ron");
        let tucked = crate::fold(&crate::parse_program(text).unwrap()).unwrap();
        let facets = tucked.facets();
        let holding = |x: f64, y: f64| facets.iter().position(|facet| facet.outline.contains(DVec2::new(x, y)));
        let (corner, left, right) =
            (holding(0.2, 0.01).unwrap(), holding(0.05, 0.25).unwrap(), holding(0.15, 0.25).unwrap());
        let check = |facets: &[Facet]| {
            let joined = crate::joined::joined_pairs(facets.iter().map(|facet| &facet.outline));
            let moved: Vec<bool> = facets.iter().map(|facet| facet.moved_by.last() == Some(&3)).collect();
            passes_through(facets, &moved, &joined)
        };
        assert_eq!(check(facets), None);
        let mut wrong = facets.to_vec();
        let moved = wrong.remove(corner);
        wrong.insert(left.min(right), moved);
        let at = wrong.iter().position(|facet| facet.moved_by.last() == Some(&3)).unwrap();
        let crossing = check(&wrong).expect("the corner passes through the layer");
        assert_eq!(crossing.by, at);
        assert!((crossing.stretch.0.x - 0.105).abs() < 1e-9 && (crossing.stretch.1.x - 0.105).abs() < 1e-9);
    }
}
