//! The finest detail a fold can make (D7, D71). No step may cut a piece
//! narrower than [`FINEST_DETAIL`] off the paper it creases, because the
//! tolerances of the geometry cannot tell such a piece from a line.
//!
//! A constructed line that passes a corner closer than that is moved onto
//! the corner, if the move stays within the same distance of the line over
//! the whole packet (`onto_near_corners`). What still cuts a narrow piece is
//! refused, as [`FoldError::Sliver`] or, beside a guide line of a crease
//! step, as [`FoldError::NearGuide`], with the nearest line that would do.

use std::collections::BTreeSet;

use paper_geom::{ConvexPolygon, DVec2, LENGTH_EPS, Line2, Split};

use crate::guide::{GuideLine, split_by_guides};
use crate::packet::locate;
use crate::piece::Piece;
use crate::{Facet, FoldError, Location, Mark, PaperPoint};

/// A line passes through a corner of a facet if it comes this close to it.
/// Lines built from landmarks pass through their corners up to rounding, far
/// below this.
const THROUGH_CORNER: f64 = LENGTH_EPS / 10.0;

/// The finest detail a fold can make: a hundredth of a millimetre, a tenth of
/// the thickness of copy paper. A point of a line construction this close to
/// a corner means the corner, and no fold cuts off a piece narrower than this.
///
/// The tolerances of the geometry (a nanometre for lengths, a square
/// micrometre for areas) decide wrongly on smaller pieces: such a piece can
/// vanish in a cut, or its edges can pass for one line.
pub(crate) const FINEST_DETAIL: f64 = 1e-5;

/// The width of a polygon across its narrowest direction.
fn narrowest_width(polygon: &ConvexPolygon) -> f64 {
    let widths = polygon.edges().filter_map(|(from, to)| {
        let along = (to - from).try_normalize()?;
        Some(polygon.vertices().iter().map(|&corner| along.perp_dot(corner - from).abs()).fold(0.0, f64::max))
    });
    widths.fold(f64::INFINITY, f64::min)
}

/// A corner of a facet, or of a face of the crease pattern, on or near a
/// line.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NearCorner {
    /// Position of the facet in the packet.
    facet: usize,
    /// In packet coordinates.
    at: DVec2,
    /// True if the line passes the corner without going through it.
    grazed: bool,
    /// The crease step whose guide line makes the corner, if it is not a
    /// corner of the facet.
    guide: Option<usize>,
}

impl NearCorner {
    fn fault(&self, facets: &[Facet]) -> Fault {
        let on_sheet = Mark::Point(facets[self.facet].placement.inverse().apply(self.at));
        Fault { at: Location { facet: self.facet, on_sheet }, guide: self.guide }
    }
}

/// A piece that a line would make too narrow: where, and the crease step
/// whose guide line bounds it, if a guide line does.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fault {
    pub at: Location,
    pub guide: Option<usize>,
}

/// The facets of a packet that a rule looks at.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Layers<'a> {
    /// A crease step marks every layer that its line crosses.
    All,
    /// The facets that a fold moves, wholly or in part, as positions in the
    /// packet. Paper that stays where it is gets no crease from the fold, so
    /// its corners say nothing about the fold line.
    Moved(&'a BTreeSet<usize>),
}

impl Layers<'_> {
    fn holds(&self, facet: usize) -> bool {
        match self {
            Layers::All => true,
            Layers::Moved(moved) => moved.contains(&facet),
        }
    }
}

/// The corners of a polygon of `facet`, placed on the packet, each with its
/// signed distance from `line`.
fn placed_corners(facet: &Facet, polygon: &ConvexPolygon, line: &Line2) -> Vec<(DVec2, f64)> {
    let placed = polygon.vertices().iter().map(|&corner| facet.placement.apply(corner));
    placed.map(|corner| (corner, line.signed_distance(corner))).collect()
}

/// True if the line runs through the inside of the polygon whose corners lie
/// at these distances from it.
fn crossed(corners: &[(DVec2, f64)]) -> bool {
    corners.iter().any(|&(_, d)| d > LENGTH_EPS) && corners.iter().any(|&(_, d)| d < -LENGTH_EPS)
}

/// The faces of the crease pattern that `facet` holds and that `line`
/// crosses, if guide lines divide the facet (decision D71). Empty if none
/// does: the facet is then one face, and its own corners and parts say all.
fn crossed_faces(facet: &Facet, guides: &[GuideLine], line: &Line2) -> Vec<ConvexPolygon> {
    if guides.is_empty() {
        return Vec::new();
    }
    let faces = split_by_guides(&facet.outline, guides);
    if faces.len() < 2 {
        return Vec::new();
    }
    faces.into_iter().filter(|face| crossed(&placed_corners(facet, face, line))).collect()
}

