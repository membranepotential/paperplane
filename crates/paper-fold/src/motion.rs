//! Where the paper of a fold step lands in the layers, for each kind of
//! [`Motion`]: a fold, a tuck (D43) or a reverse fold (D44). See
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
//! The pile is one of **layers**: staying facets joined flat are one piece
//! of flat paper (`layers::lie_flat`), and what lies on one of them lies on
//! the layer. So a half never lands between two facets joined flat, which
//! would put it through the paper wherever it lies across their seam.
//!
//! Why that order is one paper can take: a half that lands against its
//! paper has above it the staying layers that lie above that paper in the
//! pile and not below it. That set is closed upward: whatever lies on one
//! of its layers lies above the paper too, and is not below it, or the pile
//! would run in a circle. So its rest is closed downward, and splitting the
//! staying facets there never puts a facet under one that it lay on.
//! Paper unrelated to the paper of every half goes to one side of all
//! halves, the side the lower half gives it (D44).

use std::collections::BTreeSet;

use paper_geom::{ConvexPolygon, Line2, Side};

use crate::construction::PARALLEL_SINE;
use crate::joined::{Joined, components, lies_on};
use crate::overlap::{Bounds, edge_lines, for_touching, overlap};
use crate::program::Motion;
use crate::{Direction, Facet, Mark, ReverseWay};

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
    /// True if the half lands face down against where it lay, as a mirror
    /// turns it: its pieces then lie in the reverse order. False for paper
    /// that two mirrors move, the far part of the half of a squash fold
    /// that turns back across the hinge (probe of D109, not built).
    pub flips: bool,
}

/// The direction in which each of `count` pieces turns: that of its half,
/// `None` for paper that stays.
pub(crate) fn directions(halves: &[Half], count: usize) -> Vec<Option<Direction>> {
    let mut directions = vec![None; count];
    for half in halves {
        for &member in &half.members {
            directions[member] = Some(half.direction);
        }
    }
    directions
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
        Motion::Fold(direction) => {
            Ok(vec![Half { members: moving, direction, landing: Landing::Outside, flips: true }])
        }
        Motion::Tuck(direction) => {
            let hangs_on = hangs_on(pieces, joined, line, &moving);
            Ok(vec![Half { members: moving, direction, landing: Landing::Against { hangs_on }, flips: true }])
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
                found.push(Half { members, direction, landing: Landing::Against { hangs_on }, flips: true });
            }
            Ok(found)
        }
        // The probe of D109 finds the halves of a squash fold itself, see
        // `squash`.
        #[cfg(test)]
        Motion::Squash => Err(NoSpineAt {
            piece: moving.last().copied().unwrap_or_default(),
            on_sheet: Mark::Point(pieces[0].0.outline.centroid()),
        }),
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

/// Two lines that are the same line, up to [`paper_geom::LENGTH_EPS`]:
/// parallel by [`PARALLEL_SINE`], and a point of one lies on the other.
fn same_line(a: &Line2, b: &Line2) -> bool {
    a.dir().perp_dot(b.dir()).abs() < PARALLEL_SINE && a.side(b.point()) == Side::On
}

