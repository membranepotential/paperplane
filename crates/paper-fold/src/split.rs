//! Cutting the packet along a fold line and grouping the pieces into flaps.
//! Shared by fold steps and by the bends of the shaping stage.

use std::collections::BTreeSet;

use paper_geom::{ConvexPolygon, DVec2, LENGTH_EPS, Line2, Side, Split};

use crate::{Facet, FlapChoice, FoldError};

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

/// A corner of a facet on or near a line, in packet coordinates.
#[derive(Debug, Clone, Copy)]
struct NearCorner {
    at: DVec2,
    /// True if the line passes the corner without going through it.
    grazed: bool,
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

    fn of<'f>(&self, facets: &'f [Facet]) -> impl Iterator<Item = &'f Facet> {
        facets.iter().enumerate().filter(|&(facet, _)| self.holds(facet)).map(|(_, facet)| facet)
    }
}

/// The corners of `layers` that `line` goes through or passes too closely:
/// - a corner of a facet that the line crosses, at less than
///   [`FINEST_DETAIL`]: a cut would put a new corner right beside it;
/// - any corner at less than [`LENGTH_EPS`]: such a corner counts as lying
///   on the line, and a fold would move it away from the paper it is joined
///   to, by twice its distance.
fn near_corners(facets: &[Facet], layers: Layers, line: &Line2) -> Vec<NearCorner> {
    let mut near = Vec::new();
    for facet in layers.of(facets) {
        let corners: Vec<(DVec2, f64)> = facet
            .outline
            .vertices()
            .iter()
            .map(|&corner| facet.placement.apply(corner))
            .map(|corner| (corner, line.signed_distance(corner)))
            .collect();
        let crosses = corners.iter().any(|&(_, d)| d > LENGTH_EPS) && corners.iter().any(|&(_, d)| d < -LENGTH_EPS);
        let limit = if crosses { FINEST_DETAIL } else { LENGTH_EPS };
        let within = corners.iter().filter(|(_, d)| d.abs() < limit);
        near.extend(within.map(|&(at, d)| NearCorner { at, grazed: d.abs() > THROUGH_CORNER }));
    }
    near
}