/// The step of the guide line that a narrow piece or a corner at `point` of
/// `facet` (in paper coordinates) belongs to: of the guide lines that run
/// within `within` of it, the one most nearly parallel to `line`, which makes
/// the piece narrow.
fn guide_at(facet: &Facet, guides: &[GuideLine], line: &Line2, point: DVec2, within: f64) -> Option<usize> {
    let slant = |guide: &GuideLine| facet.placement.apply_dir(guide.line.dir()).perp_dot(line.dir()).abs();
    let near = guides.iter().filter(|guide| guide.line.signed_distance(point).abs() < within);
    near.min_by(|a, b| slant(a).total_cmp(&slant(b))).map(|guide| guide.step)
}

/// The corners of `layers` that `line` goes through or passes too closely:
/// - a corner of a facet that the line crosses, at less than
///   [`FINEST_DETAIL`]: a cut would put a new corner right beside it;
/// - any corner at less than [`LENGTH_EPS`]: such a corner counts as lying
///   on the line, and a fold would move it away from the paper it is joined
///   to, by twice its distance;
/// - a corner that `guides` add to a face of the crease pattern that the line
///   crosses, at less than [`FINEST_DETAIL`]: where a guide line ends or
///   crosses another (D71).
fn near_corners(facets: &[Facet], layers: Layers, guides: &[GuideLine], line: &Line2) -> Vec<NearCorner> {
    let mut near = Vec::new();
    for (index, facet) in facets.iter().enumerate().filter(|&(index, _)| layers.holds(index)) {
        let corners = placed_corners(facet, &facet.outline, line);
        let crosses = crossed(&corners);
        let limit = if crosses { FINEST_DETAIL } else { LENGTH_EPS };
        let within = corners.iter().filter(|(_, d)| d.abs() < limit);
        near.extend(within.map(|&(at, d)| NearCorner {
            facet: index,
            at,
            grazed: d.abs() > THROUGH_CORNER,
            guide: None,
        }));
        if !crosses {
            continue;
        }
        let own = |at: DVec2| corners.iter().any(|&(corner, _)| corner.distance(at) < LENGTH_EPS);
        for face in crossed_faces(facet, guides, line) {
            for (at, d) in placed_corners(facet, &face, line) {
                if d.abs() < FINEST_DETAIL && !own(at) {
                    let on_sheet = facet.placement.inverse().apply(at);
                    let guide = guide_at(facet, guides, line, on_sheet, LENGTH_EPS);
                    near.push(NearCorner { facet: index, at, grazed: d.abs() > THROUGH_CORNER, guide });
                }
            }
        }
    }
    near
}

/// A corner of `layers` that `line` passes too closely, if there is one.
pub(crate) fn grazed_corner(
    facets: &[Facet],
    layers: Layers,
    guides: &[GuideLine],
    line: &Line2,
) -> Option<NearCorner> {
    near_corners(facets, layers, guides, line).into_iter().find(|corner| corner.grazed)
}

/// How far a fold along `moved` strays from a fold along `line`: half the
/// distance between the two places where the folds put a point of the
/// packet, at most. For a point on `line` that is its distance from `moved`;
/// for a point beside `line` the turn between the two lines counts too, with
/// the distance of the point as its lever.
///
/// The two places differ by a motion of the plane, so the distance between
/// them is largest at a corner of the packet.
fn strays(facets: &[Facet], line: &Line2, moved: &Line2) -> f64 {
    let corners = facets.iter().flat_map(|facet| facet.outline.vertices().iter().map(|&v| facet.placement.apply(v)));
    corners.map(|corner| line.reflect(corner).distance(moved.reflect(corner)) / 2.0).fold(0.0, f64::max)
}

/// A line after [`onto_near_corners`].
#[derive(Debug, Clone)]
pub(crate) struct Moved {
    pub line: Line2,
    /// The corners that the line was moved onto. Empty if it was not moved.
    pub onto: Vec<Location>,
}

