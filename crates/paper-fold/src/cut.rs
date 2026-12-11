//! The cut of a fold step or a bend: the packet cut into pieces along its
//! line (see `piece`) under the rule of the finest detail (see `detail`),
//! the pieces grouped into flaps, and the flaps that move. Shared by fold
//! steps and by the bends of the shaping stage.

use std::collections::BTreeSet;

use paper_geom::{ConvexPolygon, Line2};

use crate::construction::constructed_line;
use crate::detail::{Fault, Layers, Moved, grazed_corner, numbering_line, onto_near_corners, require_wide_parts};
use crate::guide::GuideLine;
use crate::joined::{components, joined_pairs, lies_on};
use crate::piece::{Piece, cut};
use crate::{Bend, Facet, FlapChoice, FoldError, Location, Mark, Paper};

/// A set of facets that can only move together in a fold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flap {
    /// Positions in [`crate::Packet::facets`], bottom to top. A facet that the fold
    /// line crosses belongs to the flap with its part on the left.
    pub facets: Vec<usize>,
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
    /// The error for the caller; a narrow piece comes with the nearest line
    /// that `fits`, see [`Fault::into_error`].
    fn with_advice(
        self,
        facets: &[Facet],
        guides: &[GuideLine],
        constructed: &Line2,
        fits: impl Fn(Line2) -> bool,
    ) -> FoldError {
        match self {
            CutError::Other(error) => error,
            CutError::Narrow(fault) => fault.into_error(facets, guides, constructed, fits),
        }
    }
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
/// and must leave both parts of each of them [`crate::detail::FINEST_DETAIL`] wide. A layer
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

/// The choice of flaps on a constructed line that moves the paper for which
/// `is_wanted` holds, and nothing else. `is_wanted` gets the outline of a
/// piece on the sheet. `None` if no choice does: no flap holds wanted
/// paper, or one holds other paper too.
pub(crate) fn flaps_holding(
    facets: &[Facet],
    constructed: Line2,
    is_wanted: impl Fn(&ConvexPolygon) -> bool,
) -> Option<FlapChoice> {
    let numbered = numbering_line(facets, constructed).line;
    let pieces = cut(facets, &numbered);
    let groups = flap_groups(&pieces, &numbered);
    let mut chosen = Vec::new();
    for (index, group) in groups.iter().enumerate() {
        let wanted = group.iter().filter(|&&piece| is_wanted(&pieces[piece].facet.outline)).count();
        match wanted {
            0 => {}
            all if all == group.len() => chosen.push(index),
            _ => return None,
        }
    }
    match chosen.len() {
        0 => None,
        all if all == groups.len() => Some(FlapChoice::All),
        _ => Some(FlapChoice::Only(chosen)),
    }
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

/// Cuts the facets along a bend of the shape, which needs no guide lines
/// kept clear (D71). Returns the cut and the parts after it, in the order
/// of [`settle`].
pub(crate) fn cut_bend(paper: &Paper, facets: &[Facet], bend: &Bend) -> Result<(Cut, Vec<Part>), FoldError> {
    let constructed = constructed_line(paper, facets, &bend.line)?;
    let cut = cut_for(facets, &[], constructed, &bend.flaps)?;
    let parts = settle(facets, cut.pieces.clone(), &cut.moving);
    Ok((cut, parts))
}
