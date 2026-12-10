//! Cutting the packet along a fold line and grouping the pieces into flaps.
//! Shared by fold steps and by the bends of the shaping stage.

use std::collections::BTreeSet;

use paper_geom::{ConvexPolygon, DVec2, LENGTH_EPS, Line2, Side, Split};

use crate::crease_pattern::{GuideLine, split_by_guides};
use crate::{Facet, Flap, FlapChoice, FoldError, Location, Mark};

/// The smallest rectangle along the coordinate axes that holds a polygon.
/// Two polygons whose rectangles lie apart share neither area nor an edge,
/// which saves the exact test for most pairs of facets.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bounds {
    min: DVec2,
    max: DVec2,
}

impl Bounds {
    pub fn of(polygon: &ConvexPolygon) -> Self {
        Bounds::around(polygon.vertices().iter().copied())
    }

    /// The smallest rectangle that holds all the points.
    pub fn around(points: impl IntoIterator<Item = DVec2>) -> Self {
        let none = (DVec2::INFINITY, DVec2::NEG_INFINITY);
        let (min, max) = points.into_iter().fold(none, |(lo, hi), point| (lo.min(point), hi.max(point)));
        Bounds { min, max }
    }

    /// True if the rectangles overlap or touch.
    pub fn touches(&self, other: &Bounds) -> bool {
        (self.min - other.max).max_element() <= LENGTH_EPS && (other.min - self.max).max_element() <= LENGTH_EPS
    }

    /// True if the rectangles share some area.
    pub fn overlaps(&self, other: &Bounds) -> bool {
        (self.min - other.max).max_element() < -LENGTH_EPS && (other.min - self.max).max_element() < -LENGTH_EPS
    }
}