/// Moves a line that passes corners of `layers` too closely onto them:
/// through the two outermost of the corners on and near it, or, if they all
/// lie in one place, through that place in the same direction. The corners
/// that `guides` add count too, see [`near_corners`].
///
/// The moved line is taken only if it stays within [`FINEST_DETAIL`] of the
/// line as constructed over the whole packet, see [`strays`], which no
/// folder could tell. A fold along it then puts every point of the paper
/// within twice [`FINEST_DETAIL`] of the place the construction asks for.
/// Two near corners that lie close together can ask for a line that turns
/// away from the constructed one; such a line is refused, and so is one
/// that still passes a corner too closely. The error is the corner that
/// the line passes too closely.
///
/// Without the move, a fold "point onto point" on a sheet of A4 is often
/// impossible: the sides of A4 are in the ratio of the square root of two
/// only up to a millimetre, so corners that meet on an exact sheet lie some
/// micrometres apart.
pub(crate) fn onto_near_corners(
    facets: &[Facet],
    layers: Layers,
    guides: &[GuideLine],
    line: Line2,
) -> Result<Moved, Fault> {
    let near = near_corners(facets, layers, guides, &line);
    let Some(grazed) = near.iter().find(|corner| corner.grazed) else {
        return Ok(Moved { line, onto: Vec::new() });
    };
    let along = |a: &&NearCorner, b: &&NearCorner| line.param(a.at).total_cmp(&line.param(b.at));
    let (Some(first), Some(last)) = (near.iter().min_by(along), near.iter().max_by(along)) else {
        return Ok(Moved { line, onto: Vec::new() });
    };
    let location = |corner: &NearCorner| corner.fault(facets).at;
    let apart = line.param(last.at) - line.param(first.at) > FINEST_DETAIL;
    let (moved, onto) = if apart {
        (Line2::through(first.at, last.at), vec![location(first), location(last)])
    } else {
        (Line2::new(first.at, line.dir()), vec![location(first)])
    };
    let moved = moved.filter(|moved| strays(facets, &line, moved) < FINEST_DETAIL).ok_or(grazed.fault(facets))?;
    match grazed_corner(facets, layers, guides, &moved) {
        Some(still) => Err(still.fault(facets)),
        None => Ok(Moved { line: moved, onto }),
    }
}

/// The narrow part, if `line` cuts one off `polygon` of `facet`: a part
/// narrower than [`FINEST_DETAIL`], marked by its longest edge, or the corner
/// that the line cuts off if that part is too small to exist. `parts` are
/// the parts of the polygon on the two sides of the line.
fn narrow_part(facet: &Facet, polygon: &ConvexPolygon, parts: &[&ConvexPolygon], line: &Line2) -> Option<Mark> {
    let corners = placed_corners(facet, polygon, line);
    let distances = || corners.iter().map(|&(_, d)| d);
    let (left, right) = (distances().fold(0.0, f64::max), distances().fold(0.0, f64::min));
    if left <= LENGTH_EPS || right >= -LENGTH_EPS {
        return None;
    }
    match parts.iter().find(|part| narrowest_width(part) < FINEST_DETAIL) {
        Some(part) if parts.len() > 1 => {
            let longest = part.edges().max_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1)));
            longest.map(|(from, to)| Mark::Segment(from, to))
        }
        // A part that the cut lost was smaller than the area tolerance:
        // it held the corner that reaches least far over the line.
        _ if parts.len() < 2 => {
            let beyond = |d: f64| if left < -right { d } else { -d };
            let corner = polygon.vertices().iter().zip(distances()).max_by(|a, b| beyond(a.1).total_cmp(&beyond(b.1)));
            corner.map(|(&corner, _)| Mark::Point(corner))
        }
        _ => None,
    }
}

/// A line must not cut a sliver off a facet of `layers`: both parts of
/// every facet that it crosses are [`FINEST_DETAIL`] wide. A line through a
/// corner at a very small angle to an edge fails, and one that crosses a
/// pointed corner near its tip. `pieces` are the facets as [`crate::piece::cut`] by the
/// line. The error is the narrow part: its longest edge, or the corner that
/// the line cuts off if that part is too small to exist.
///
/// The same holds for every face of the crease pattern that `guides` cut
/// out of these facets (D71): a line that runs within a hundredth of a
/// millimetre of a guide line, across it or beside its end, would leave a
/// face too narrow for the crease pattern to tell its creases apart. That
/// error names the guide line.
pub(crate) fn require_wide_parts(
    facets: &[Facet],
    layers: Layers,
    guides: &[GuideLine],
    pieces: &[Piece],
    line: &Line2,
) -> Result<(), Fault> {
    for parts in pieces.chunk_by(|a, b| a.origin == b.origin).filter(|parts| layers.holds(parts[0].origin)) {
        let origin = parts[0].origin;
        let facet = &facets[origin];
        let outlines: Vec<&ConvexPolygon> = parts.iter().map(|part| &part.facet.outline).collect();
        if let Some(on_sheet) = narrow_part(facet, &facet.outline, &outlines, line) {
            return Err(Fault { at: Location { facet: origin, on_sheet }, guide: None });
        }
        let to_paper = facet.placement.inverse();
        let Some(paper_line) = line.transformed(&to_paper) else {
            continue;
        };
        for face in crossed_faces(facet, guides, line) {
            let Split { left, right } = face.split(&paper_line);
            let halves: Vec<&ConvexPolygon> = left.iter().chain(&right).collect();
            if let Some(on_sheet) = narrow_part(facet, &face, &halves, line) {
                let guide = guide_at(facet, guides, line, on_sheet.middle(), FINEST_DETAIL);
                return Err(Fault { at: Location { facet: origin, on_sheet }, guide });
            }
        }
    }
    Ok(())
}