/// Splits the moved paper of a reverse fold at its spine (D44): of the
/// lines of folded creases inside it that end on the fold line, the one
/// with the newest fold; two such lines from the same step are refused.
/// Cut at that newest fold, the paper must fall into two halves. Returns
/// them, the lower one first: the one without the topmost moved piece.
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
    // The step that folded a crease: the last step that moved one of its
    // two facets and not the other.
    let step_of = |joined: &Joined| {
        let (a, b) = (&pieces[joined.lower].0.moved_by, &pieces[joined.upper].0.moved_by);
        a.iter().filter(|step| !b.contains(step)).chain(b.iter().filter(|step| !a.contains(step))).max().copied()
    };
    let on_line = |joined: &Joined, spine: &Line2| {
        let placement = &pieces[joined.lower].0.placement;
        [joined.edge.0, joined.edge.1].iter().all(|&end| spine.side(placement.apply(end)) == Side::On)
    };
    // The spine opens where the fold made last on its line lies. That fold
    // went through all paper there, so it wraps around every older fold on
    // the line, which stays folded inside its half: a nose whose edge an
    // earlier fold carried onto the keel line keeps that edge (D109).
    let position = |piece: usize| moving.binary_search(&piece).unwrap_or_default();
    let last_fold = |spine: &Line2| {
        let folds = inside.iter().filter(|(joined, folded)| folded.is_some() && on_line(joined, spine));
        folds.filter_map(|(joined, _)| step_of(joined)).max()
    };
    let halves_along = |spine: &Line2| -> Option<[Vec<usize>; 2]> {
        let last = last_fold(spine);
        let links = inside
            .iter()
            .filter(|(joined, folded)| !(folded.is_some() && on_line(joined, spine) && step_of(joined) == last))
            .map(|(joined, _)| (position(joined.lower), position(joined.upper)));
        let parts: Vec<Vec<usize>> = components(moving.len(), links)
            .into_iter()
            .map(|group| group.into_iter().map(|at| moving[at]).collect())
            .collect();
        <[Vec<usize>; 2]>::try_from(parts).ok()
    };
    // Of the lines that could be the spine, the fold made last is the
    // spine of the flap, for the same reason: it wraps around the others.
    // Creases of flaps folded inside the halves may end on the fold line
    // too (the corners of a nose folded in, then the nose folded in half).
    let mut by_age: Vec<(Option<usize>, &(Line2, &Joined))> =
        spines.iter().map(|spine| (last_fold(&spine.0), spine)).collect();
    by_age.sort_by_key(|(age, _)| std::cmp::Reverse(*age));
    let refused = || {
        Err(spines.get(1).map_or(flap_point, |(_, second)| NoSpineAt {
            piece: second.lower,
            on_sheet: Mark::Segment(second.edge.0, second.edge.1),
        }))
    };
    match by_age.as_slice() {
        [(newest, _), (next, _), ..] if newest == next => refused(),
        [(_, (spine, _)), ..] => match halves_along(spine) {
            Some([first, second]) if first.contains(&top) => Ok([second, first]),
            Some(halves) => Ok(halves),
            None => refused(),
        },
        [] => refused(),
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
    /// top; `moving` says which of them move; `flat` gives the pairs of
    /// staying pieces that are joined flat (see `layers::lie_flat`), asked
    /// for only if a half lands against its paper. `halves` come the lower
    /// one first.
    ///
    /// The upper half lies on the lower one, so whatever stays above the
    /// upper half must stay above the lower half too. If a staying piece
    /// would lie above the upper half and below the lower one, the halves
    /// cannot both land where they must: the error is that piece.
    pub fn new(
        outlines: &[ConvexPolygon],
        moving: &[bool],
        flat: impl FnOnce() -> Vec<(usize, usize)>,
        halves: Vec<Half>,
    ) -> Result<Plan, usize> {
        let against = |half: &Half| matches!(half.landing, Landing::Against { .. });
        let piles = halves.iter().any(against).then(|| Piles::of(outlines, moving, &flat()));
        let seen: Vec<Vec<Seen>> = halves.iter().map(|half| seen_from(half, moving, piles.as_ref())).collect();
        // Paper that no half's paper is related to lies where the lower half
        // puts it, for every half. Halves that turn opposite ways would put it
        // between them, where it has no reason to be (D44).
        let by_lower = |piece: usize| seen.iter().all(|seen| seen[piece] == Seen::Unrelated);
        let above: Vec<Vec<bool>> = halves
            .iter()
            .zip(&seen)
            .map(|(half, seen)| {
                (0..moving.len())
                    .map(|piece| match seen[piece] {
                        Seen::Above => true,
                        Seen::Below => false,
                        Seen::Unrelated if by_lower(piece) => halves[0].direction == Direction::Mountain,
                        Seen::Unrelated => half.direction == Direction::Mountain,
                    })
                    .collect()
            })
            .collect();
        // Each half lies on the one before it, so whatever stays above a
        // half stays above every half below it too.
        for pair in above.windows(2) {
            let [lower, upper] = pair else { continue };
            if let Some(between) = (0..moving.len()).find(|&piece| upper[piece] && !lower[piece]) {
                return Err(between);
            }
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
            if half.flips {
                order.extend(half.members.iter().rev());
            } else {
                order.extend(half.members.iter());
            }
        }
        order.extend(staying_in(self.halves.len()));
        order
    }
}

