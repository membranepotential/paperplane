//! How a fold step moves its paper and where that paper lands in the
//! layers: a fold, a tuck (D43) or a reverse fold (D44). See
//! `docs/folding/tucks-and-reverse-folds.md`.
//!
//! Every move mirrors the paper it moves across the fold line. The moved
//! paper falls into one or two **halves** that each turn over as one piece,
//! up (valley) or down (mountain). A half lands either outside all paper,
//! as a plain fold does, or against the paper it hangs on. The new order
//! of the layers is, from the bottom up: the staying paper below every
//! half, the lower half, the staying paper between the halves, the upper
//! half, the staying paper above every half.
//!
//! Why that order is one paper can take: a half that lands against its
//! paper has above it the staying facets that lie above that paper in the
//! pile and not below it. That set is closed upward: whatever lies on one
//! of its facets lies above the paper too, and is not below it, or the pile
//! would run in a circle. So its rest is closed downward, and splitting the
//! staying facets there never puts a facet under one that it lay on.

use std::collections::BTreeSet;

use paper_geom::{ConvexPolygon, Line2, Side};

use crate::split::{Bounds, Joined, components, for_touching, lies_on};
use crate::stack::{edge_lines, overlap};
use crate::{Direction, Facet, FlapChoice, LineSpec, Mark, ReverseWay, Step};

/// How a fold step moves its paper: the three kinds of step that move
/// paper, without their line and flaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    Fold(Direction),
    Tuck(Direction),
    Reverse(ReverseWay),
}

impl Motion {
    /// The motion of a step and its choice of flaps. `None` for a crease
    /// step, which moves nothing.
    pub fn of(step: &Step) -> Option<(Motion, &FlapChoice)> {
        match step {
            Step::Crease(_) => None,
            Step::Fold { direction, flaps, .. } => Some((Motion::Fold(*direction), flaps)),
            Step::Tuck { direction, flaps, .. } => Some((Motion::Tuck(*direction), flaps)),
            Step::Reverse { way, flaps, .. } => Some((Motion::Reverse(*way), flaps)),
        }
    }

    /// The step that moves paper this way.
    pub fn step(self, line: LineSpec, flaps: FlapChoice) -> Step {
        match self {
            Motion::Fold(direction) => Step::Fold { line, direction, flaps },
            Motion::Tuck(direction) => Step::Tuck { line, direction, flaps },
            Motion::Reverse(way) => Step::Reverse { line, way, flaps },
        }
    }

    /// True if both are the same kind of move, folded either way: a tuck is
    /// no partner of a fold, which lies elsewhere in the layers (D45).
    pub fn same_kind(self, other: Motion) -> bool {
        match (self, other) {
            (Motion::Fold(_), Motion::Fold(_)) | (Motion::Tuck(_), Motion::Tuck(_)) => true,
            (Motion::Reverse(a), Motion::Reverse(b)) => a == b,
            _ => false,
        }
    }

    /// The same move seen from the other side of the paper: a fold or tuck
    /// turns the other way. Inside and outside look the same from either
    /// side, so a reverse fold stays as it is.
    pub fn turned_over(self) -> Motion {
        let other = |direction| match direction {
            Direction::Valley => Direction::Mountain,
            Direction::Mountain => Direction::Valley,
        };
        match self {
            Motion::Fold(direction) => Motion::Fold(other(direction)),
            Motion::Tuck(direction) => Motion::Tuck(other(direction)),
            Motion::Reverse(way) => Motion::Reverse(way),
        }
    }
}

/// Where a half lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Landing {
    /// On top of all paper it covers (valley) or under all of it (mountain).
    Outside,
    /// Right on the paper it hangs on (valley) or right under it (mountain).
    Against {
        /// Positions of the staying pieces that the half is joined to along
        /// the fold line.
        hangs_on: Vec<usize>,
    },
}

/// Moved paper that turns over as one piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Half {
    /// Positions of its pieces, bottom to top as they lie before the step.
    pub members: Vec<usize>,
    pub direction: Direction,
    pub landing: Landing,
}

