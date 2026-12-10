//! From a line construction to a line on the packet (D7): the points of the
//! paper that a construction names are found on the packet, a point a hair
//! beside a corner means the corner, and the line is built from them.
//! [`resolve_line`] then moves it onto the corners it passes too closely,
//! see `detail`.

use paper_geom::{DVec2, LENGTH_EPS, Line2};

use crate::crease_pattern::GuideLine;
use crate::cut::{Cut, cut_all};
use crate::detail::FINEST_DETAIL;
use crate::packet::locate;
use crate::{Facet, FoldError, LineSpec, Location, Packet, Paper, PaperPoint};

/// The line of a step on the packet, and how it came from its construction.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedLine {
    /// The line exactly as the construction gives it.
    pub constructed: Line2,
    /// The line that the step uses. The paper on its left moves.
    pub line: Line2,
    /// The corners that the line was moved onto, one or two. Empty if the
    /// step uses the constructed line as it is.
    pub snapped_to: Vec<Location>,
}

impl ResolvedLine {
    /// True if the line was moved onto corners.
    pub fn is_snapped(&self) -> bool {
        !self.snapped_to.is_empty()
    }
}

/// Turns a line construction into the directed line on the packet that a
/// crease step along it marks. The paper on its left is the part that a
/// fold moves.
///
/// A line that passes a corner at less than a hundredth of a millimetre
/// without going through it is moved onto the corner. The moved line stays
/// within a hundredth of a millimetre of the constructed one over the whole
/// packet, so a fold along it puts every point of the paper within two
/// hundredths of the place the construction asks for. If no such line goes
/// through all these corners, the line is refused as [`FoldError::Sliver`].
/// The ends and crossings of guide lines count as corners, and a line that
/// runs a hair beside a guide line is refused as [`FoldError::NearGuide`] (D71).
///
/// A fold looks only at the paper it moves, so its line depends on the
/// choice of flaps too: [`crate::preview_step`] gives it.
pub fn resolve_line(packet: &Packet, line: &LineSpec) -> Result<ResolvedLine, FoldError> {
    crate::probe::count();
    let constructed = constructed_line(packet.paper(), packet.facets(), line)?;
    let Cut { line, onto, .. } = cut_all(packet.facets(), &GuideLine::all(packet), constructed)?;
    Ok(ResolvedLine { constructed, line, snapped_to: onto })
}

/// The line exactly as its construction gives it.
pub(crate) fn constructed_line(paper: &Paper, facets: &[Facet], line: &LineSpec) -> Result<Line2, FoldError> {
    line.validate(paper).map_err(|_| FoldError::LineUndefined)?;
    let locate = |point: PaperPoint| locate(facets, snapped(facets, point)).ok_or(FoldError::LineUndefined);
    match *line {
        LineSpec::Through(a, b) => Line2::through(locate(a)?, locate(b)?).ok_or(FoldError::LineUndefined),
        LineSpec::PointOnto { moving, target } => {
            Line2::bisector(locate(moving)?, locate(target)?).ok_or(FoldError::LineUndefined)
        }
        LineSpec::EdgeOnto { moving, target } => {
            edge_onto((locate(moving.0)?, locate(moving.1)?), (locate(target.0)?, locate(target.1)?))
        }
        LineSpec::Free { point, direction } => {
            Line2::new(point, DVec2::from_angle(direction.radians())).ok_or(FoldError::LineUndefined)
        }
    }
}

/// Two lines count as parallel if the sine of the angle between them is
/// below this. Across a sheet of a metre they then stay within a nanometre
/// ([`LENGTH_EPS`]) of being parallel; lines closer to parallel than that
/// would cross too far away to compute the crossing.
pub(crate) const PARALLEL_SINE: f64 = 1e-9;

/// The fold line that lays the edge `moving` onto the line through `target`
/// (Huzita–Justin axiom 3), with the moving edge on its left.
///
/// Two lines that cross have two bisectors. Folding along either lays the
/// moving line on the target line, but on opposite sides of the crossing.
/// We take the one that lays the middle of the moving edge on the side of
/// the crossing where the middle of the target edge lies. The order of the
/// two points of an edge does not matter. Parallel lines fold along the line
/// halfway between them.
fn edge_onto(moving: (DVec2, DVec2), target: (DVec2, DVec2)) -> Result<Line2, FoldError> {
    let moving_line = Line2::through(moving.0, moving.1).ok_or(FoldError::LineUndefined)?;
    let target_line = Line2::through(target.0, target.1).ok_or(FoldError::LineUndefined)?;
    let (u, v) = (moving_line.dir(), target_line.dir());
    let (moving_middle, target_middle) = ((moving.0 + moving.1) / 2.0, (target.0 + target.1) / 2.0);
    let sine = u.perp_dot(v);
    let fold = if sine.abs() < PARALLEL_SINE {
        let foot = moving.0 - target_line.signed_distance(moving.0) * target_line.left_normal();
        Line2::new((moving.0 + foot) / 2.0, u)
    } else {
        // Where the two lines cross.
        let crossing = moving.0 + u * (v.perp_dot(moving.0 - target.0) / sine);
        // How far each middle lies from the crossing, along its own line.
        let (along_moving, along_target) = (u.dot(moving_middle - crossing), v.dot(target_middle - crossing));
        if along_moving.abs() < LENGTH_EPS || along_target.abs() < LENGTH_EPS {
            // An edge with its middle on the crossing fits both ways.
            return Err(FoldError::LineUndefined);
        }
        // The fold along `u + v` lays the point at `s` along `u` on the
        // point at `s` along `v`; the fold along `u - v` on the point at `-s`.
        let same_way = (along_moving > 0.0) == (along_target > 0.0);
        let (along, sign) = if same_way { (u + v, -1.0) } else { (u - v, 1.0) };
        // The line starts at its point nearest to the middle of the moving
        // edge, not at the crossing: two edges that are almost parallel
        // cross thousands of kilometres away, and a mirror across a line
        // that starts there is exact to nanometres only, which tears the
        // paper apart at its creases.
        let from_target = target_line.signed_distance(moving_middle);
        let nearest = moving_middle + along.perp() * (sign * from_target / along.length_squared());
        Line2::new(nearest, along)
    }
    .ok_or(FoldError::LineUndefined)?;
    // Orient the line so that the moving edge is on the left.
    let probe = [moving_middle, moving.0, moving.1]
        .into_iter()
        .map(|p| fold.signed_distance(p))
        .find(|d| d.abs() > LENGTH_EPS)
        .ok_or(FoldError::LineUndefined)?;
    Ok(if probe > 0.0 { fold } else { fold.reversed() })
}

/// The corner of a facet that a point of a line construction means: the
/// nearest one within [`FINEST_DETAIL`], or the point itself. A
/// coordinate written with five or six decimals lies some micrometres
/// beside the corner it names; a line through it would cut a sliver off there.
fn snapped(facets: &[Facet], point: PaperPoint) -> PaperPoint {
    let corners = facets.iter().flat_map(|facet| facet.outline.vertices());
    let nearest = corners.min_by(|a, b| a.distance_squared(point.0).total_cmp(&b.distance_squared(point.0)));
    match nearest {
        Some(&corner) if corner.distance(point.0) < FINEST_DETAIL => PaperPoint(corner),
        _ => point,
    }
}