/// Calls `found` with the positions of every two rectangles that touch or
/// overlap, the lower position first.
///
/// The rectangles are sorted along one axis and each is compared only with
/// those that begin before it ends. Facets on the sheet lie side by side, so
/// the cost grows about in step with their number, not with its square.
/// Rectangles that all lie on each other, as the layers of a pile do on the
/// packet, are still compared each with each.
pub(crate) fn for_touching(bounds: &[Bounds], mut found: impl FnMut(usize, usize)) {
    // Sweep along the axis on which the rectangles are short compared with
    // the whole: long strips side by side all overlap along their length.
    let all = Bounds::around(bounds.iter().flat_map(|b| [b.min, b.max]));
    let lengths: DVec2 = bounds.iter().map(|b| b.max - b.min).sum();
    let share = lengths / (all.max - all.min).max(DVec2::splat(LENGTH_EPS));
    let along = |point: DVec2| if share.x <= share.y { point.x } else { point.y };
    let mut order: Vec<usize> = (0..bounds.len()).collect();
    order.sort_by(|&a, &b| along(bounds[a].min).total_cmp(&along(bounds[b].min)));
    for (at, &first) in order.iter().enumerate() {
        for &second in &order[at + 1..] {
            if along(bounds[second].min) - along(bounds[first].max) > LENGTH_EPS {
                break;
            }
            if bounds[first].touches(&bounds[second]) {
                found(first.min(second), first.max(second));
            }
        }
    }
}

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
        let parts: Vec<ConvexPolygon> = match Line2::new(to_paper.apply(line.point()), to_paper.apply_dir(line.dir())) {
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
struct NearCorner {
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
struct Fault {
    at: Location,
    guide: Option<usize>,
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
fn grazed_corner(facets: &[Facet], layers: Layers, guides: &[GuideLine], line: &Line2) -> Option<NearCorner> {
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
fn onto_near_corners(facets: &[Facet], layers: Layers, guides: &[GuideLine], line: Line2) -> Result<Moved, Fault> {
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
/// pointed corner near its tip. `pieces` are the facets as [`cut`] by the
/// line. The error is the narrow part: its longest edge, or the corner that
/// the line cuts off if that part is too small to exist.
///
/// The same holds for every face of the crease pattern that `guides` cut
/// out of these facets (D71): a line that runs within a hundredth of a
/// millimetre of a guide line, across it or beside its end, would leave a
/// face too narrow for the crease pattern to tell its creases apart. That
/// error names the guide line.
fn require_wide_parts(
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
        let Some(paper_line) = Line2::new(to_paper.apply(line.point()), to_paper.apply_dir(line.dir())) else {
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

/// The packet cut along the line of a step or a bend.
#[derive(Debug, Clone)]
pub(crate) struct Cut {
    /// The line, on the packet.
    pub line: Line2,
    /// The corners that the line was moved onto from the constructed line.
    pub onto: Vec<Location>,
    /// All facets, split where `line` crosses them.
    pub pieces: Vec<Piece>,
    /// The flaps that the choice could name, from the top of the packet
    /// down. Empty for a crease step.
    pub flaps: Vec<Flap>,
    /// Positions in `pieces` of the pieces that move. Empty for a crease step.
    pub moving: BTreeSet<usize>,
}

/// Why a cut is refused: a piece too narrow, or anything else.
enum CutError {
    Narrow(Fault),
    Other(FoldError),
}

impl From<FoldError> for CutError {
    fn from(error: FoldError) -> Self {
        CutError::Other(error)
    }
}

impl CutError {
    /// The error for the caller. A narrow piece carries the nearest line
    /// that `fits`. Beside a guide line that is the guide line itself, if a
    /// fold along it fits. Otherwise it is the constructed line moved,
    /// without turning, onto the corner it passes, or onto the far end of
    /// the narrow piece, so that the line passes the piece by.
    fn with_advice(
        self,
        facets: &[Facet],
        guides: &[GuideLine],
        constructed: &Line2,
        fits: impl Fn(Line2) -> bool,
    ) -> FoldError {
        let Fault { at, guide } = match self {
            CutError::Other(error) => return error,
            CutError::Narrow(fault) => fault,
        };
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
            let line = Line2::new(placement.apply(guide.line.point()), placement.apply_dir(guide.line.dir()))?;
            let line = if line.dir().dot(constructed.dir()) < 0.0 { line.reversed() } else { line };
            beside.then_some(line)
        });
        let instead = along_guide.into_iter().chain(parallel).find(|&line| fits(line));
        FoldError::NearGuide { guide: step, at, instead }
    }
}

/// The line on which the flaps of a fold are numbered: the constructed line,
/// moved onto the near corners of all layers if one line serves them all.
/// It does not depend on the choice of flaps, so the same construction
/// offers the same flaps whichever of them the fold then takes. Guide lines
/// play no part here: they bound no flap.
pub(crate) fn numbering_line(facets: &[Facet], constructed: Line2) -> Moved {
    onto_near_corners(facets, Layers::All, &[], constructed).unwrap_or(Moved { line: constructed, onto: Vec::new() })
}

/// The flaps on the left of `line`, as lists of positions in the packet.
pub(crate) fn flaps_of(pieces: &[Piece], groups: &[Vec<usize>]) -> Vec<Flap> {
    groups.iter().map(|group| Flap { facets: group.iter().map(|&piece| pieces[piece].origin).collect() }).collect()
}

fn try_cut_for(
    facets: &[Facet],
    guides: &[GuideLine],
    constructed: Line2,
    choice: &FlapChoice,
) -> Result<Cut, CutError> {
    let numbered = numbering_line(facets, constructed);
    let pieces = cut(facets, &numbered.line);
    let groups = flap_groups(&pieces, &numbered.line);
    let flaps = flaps_of(&pieces, &groups);
    let moving = choose(&groups, choice)?;
    let moved: BTreeSet<usize> = moving.iter().map(|&piece| pieces[piece].origin).collect();
    let layers = Layers::Moved(&moved);
    let found = if grazed_corner(facets, layers, guides, &numbered.line).is_some() {
        // No line serves all layers, so the flaps were numbered on the
        // constructed line. Move it onto the corners of the paper that the
        // fold moves. The flaps on the moved line must be the same paper.
        let Moved { line, onto } = onto_near_corners(facets, layers, guides, constructed).map_err(CutError::Narrow)?;
        let pieces = cut(facets, &line);
        let chosen = |group: &&Vec<usize>| group.iter().any(|&piece| moved.contains(&pieces[piece].origin));
        let moving: BTreeSet<usize> = flap_groups(&pieces, &line).iter().filter(chosen).flatten().copied().collect();
        if let Some(&other) = moving.iter().find(|&&piece| !moved.contains(&pieces[piece].origin)) {
            let corner = pieces[other].facet.outline.centroid();
            let at = Location { facet: pieces[other].origin, on_sheet: Mark::Point(corner) };
            return Err(CutError::Narrow(Fault { at, guide: None }));
        }
        Cut { line, onto, pieces, flaps, moving }
    } else {
        Cut { line: numbered.line, onto: numbered.onto, pieces, flaps, moving }
    };
    require_wide_parts(facets, layers, guides, &found.pieces, &found.line).map_err(CutError::Narrow)?;
    Ok(found)
}

/// Cuts the packet along a constructed line for a fold or bend of the
/// chosen flaps.
///
/// Only paper that the fold moves counts for the sliver rule: the line is
/// moved onto the near corners of these facets, see [`onto_near_corners`],
/// and must leave both parts of each of them [`FINEST_DETAIL`] wide. A layer
/// that stays where it is gets no crease, so the line may pass its corners
/// as closely as it likes. A fold step passes the guide lines of its packet
/// as `guides`, so that the rule holds for the faces of the crease pattern
/// too (D71); a bend passes none, for it never enters the crease pattern.
pub(crate) fn cut_for(
    facets: &[Facet],
    guides: &[GuideLine],
    constructed: Line2,
    choice: &FlapChoice,
) -> Result<Cut, FoldError> {
    try_cut_for(facets, guides, constructed, choice).map_err(|error| {
        error.with_advice(facets, guides, &constructed, |line| try_cut_for(facets, guides, line, choice).is_ok())
    })
}

fn try_cut_all(facets: &[Facet], guides: &[GuideLine], constructed: Line2) -> Result<Cut, CutError> {
    let Moved { line, onto } = onto_near_corners(facets, Layers::All, guides, constructed).map_err(CutError::Narrow)?;
    let pieces = cut(facets, &line);
    require_wide_parts(facets, Layers::All, guides, &pieces, &line).map_err(CutError::Narrow)?;
    Ok(Cut { line, onto, pieces, flaps: Vec::new(), moving: BTreeSet::new() })
}

/// Cuts the packet along a constructed line for a crease step, which marks
/// every layer that the line crosses: the sliver rule looks at all of them,
/// and at the faces that the `guides` of the packet cut out of them (D71).
pub(crate) fn cut_all(facets: &[Facet], guides: &[GuideLine], constructed: Line2) -> Result<Cut, FoldError> {
    try_cut_all(facets, guides, constructed).map_err(|error| {
        error.with_advice(facets, guides, &constructed, |line| try_cut_all(facets, guides, line).is_ok())
    })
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

/// Groups the pieces on the left of `line` into flaps: sets connected through
/// shared paper edges that do not lie on the line. Each flap lists piece
/// positions bottom to top; the flaps are ordered from the top of the packet down.
pub(crate) fn flap_groups(pieces: &[Piece], line: &Line2) -> Vec<Vec<usize>> {
    let left: Vec<usize> = (0..pieces.len()).filter(|&i| pieces[i].left).collect();
    let links = joined_pairs(left.iter().map(|&piece| &pieces[piece].facet.outline))
        .into_iter()
        .filter(|joined| !lies_on(&pieces[left[joined.lower]].facet, joined.edge, line))
        .map(|joined| (joined.lower, joined.upper));
    let mut groups: Vec<Vec<usize>> =
        components(left.len(), links).into_iter().map(|group| group.into_iter().map(|i| left[i]).collect()).collect();
    // Each group is already ascending; the topmost piece decides the order.
    groups.sort_by_key(|group| std::cmp::Reverse(group.last().copied()));
    groups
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

/// The pieces that move, from the player's choice of flaps. A line with no
/// paper on its left has no flaps to choose from.
pub(crate) fn choose(groups: &[Vec<usize>], choice: &FlapChoice) -> Result<BTreeSet<usize>, FoldError> {
    if groups.is_empty() {
        return Err(FoldError::LineMissesPaper);
    }
    let chosen: BTreeSet<usize> = match choice {
        FlapChoice::All => groups.iter().flatten().copied().collect(),
        FlapChoice::Only(indices) => {
            let mut chosen = BTreeSet::new();
            for &index in indices {
                chosen.extend(groups.get(index).ok_or(FoldError::NoSuchFlap { index })?);
            }
            chosen
        }
    };
    if chosen.is_empty() { Err(FoldError::NoFlapChosen) } else { Ok(chosen) }
}

/// A facet of the packet during a fold, before it moves.
#[derive(Debug, Clone)]
pub(crate) struct Part {
    pub facet: Facet,
    /// Position of the facet it came from, in the uncut list.
    pub origin: usize,
    pub moving: bool,
}

/// Undoes the cut where it is not needed: a facet whose left part stays is
/// kept whole, so that only folded paper gets a crease.
pub(crate) fn settle(facets: &[Facet], pieces: Vec<Piece>, moving: &BTreeSet<usize>) -> Vec<Part> {
    let mut parts = Vec::with_capacity(pieces.len());
    let indexed: Vec<(usize, Piece)> = pieces.into_iter().enumerate().collect();
    for same_facet in indexed.chunk_by(|(_, a), (_, b)| a.origin == b.origin) {
        let origin = same_facet[0].1.origin;
        if same_facet.iter().any(|(i, _)| moving.contains(i)) {
            parts.extend(same_facet.iter().map(|(i, piece)| Part {
                facet: piece.facet.clone(),
                origin,
                moving: moving.contains(i),
            }));
        } else {
            parts.push(Part { facet: facets[origin].clone(), origin, moving: false });
        }
    }
    parts
}