/// Why the moved paper of a reverse fold is no flap with a spine at the
/// line: the piece where it shows, and a place on it on the sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NoSpineAt {
    pub piece: usize,
    pub on_sheet: Mark,
}

/// The halves of the moved paper, the lower one first.
///
/// `pieces` are the facets of the packet, cut along `line`, bottom to top,
/// each with true if it moves; `joined` are the pairs of them that share an
/// edge on the sheet.
pub(crate) fn halves(
    pieces: &[(&Facet, bool)],
    joined: &[Joined],
    line: &Line2,
    motion: Motion,
) -> Result<Vec<Half>, NoSpineAt> {
    let moving: Vec<usize> = (0..pieces.len()).filter(|&piece| pieces[piece].1).collect();
    match motion {
        Motion::Fold(direction) => Ok(vec![Half { members: moving, direction, landing: Landing::Outside }]),
        Motion::Tuck(direction) => {
            let hangs_on = hangs_on(pieces, joined, line, &moving);
            Ok(vec![Half { members: moving, direction, landing: Landing::Against { hangs_on } }])
        }
        Motion::Reverse(way) => {
            let [lower, upper] = split_at_spine(pieces, joined, line, &moving)?;
            let (lower_turns, upper_turns) = match way {
                ReverseWay::Inside => (Direction::Valley, Direction::Mountain),
                ReverseWay::Outside => (Direction::Mountain, Direction::Valley),
            };
            let mut found = Vec::with_capacity(2);
            for (members, direction) in [(lower, lower_turns), (upper, upper_turns)] {
                let hangs_on = hangs_on(pieces, joined, line, &members);
                if hangs_on.is_empty() {
                    // The half is joined to the other half only: it is no
                    // layer of the flap that hangs on the paper at the line.
                    let top = members.last().copied().unwrap_or_default();
                    return Err(NoSpineAt { piece: top, on_sheet: Mark::Point(pieces[top].0.outline.centroid()) });
                }
                found.push(Half { members, direction, landing: Landing::Against { hangs_on } });
            }
            Ok(found)
        }
    }
}

/// The staying pieces that `members` are joined to along `line`.
fn hangs_on(pieces: &[(&Facet, bool)], joined: &[Joined], line: &Line2, members: &[usize]) -> Vec<usize> {
    let found: BTreeSet<usize> = joined
        .iter()
        .filter_map(|joined| {
            let (member, other) = if members.contains(&joined.lower) {
                (joined.lower, joined.upper)
            } else if members.contains(&joined.upper) {
                (joined.upper, joined.lower)
            } else {
                return None;
            };
            (!pieces[other].1 && lies_on(pieces[member].0, joined.edge, line)).then_some(other)
        })
        .collect();
    found.into_iter().collect()
}

/// Two lines that are the same line, up to [`LENGTH_EPS`].
fn same_line(a: &Line2, b: &Line2) -> bool {
    a.dir().perp_dot(b.dir()).abs() < 1e-9 && a.side(b.point()) == Side::On
}

