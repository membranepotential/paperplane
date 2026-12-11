//! From a line construction to a line on the packet (D7): the points of the
//! paper that a construction names are found on the packet, a point a hair
//! beside a corner means the corner, and the line is built from them. The
//! cut of a step then moves it onto the corners it passes too closely, see
//! `detail` and [`crate::resolve_line`].

use paper_geom::{DVec2, LENGTH_EPS, Line2};

use crate::aligned::aligned_line;
use crate::detail::place;
// `motion` reads the constant here; it lives in `detail` since D108.
pub(crate) use crate::detail::PARALLEL_SINE;
use crate::{Facet, FoldError, LineSpec, Paper, PaperPoint};

/// The line exactly as its construction gives it.
pub(crate) fn constructed_line(paper: &Paper, facets: &[Facet], line: &LineSpec) -> Result<Line2, FoldError> {
    line.validate(paper).map_err(|_| FoldError::LineUndefined)?;
    let locate = |point: PaperPoint| place(facets, point);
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
        LineSpec::Aligned { pair, lands } => aligned_line(facets, &pair, lands),
    }
}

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