/// The line on which the flaps of a fold are numbered: the constructed line,
/// moved onto the near corners of all layers if one line serves them all.
/// It does not depend on the choice of flaps, so the same construction
/// offers the same flaps whichever of them the fold then takes. Guide lines
/// play no part here: they bound no flap.
pub(crate) fn numbering_line(facets: &[Facet], constructed: Line2) -> Moved {
    onto_near_corners(facets, Layers::All, &[], constructed).unwrap_or(Moved { line: constructed, onto: Vec::new() })
}

impl Fault {
    /// The error for the caller. It carries the nearest line that `fits`.
    /// Beside a guide line that is the guide line itself, if a fold along it
    /// fits. Otherwise it is the constructed line moved, without turning,
    /// onto the corner it passes, or onto the far end of the narrow piece,
    /// so that the line passes the piece by.
    pub fn into_error(
        self,
        facets: &[Facet],
        guides: &[GuideLine],
        constructed: &Line2,
        fits: impl Fn(Line2) -> bool,
    ) -> FoldError {
        let Fault { at, guide } = self;
        let placement = &facets[at.facet].placement;
        let through = match at.on_sheet.placed(placement) {
            Mark::Point(corner) => corner,
            Mark::Segment(from, to) => {
                let away = |point: DVec2| constructed.signed_distance(point).abs();
                if away(from) > away(to) { from } else { to }
            }
        };
        let parallel = Line2::new(through, constructed.dir());
        let Some(step) = guide else {
            return FoldError::Sliver { at, instead: parallel.filter(|&line| fits(line)) };
        };
        // The guide line on the packet, pointing the way the constructed
        // line does, so that the same side of it moves.
        let along_guide = guides.iter().filter(|guide| guide.step == step).find_map(|guide| {
            let beside = guide.line.signed_distance(at.on_sheet.middle()).abs() < FINEST_DETAIL;
            let line = guide.line.transformed(placement)?;
            let line = if line.dir().dot(constructed.dir()) < 0.0 { line.reversed() } else { line };
            beside.then_some(line)
        });
        let instead = along_guide.into_iter().chain(parallel).find(|&line| fits(line));
        FoldError::NearGuide { guide: step, at, instead }
    }
}

/// Two lines count as parallel if the sine of the angle between them is
/// below this. Across a sheet of a metre they then stay within a nanometre
/// ([`LENGTH_EPS`]) of being parallel; lines closer to parallel than that
/// would cross too far away to compute the crossing.
pub(crate) const PARALLEL_SINE: f64 = 1e-9;

/// Where a point of a line construction lies on the packet: the corner it
/// means if it lies a hair beside one ([`snapped`]).
pub(crate) fn place(facets: &[Facet], point: PaperPoint) -> Result<DVec2, FoldError> {
    locate(facets, snapped(facets, point)).ok_or(FoldError::LineUndefined)
}

/// The corner of a facet that a point of a line construction means: the
/// nearest one within [`FINEST_DETAIL`], or the point itself. A
/// coordinate written with five or six decimals lies some micrometres
/// beside the corner it names; a line through it would cut a sliver off there.
pub(crate) fn snapped(facets: &[Facet], point: PaperPoint) -> PaperPoint {
    let corners = facets.iter().flat_map(|facet| facet.outline.vertices());
    let nearest = corners.min_by(|a, b| a.distance_squared(point.0).total_cmp(&b.distance_squared(point.0)));
    match nearest {
        Some(&corner) if corner.distance(point.0) < FINEST_DETAIL => PaperPoint(corner),
        _ => point,
    }
}