/// Splits the moved paper of a reverse fold at its spine (D44): the line of
/// the folded creases inside it that end on the fold line. There must be
/// exactly one such line, and cut along it the paper must fall into two
/// halves. Returns them, the lower one first: the one without the topmost
/// moved piece.
fn split_at_spine(
    pieces: &[(&Facet, bool)],
    joined: &[Joined],
    line: &Line2,
    moving: &[usize],
) -> Result<[Vec<usize>; 2], NoSpineAt> {
    let top = moving.last().copied().unwrap_or_default();
    let flap_point = NoSpineAt { piece: top, on_sheet: Mark::Point(pieces[top].0.outline.centroid()) };
    // The creases inside the moved paper, as segments on the packet, each
    // with its line if the paper is folded onto itself there.
    let inside: Vec<(&Joined, Option<Line2>)> = joined
        .iter()
        .filter(|joined| pieces[joined.lower].1 && pieces[joined.upper].1)
        .map(|joined| {
            let placement = &pieces[joined.lower].0.placement;
            let on_packet = Line2::through(placement.apply(joined.edge.0), placement.apply(joined.edge.1));
            let side = |piece: usize, crease: &Line2| {
                crease.signed_distance(pieces[piece].0.packet_outline().centroid()) > 0.0
            };
            let folded = on_packet.filter(|crease| side(joined.lower, crease) == side(joined.upper, crease));
            (joined, folded)
        })
        .collect();
    let on_fold_line = |joined: &Joined| {
        let placement = &pieces[joined.lower].0.placement;
        [joined.edge.0, joined.edge.1].map(|end| line.side(placement.apply(end)) == Side::On)
    };
    let mut spines: Vec<(Line2, &Joined)> = Vec::new();
    for (joined, folded) in &inside {
        let Some(crease) = folded else { continue };
        let [a, b] = on_fold_line(joined);
        // A crease along the fold line is the fold itself, not a spine.
        if (a || b) && !(a && b) && !spines.iter().any(|(spine, _)| same_line(spine, crease)) {
            spines.push((*crease, joined));
        }
    }
    let spine = match spines.as_slice() {
        [(spine, _)] => *spine,
        [] => return Err(flap_point),
        [_, (_, second), ..] => {
            return Err(NoSpineAt { piece: second.lower, on_sheet: Mark::Segment(second.edge.0, second.edge.1) });
        }
    };
    let position = |piece: usize| moving.binary_search(&piece).unwrap_or_default();
    let links = inside
        .iter()
        .filter(|(joined, folded)| {
            let placement = &pieces[joined.lower].0.placement;
            let on_spine =
                [joined.edge.0, joined.edge.1].iter().all(|&end| spine.side(placement.apply(end)) == Side::On);
            !(folded.is_some() && on_spine)
        })
        .map(|(joined, _)| (position(joined.lower), position(joined.upper)));
    let parts: Vec<Vec<usize>> = components(moving.len(), links)
        .into_iter()
        .map(|group| group.into_iter().map(|at| moving[at]).collect())
        .collect();
    match <[Vec<usize>; 2]>::try_from(parts) {
        Ok([first, second]) if first.contains(&top) => Ok([second, first]),
        Ok(halves) => Ok(halves),
        Err(_) => Err(flap_point),
    }
}

/// Where the halves of a step land among the staying pieces.
#[derive(Debug, Clone)]
pub(crate) struct Plan {
    halves: Vec<Half>,
    /// For each half, for each piece: true if the piece stays and lies
    /// above the half after the step.
    above: Vec<Vec<bool>>,
}

impl Plan {
    /// `outlines` are the pieces on the packet before the step, bottom to
    /// top; `moving` says which of them move. `halves` come the lower one
    /// first.
    ///
    /// The upper half lies on the lower one, so whatever stays above the
    /// upper half must stay above the lower half too. If a staying piece
    /// would lie above the upper half and below the lower one, the halves
    /// cannot both land where they must: the error is that piece.
    pub fn new(outlines: &[ConvexPolygon], moving: &[bool], halves: Vec<Half>) -> Result<Plan, usize> {
        let against = |half: &Half| matches!(half.landing, Landing::Against { .. });
        let piles = halves.iter().any(against).then(|| Piles::of(outlines, moving));
        let above: Vec<Vec<bool>> = halves.iter().map(|half| lies_above(half, moving, piles.as_ref())).collect();
        if let [lower, upper] = above.as_slice()
            && let Some(between) = (0..moving.len()).find(|&piece| upper[piece] && !lower[piece])
        {
            return Err(between);
        }
        Ok(Plan { halves, above })
    }

    pub fn halves(&self) -> &[Half] {
        &self.halves
    }

