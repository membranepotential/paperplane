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
        let corners = polygon.vertices().iter();
        let (min, max) = corners.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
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
            pieces.push(Piece { facet: Facet { outline, ..facet.clone() }, origin, left });
        }
    }
    pieces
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
    let bounds: Vec<Bounds> = left.iter().map(|&piece| Bounds::of(&pieces[piece].facet.outline)).collect();
    for i in 0..left.len() {
        for j in i + 1..left.len() {
            let (a, b) = (&pieces[left[i]].facet, &pieces[left[j]].facet);
            let joined = bounds[i].touches(&bounds[j])
                && shared_edge(&a.outline, &b.outline).is_some_and(|edge| !lies_on(a, edge, line));
            if joined {
                let (ri, rj) = (find(&mut root, i), find(&mut root, j));
                root[ri] = rj;
            }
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