fn grazes_a_corner(facets: &[Facet], layers: Layers, line: &Line2) -> bool {
    near_corners(facets, layers, line).iter().any(|corner| corner.grazed)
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

/// Moves a line that passes corners of `layers` too closely onto them:
/// through the two outermost of the corners on and near it, or, if they all
/// lie in one place, through that place in the same direction.
///
/// The moved line is taken only if it stays within [`FINEST_DETAIL`] of the
/// line as constructed over the whole packet, see [`strays`], which no
/// folder could tell. A fold along it then puts every point of the paper
/// within twice [`FINEST_DETAIL`] of the place the construction asks for.
/// Two near corners that lie close together can ask for a line that turns
/// away from the constructed one; such a line is refused, and so is one
/// that still passes a corner too closely.
///
/// Without the move, a fold "point onto point" on a sheet of A4 is often
/// impossible: the sides of A4 are in the ratio of the square root of two
/// only up to a millimetre, so corners that meet on an exact sheet lie some
/// micrometres apart.
pub(crate) fn onto_near_corners(facets: &[Facet], layers: Layers, line: Line2) -> Result<Line2, FoldError> {
    let near = near_corners(facets, layers, &line);
    if !near.iter().any(|corner| corner.grazed) {
        return Ok(line);
    }
    let along = |a: &&NearCorner, b: &&NearCorner| line.param(a.at).total_cmp(&line.param(b.at));
    let (Some(first), Some(last)) = (near.iter().min_by(along), near.iter().max_by(along)) else {
        return Ok(line);
    };
    let apart = line.param(last.at) - line.param(first.at) > FINEST_DETAIL;
    let moved = if apart { Line2::through(first.at, last.at) } else { Line2::new(first.at, line.dir()) };
    moved
        .filter(|moved| strays(facets, &line, moved) < FINEST_DETAIL && !grazes_a_corner(facets, layers, moved))
        .ok_or(FoldError::Sliver)
}

/// A line must not cut a sliver off a facet of `layers`: both parts of
/// every facet that it crosses are [`FINEST_DETAIL`] wide. A line through a
/// corner at a very small angle to an edge fails, and one that crosses a
/// pointed corner near its tip. `pieces` are the facets as [`cut`] by the
/// line.
fn require_wide_parts(facets: &[Facet], layers: Layers, pieces: &[Piece], line: &Line2) -> Result<(), FoldError> {
    for parts in pieces.chunk_by(|a, b| a.origin == b.origin).filter(|parts| layers.holds(parts[0].origin)) {
        let facet = &facets[parts[0].origin];
        let mut distances =
            facet.outline.vertices().iter().map(|&corner| line.signed_distance(facet.placement.apply(corner)));
        let crosses = distances.clone().any(|d| d > LENGTH_EPS) && distances.any(|d| d < -LENGTH_EPS);
        // A part that the cut lost was smaller than the area tolerance.
        let wide_parts =
            parts.len() > 1 && parts.iter().all(|part| narrowest_width(&part.facet.outline) >= FINEST_DETAIL);
        if crosses && !wide_parts {
            return Err(FoldError::Sliver);
        }
    }
    Ok(())
}

/// The line of a crease step must not cut a sliver off any facet: it passes
/// no corner too closely, see [`near_corners`], and leaves no narrow part,
/// see [`require_wide_parts`].
pub(crate) fn require_no_sliver(facets: &[Facet], pieces: &[Piece], line: &Line2) -> Result<(), FoldError> {
    if grazes_a_corner(facets, Layers::All, line) {
        return Err(FoldError::Sliver);
    }
    require_wide_parts(facets, Layers::All, pieces, line)
}

/// The packet cut for a fold or a bend.
#[derive(Debug, Clone)]
pub(crate) struct Cut {
    /// The line of the fold, on the packet.
    pub line: Line2,
    /// All facets, split where `line` crosses them.
    pub pieces: Vec<Piece>,
    /// Positions in `pieces` of the pieces that move.
    pub moving: BTreeSet<usize>,
}

/// The line on which the flaps of a fold are numbered: the constructed line,
/// moved onto the near corners of all layers if one line serves them all.
/// It does not depend on the choice of flaps, so the same construction
/// offers the same flaps whichever of them the fold then takes.
pub(crate) fn numbering_line(facets: &[Facet], constructed: Line2) -> Line2 {
    onto_near_corners(facets, Layers::All, constructed).unwrap_or(constructed)
}

/// Cuts the packet along a constructed line for a fold or bend of the
/// chosen flaps.
///
/// Only paper that the fold moves counts for the sliver rule: the line is
/// moved onto the near corners of these facets, see [`onto_near_corners`],
/// and must leave both parts of each of them [`FINEST_DETAIL`] wide. A layer
/// that stays where it is gets no crease, so the line may pass its corners
/// as closely as it likes.
pub(crate) fn cut_for(facets: &[Facet], constructed: Line2, choice: &FlapChoice) -> Result<Cut, FoldError> {
    let numbered = numbering_line(facets, constructed);
    let pieces = cut(facets, &numbered);
    let moving = choose(&flap_groups(&pieces, &numbered), choice)?;
    let moved: BTreeSet<usize> = moving.iter().map(|&piece| pieces[piece].origin).collect();
    let layers = Layers::Moved(&moved);
    let found = if grazes_a_corner(facets, layers, &numbered) {
        // No line serves all layers, so `numbered` is the constructed line.
        // Move it onto the corners of the paper that the fold moves. The
        // flaps on the moved line must be the same paper.
        let line = onto_near_corners(facets, layers, constructed)?;
        let pieces = cut(facets, &line);
        let chosen = |group: &&Vec<usize>| group.iter().any(|&piece| moved.contains(&pieces[piece].origin));
        let moving: BTreeSet<usize> = flap_groups(&pieces, &line).iter().filter(chosen).flatten().copied().collect();
        if moving.iter().any(|&piece| !moved.contains(&pieces[piece].origin)) {
            return Err(FoldError::Sliver);
        }
        Cut { line, pieces, moving }
    } else {
        Cut { line: numbered, pieces, moving }
    };
    require_wide_parts(facets, layers, &found.pieces, &found.line)?;
    Ok(found)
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
    // Union-find over positions in `left`.
    let mut root: Vec<usize> = (0..left.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for Joined { lower, upper, edge } in joined_pairs(left.iter().map(|&piece| &pieces[piece].facet.outline)) {
        if !lies_on(&pieces[left[lower]].facet, edge, line) {
            let (a, b) = (find(&mut root, lower), find(&mut root, upper));
            root[a] = b;
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_of_root = vec![usize::MAX; left.len()];
    for (i, &piece) in left.iter().enumerate() {
        let r = find(&mut root, i);
        if group_of_root[r] == usize::MAX {
            group_of_root[r] = groups.len();
            groups.push(Vec::new());
        }
        groups[group_of_root[r]].push(piece);
    }
    // Each group is already ascending; the topmost piece decides the order.
    groups.sort_by_key(|group| std::cmp::Reverse(group.last().copied()));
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