    /// True if the staying piece `piece` may lie in the way of half `half`
    /// before the step: it stays on the same side of the half after it, so
    /// the half slides under or over it. A half that rises may pass only
    /// under paper that stays above it; one that drops only over paper that
    /// stays below it.
    pub fn passes(&self, half: usize, piece: usize) -> bool {
        match self.halves[half].direction {
            Direction::Valley => self.above[half][piece],
            Direction::Mountain => !self.above[half][piece],
        }
    }

    /// The positions of the pieces in their order after the step, bottom
    /// to top. Each half lies reversed, as a fold turns it over.
    pub fn order(&self, moving: &[bool]) -> Vec<usize> {
        let count = moving.len();
        let slot = |piece: usize| self.above.iter().filter(|above| above[piece]).count();
        let staying_in = |wanted: usize| (0..count).filter(move |&piece| !moving[piece] && slot(piece) == wanted);
        let mut order = Vec::with_capacity(count);
        for (at, half) in self.halves.iter().enumerate() {
            order.extend(staying_in(at));
            order.extend(half.members.iter().rev());
        }
        order.extend(staying_in(self.halves.len()));
        order
    }
}

/// For each piece: true if it stays and lies above `half` after the step.
/// `piles` is known whenever a half lands against its paper.
fn lies_above(half: &Half, moving: &[bool], piles: Option<&Piles>) -> Vec<bool> {
    let staying = |piece: usize| !moving[piece];
    match (&half.landing, half.direction, piles) {
        (Landing::Outside, Direction::Valley, _) | (Landing::Against { .. }, Direction::Valley, None) => {
            vec![false; moving.len()]
        }
        (Landing::Outside, Direction::Mountain, _) | (Landing::Against { .. }, Direction::Mountain, None) => {
            (0..moving.len()).map(staying).collect()
        }
        (Landing::Against { hangs_on }, direction, Some(piles)) => {
            let (up, down) = (piles.reachable(hangs_on, true), piles.reachable(hangs_on, false));
            (0..moving.len())
                .map(|piece| {
                    let on_paper = hangs_on.contains(&piece);
                    staying(piece)
                        && match direction {
                            // Above the paper it hangs on, and not below it.
                            Direction::Valley => up[piece] && !(on_paper || down[piece]),
                            // All but what lies below that paper and not above it.
                            Direction::Mountain => !(down[piece] && !(on_paper || up[piece])),
                        }
                })
                .collect()
        }
    }
}

/// Which staying pieces lie on each other: the pile of the packet before
/// the step.
#[derive(Debug, Clone)]
struct Piles {
    /// For each piece, the staying pieces above it that it shares area with.
    up: Vec<Vec<usize>>,
    /// The same below it.
    down: Vec<Vec<usize>>,
}

impl Piles {
    fn of(outlines: &[ConvexPolygon], moving: &[bool]) -> Piles {
        let bounds: Vec<Bounds> = outlines.iter().map(Bounds::of).collect();
        let edges: Vec<Vec<Line2>> = outlines.iter().map(edge_lines).collect();
        let (mut up, mut down) = (vec![Vec::new(); outlines.len()], vec![Vec::new(); outlines.len()]);
        for_touching(&bounds, |lower, upper| {
            let both_stay = !moving[lower] && !moving[upper];
            if both_stay
                && bounds[lower].overlaps(&bounds[upper])
                && overlap((&outlines[lower], &edges[lower]), (&outlines[upper], &edges[upper]))
            {
                up[lower].push(upper);
                down[upper].push(lower);
            }
        });
        Piles { up, down }
    }

    /// For each piece: true if a chain of pieces leads to it from one of
    /// `from`, upward (`rising`) or downward, each lying on the one before.
    fn reachable(&self, from: &[usize], rising: bool) -> Vec<bool> {
        let next = if rising { &self.up } else { &self.down };
        let mut reached = vec![false; next.len()];
        let mut todo: Vec<usize> = from.to_vec();
        while let Some(at) = todo.pop() {
            for &further in &next[at] {
                if !reached[further] {
                    reached[further] = true;
                    todo.push(further);
                }
            }
        }
        reached
    }
}