/// Where a staying piece lies after the step, as one half sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seen {
    Above,
    Below,
    /// Neither above nor below the paper the half hangs on in the pile, nor
    /// part of it; also every piece for a half that lands outside. Its place
    /// says nothing physical: a valley half lands above it and a mountain
    /// half below it, as a fold does.
    Unrelated,
}

/// For each piece, where it lies after the step as `half` sees it. Moving
/// pieces lie below: only staying pieces can be above a half. `piles` is
/// known whenever a half lands against its paper.
fn seen_from(half: &Half, moving: &[bool], piles: Option<&Piles>) -> Vec<Seen> {
    let (Landing::Against { hangs_on }, Some(piles)) = (&half.landing, piles) else {
        return moving.iter().map(|&moves| if moves { Seen::Below } else { Seen::Unrelated }).collect();
    };
    let (paper, up, down) = piles.around(hangs_on);
    (0..moving.len())
        .map(|piece| {
            let (on_paper, up, down) = (paper[piece], up[piece], down[piece]);
            let above = match half.direction {
                // Right on its paper: above it is what lies above that paper
                // and not below it.
                Direction::Valley => up && !(on_paper || down),
                // Right under it: below it is what lies below that paper and
                // not above it.
                Direction::Mountain => !(down && !(on_paper || up)),
            };
            match (moving[piece], on_paper || up || down, above) {
                (true, ..) | (false, true, false) => Seen::Below,
                (false, true, true) => Seen::Above,
                (false, false, _) => Seen::Unrelated,
            }
        })
        .collect()
}

/// Which staying pieces lie on each other: the pile of the packet before
/// the step. Pieces joined flat are one layer of paper (see
/// `layers::lie_flat`), so the pile is a pile of layers: what lies on one
/// piece of a layer lies on the layer.
#[derive(Debug, Clone)]
struct Piles {
    /// For each piece, the number of its layer. Moving pieces are layers of
    /// their own, joined to nothing.
    layer: Vec<usize>,
    /// For each layer, the layers above it that share area with it.
    up: Vec<Vec<usize>>,
    /// The same below it.
    down: Vec<Vec<usize>>,
}

impl Piles {
    /// `flat` are the pairs of staying pieces that are joined flat.
    fn of(outlines: &[ConvexPolygon], moving: &[bool], flat: &[(usize, usize)]) -> Piles {
        let mut layer = vec![0; outlines.len()];
        let layers = components(outlines.len(), flat.iter().copied());
        for (number, pieces) in layers.iter().enumerate() {
            pieces.iter().for_each(|&piece| layer[piece] = number);
        }
        let bounds: Vec<Bounds> = outlines.iter().map(Bounds::of).collect();
        let edges: Vec<Vec<Line2>> = outlines.iter().map(edge_lines).collect();
        let (mut up, mut down) = (vec![Vec::new(); layers.len()], vec![Vec::new(); layers.len()]);
        for_touching(&bounds, |lower, upper| {
            let both_stay = !moving[lower] && !moving[upper];
            if both_stay
                && layer[lower] != layer[upper]
                && bounds[lower].overlaps(&bounds[upper])
                && overlap((&outlines[lower], &edges[lower]), (&outlines[upper], &edges[upper]))
            {
                up[layer[lower]].push(layer[upper]);
                down[layer[upper]].push(layer[lower]);
            }
        });
        Piles { layer, up, down }
    }

    /// For each piece: true if it is part of a layer of `paper`; true if a
    /// chain of layers leads up to its layer from one of these, each lying
    /// on the one before; true if such a chain leads down to it.
    fn around(&self, paper: &[usize]) -> (Vec<bool>, Vec<bool>, Vec<bool>) {
        let from: Vec<usize> = paper.iter().map(|&piece| self.layer[piece]).collect();
        let reachable = |next: &[Vec<usize>]| {
            let mut reached = vec![false; next.len()];
            let mut todo = from.clone();
            while let Some(at) = todo.pop() {
                for &further in &next[at] {
                    if !reached[further] {
                        reached[further] = true;
                        todo.push(further);
                    }
                }
            }
            reached
        };
        let (up, down) = (reachable(&self.up), reachable(&self.down));
        let per_piece = |of_layer: &dyn Fn(usize) -> bool| self.layer.iter().map(|&layer| of_layer(layer)).collect();
        (per_piece(&|layer| from.contains(&layer)), per_piece(&|layer| up[layer]), per_piece(&|layer| down[layer]))
    }
}
