//! Where the paper of a fold step lands in the layers, for each kind of
//! [`Motion`]: a fold, a tuck (D43) or a reverse fold (D44), and at which
//! place between its layers the tip of a reverse fold opens (D110, see
//! [`Tip`]). See `docs/folding/tucks-and-reverse-folds.md`.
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

use paper_geom::{ConvexPolygon, DVec2, Line2, Side};

use crate::construction::PARALLEL_SINE;
use crate::detail::FINEST_DETAIL;
use crate::joined::{Joined, components, lies_on};
use crate::overlap::{Bounds, edge_lines, for_touching, overlap};
use crate::program::Motion;
use crate::{Direction, Facet, Mark, ReverseWay, WhyNoSpine};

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

/// Why the moved paper of a reverse fold cannot be reversed (D110): the
/// reason, the piece where it shows, a place on it on the sheet, and a
/// point of the sheet on each fold at which the tip can open.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NoSpineAt {
    pub why: WhyNoSpine,
    pub piece: usize,
    pub on_sheet: Mark,
    pub candidates: Vec<DVec2>,
}

/// The halves of the moved paper, the lower one first.
///
/// `pieces` are the facets of the packet, cut along `line`, bottom to top,
/// each with true if it moves; `joined` are the pairs of them that share an
/// edge on the sheet. `spine` names the spine of a reverse fold by a point
/// of the sheet on it, where the tip can open at more than one place.
pub(crate) fn halves(
    pieces: &[(&Facet, bool)],
    joined: &[Joined],
    line: &Line2,
    motion: Motion,
    spine: Option<DVec2>,
) -> Result<Vec<Half>, NoSpineAt> {
    let moving: Vec<usize> = (0..pieces.len()).filter(|&piece| pieces[piece].1).collect();
    match motion {
        Motion::Fold(direction) => Ok(vec![Half { members: moving, direction, landing: Landing::Outside }]),
        Motion::Tuck(direction) => {
            let hangs_on = hangs_on(pieces, joined, line, &moving);
            Ok(vec![Half { members: moving, direction, landing: Landing::Against { hangs_on } }])
        }
        Motion::Reverse(way) => {
            let Opening { lower, upper, .. } = Tip::of(pieces, joined, line, &moving).opening(spine)?;
            let (lower_turns, upper_turns) = match way {
                ReverseWay::Inside => (Direction::Valley, Direction::Mountain),
                ReverseWay::Outside => (Direction::Mountain, Direction::Valley),
            };
            let half = |members: Vec<usize>, direction| {
                let hangs_on = hangs_on(pieces, joined, line, &members);
                Half { members, direction, landing: Landing::Against { hangs_on } }
            };
            Ok(vec![half(lower, lower_turns), half(upper, upper_turns)])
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

/// Two lines that are the same line, up to [`paper_geom::LENGTH_EPS`]:
/// parallel by [`PARALLEL_SINE`], and a point of one lies on the other.
pub(crate) fn same_line(a: &Line2, b: &Line2) -> bool {
    a.dir().perp_dot(b.dir()).abs() < PARALLEL_SINE && a.side(b.point()) == Side::On
}

/// How far `point` lies from the segment.
fn distance_to_segment(point: DVec2, (from, to): (DVec2, DVec2)) -> f64 {
    let along = to - from;
    let at = ((point - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
    point.distance(from + along * at)
}

/// A place between the layers of the tip of a reverse fold at which the
/// tip can open (D110).
#[derive(Debug, Clone)]
pub(crate) struct Opening {
    /// The moved pieces below the place, bottom to top.
    pub lower: Vec<usize>,
    /// The moved pieces above it, bottom to top.
    pub upper: Vec<usize>,
    /// One fold of the spine, the folds that join the two sides: one that
    /// runs to the fold line. It is the fold that was read as the place
    /// where the tip opens, if that one runs to the fold line.
    pub spine: Joined,
}

impl Opening {
    /// A point of the sheet on the spine. Among the openings that
    /// [`Tip::openings`] finds, it names this one in a step.
    pub fn name(&self) -> DVec2 {
        (self.spine.edge.0 + self.spine.edge.1) / 2.0
    }
}

/// A crease inside the moved paper of a reverse fold.
#[derive(Debug, Clone, Copy)]
struct TipCrease {
    joined: Joined,
    /// Its line on the packet, if the paper is folded onto itself there:
    /// the two pieces lie on each other. `None` for paper joined flat.
    folded: Option<Line2>,
    /// True if exactly one of its ends lies on the fold line: it runs to
    /// the fold line and not along it. A crease along the fold line is the
    /// fold itself, not a spine.
    reaches_fold_line: bool,
}

/// What a crease of a tip is to the rule of D110.
enum Reading {
    /// The tip opens here, and that fixes the two sides.
    Opens(Opening),
    /// The paper on its two sides does not part: it is joined elsewhere
    /// too, or the crease is no fold, or no fold between the two sides
    /// runs to the fold line.
    Held,
    /// The tip would open here, but this piece would have to go with both
    /// sides: it holds the tip shut.
    Shut(usize),
    /// The tip could open here, but this piece lies in the opening and
    /// nothing says on which side of it.
    Loose(usize),
    /// The tip would open here, but the side with this piece hangs on no
    /// paper that stays, so nothing turns it the other way.
    Unhung(usize),
}

impl Reading {
    /// The opening, or what keeps the tip from opening here: the reason
    /// and the piece that shows it. `None` where the tip has no place to
    /// open at all.
    fn kept(self) -> Result<Opening, Option<(WhyNoSpine, usize)>> {
        match self {
            Reading::Opens(opening) => Ok(opening),
            Reading::Held => Err(None),
            Reading::Shut(piece) => Err(Some((WhyNoSpine::HeldShut, piece))),
            Reading::Loose(piece) => Err(Some((WhyNoSpine::LooseLayer, piece))),
            Reading::Unhung(piece) => Err(Some((WhyNoSpine::SideNotHeld, piece))),
        }
    }
}

/// The moved paper of a reverse fold as the rule of D110 reads it.
///
/// **The rule.** The tip opens at one place between its layers, like a
/// book. The paper below that place turns one way about the fold line and
/// the paper above it the other way, each as it lies. The two sides are
/// joined only by folds on one straight line that runs to the fold line:
/// the spine.
///
/// It reads the paper as it lies and nothing else: the pieces, which of
/// them are joined, and which lie on which. Never the order of the steps
/// that folded them. Why these conditions and no more:
///
/// - The two sides turn opposite ways about the fold line. Where they are
///   joined, the joint must be a hinge that both can turn about: folds on
///   one straight line through one point of the fold line. Paper joined
///   along another line, or flat, stays together.
/// - Paper does not pass through paper. So whatever lies under a piece of
///   the lower side goes with the lower side, and whatever lies on a piece
///   of the upper side with the upper side. A flap that hangs only on the
///   paper that stays lies between the layers of one side and goes with
///   it. Paper that would have to go with both sides, as a flap of one
///   side that is folded over the other, holds the tip shut there.
/// - The side under the spine fold hangs on the lower paper that stays,
///   for the sheet goes on across the fold line. That decides which way
///   each side turns for the tip to go between the layers, or around them.
/// - A side turns only because the paper that stays holds it along the
///   fold line. So each side hangs on paper that stays.
///
/// A tip may open at several places. Then the paper does not decide, and
/// the step names the spine by a point of the sheet on it. A layer in the
/// opening that neither rule gives to a side could go with either: the
/// paper does not decide that either, and the step cannot say it.
pub(crate) struct Tip<'a> {
    pieces: &'a [(&'a Facet, bool)],
    joined: &'a [Joined],
    line: &'a Line2,
    /// Positions of the moved pieces, bottom to top.
    moving: &'a [usize],
    creases: Vec<TipCrease>,
    /// Pairs of positions in `moving`: the first piece lies under the
    /// second and shares area with it.
    lies_under: Vec<(usize, usize)>,
}

impl<'a> Tip<'a> {
    pub fn of(pieces: &'a [(&'a Facet, bool)], joined: &'a [Joined], line: &'a Line2, moving: &'a [usize]) -> Self {
        let outlines: Vec<ConvexPolygon> = moving.iter().map(|&piece| pieces[piece].0.packet_outline()).collect();
        let position = |piece: usize| moving.binary_search(&piece).unwrap_or_default();
        let creases: Vec<TipCrease> = joined
            .iter()
            .filter(|joined| pieces[joined.lower].1 && pieces[joined.upper].1)
            .map(|joined| {
                let placement = &pieces[joined.lower].0.placement;
                let ends = [placement.apply(joined.edge.0), placement.apply(joined.edge.1)];
                let side =
                    |piece: usize, crease: &Line2| crease.signed_distance(outlines[position(piece)].centroid()) > 0.0;
                let on_packet = Line2::through(ends[0], ends[1]);
                let folded = on_packet.filter(|crease| side(joined.lower, crease) == side(joined.upper, crease));
                let [a, b] = ends.map(|end| line.side(end) == Side::On);
                TipCrease { joined: *joined, folded, reaches_fold_line: a != b }
            })
            .collect();
        let mut lies_under = Vec::new();
        // A tip without a fold that runs to the fold line opens nowhere,
        // and nothing asks which of its pieces lie on which.
        if creases.iter().any(|crease| crease.folded.is_some() && crease.reaches_fold_line) {
            let bounds: Vec<Bounds> = outlines.iter().map(Bounds::of).collect();
            let edges: Vec<Vec<Line2>> = outlines.iter().map(edge_lines).collect();
            for_touching(&bounds, |lower, upper| {
                if bounds[lower].overlaps(&bounds[upper])
                    && overlap((&outlines[lower], &edges[lower]), (&outlines[upper], &edges[upper]))
                {
                    lies_under.push((lower, upper));
                }
            });
        }
        Tip { pieces, joined, line, moving, creases, lies_under }
    }

    fn position(&self, piece: usize) -> usize {
        self.moving.binary_search(&piece).unwrap_or_default()
    }

    /// Reads the crease at `at` as the place where the tip opens.
    ///
    /// Pieces that anything but a fold on the line of the crease joins stay
    /// together: that gives groups. The lower side is the group of the
    /// piece under the crease, and every group with a piece under a piece
    /// of the lower side. The upper side is the group of the piece on the
    /// crease, and every group with a piece on a piece of the upper side.
    fn read(&self, at: usize) -> Reading {
        let crease = &self.creases[at];
        let Some(spine) = crease.folded else { return Reading::Held };
        let on_spine = |other: &&TipCrease| other.folded.is_some_and(|line| same_line(&line, &spine));
        let ends = |crease: &TipCrease| (self.position(crease.joined.lower), self.position(crease.joined.upper));
        let stays_joined = self.creases.iter().filter(|other| !on_spine(other)).map(ends);
        let groups = components(self.moving.len(), stays_joined);
        let mut group_of = vec![0; self.moving.len()];
        for (number, group) in groups.iter().enumerate() {
            group.iter().for_each(|&position| group_of[position] = number);
        }
        let (under, on) = ends(crease);
        if group_of[under] == group_of[on] {
            return Reading::Held;
        }
        // For each group, the pieces of other groups that lie on one of
        // its pieces, and those that lie under one of them.
        let (mut above, mut below) = (vec![Vec::new(); groups.len()], vec![Vec::new(); groups.len()]);
        for &(lower, upper) in &self.lies_under {
            if group_of[lower] != group_of[upper] {
                above[group_of[lower]].push(upper);
                below[group_of[upper]].push(lower);
            }
        }
        // The groups of one side, each with the piece that brought it in.
        let reach = |from: usize, next: &[Vec<usize>]| {
            let mut brought_by: Vec<Option<usize>> = vec![None; groups.len()];
            brought_by[group_of[from]] = Some(from);
            let mut todo = vec![group_of[from]];
            while let Some(group) = todo.pop() {
                for &piece in &next[group] {
                    if brought_by[group_of[piece]].is_none() {
                        brought_by[group_of[piece]] = Some(piece);
                        todo.push(group_of[piece]);
                    }
                }
            }
            brought_by
        };
        let (lower, upper) = (reach(under, &below), reach(on, &above));
        // Paper that would have to go with both sides holds them together.
        // The piece that shows it is the one that lies on the wrong side:
        // not the piece at the crease.
        let in_both = (0..groups.len()).find_map(|group| lower[group].zip(upper[group]));
        if let Some((by_lower, by_upper)) = in_both {
            let shows = if by_upper == on { by_lower } else { by_upper };
            return Reading::Shut(self.moving[shows]);
        }
        if let Some(loose) = (0..groups.len()).find(|&group| lower[group].is_none() && upper[group].is_none()) {
            return Reading::Loose(self.moving[groups[loose][0]]);
        }
        let pieces = |side: &[Option<usize>]| -> Vec<usize> {
            let of_side = |position: &usize| side[group_of[*position]].is_some();
            (0..self.moving.len()).filter(of_side).map(|at| self.moving[at]).collect()
        };
        let (lower, upper) = (pieces(&lower), pieces(&upper));
        for side in [&lower, &upper] {
            if hangs_on(self.pieces, self.joined, self.line, side).is_empty() {
                return Reading::Unhung(side.last().copied().unwrap_or_default());
            }
        }
        // The folds that join the two sides all lie on the line of the
        // crease. One of them must run to the fold line: the two sides turn
        // about the point where it ends.
        let joins = |other: &&TipCrease| lower.contains(&other.joined.lower) != lower.contains(&other.joined.upper);
        let reaching = [crease].into_iter().chain(self.creases.iter().filter(joins));
        match reaching.into_iter().find(|other| other.reaches_fold_line) {
            Some(spine) => Reading::Opens(Opening { lower, upper, spine: spine.joined }),
            None => Reading::Held,
        }
    }

    /// Every place at which the tip can open, and for every other fold
    /// that runs to the fold line what keeps the tip from opening there.
    fn openings(&self) -> (Vec<Opening>, Vec<(WhyNoSpine, usize)>) {
        let mut openings: Vec<Opening> = Vec::new();
        let mut kept: Vec<(WhyNoSpine, usize)> = Vec::new();
        for at in (0..self.creases.len()).filter(|&at| self.creases[at].reaches_fold_line) {
            match self.read(at).kept() {
                Ok(opening) if openings.iter().all(|known| known.lower != opening.lower) => openings.push(opening),
                Ok(_) | Err(None) => {}
                Err(Some(kept_here)) => kept.push(kept_here),
            }
        }
        (openings, kept)
    }

    /// The opening of the tip: the one that `spine` names, a point of the
    /// sheet on a fold that opens, or without a name the only one there is.
    pub fn opening(&self, spine: Option<DVec2>) -> Result<Opening, NoSpineAt> {
        let (openings, kept) = self.openings();
        let refused = |why: WhyNoSpine, piece: usize, on_sheet: Option<Mark>| NoSpineAt {
            why,
            piece,
            on_sheet: on_sheet.unwrap_or(Mark::Point(self.pieces[piece].0.outline.centroid())),
            candidates: openings.iter().map(Opening::name).collect(),
        };
        let nowhere = || refused(WhyNoSpine::NoFold, self.moving.last().copied().unwrap_or_default(), None);
        let Some(point) = spine else {
            // A loose layer shows a place where real paper opens too, with
            // the layer on either side: then one opening is not the only one.
            let kept_by = |why: WhyNoSpine| kept.iter().find(|&&(known, _)| known == why);
            return match openings.as_slice() {
                [only] if kept_by(WhyNoSpine::LooseLayer).is_none() => Ok(only.clone()),
                [_, second, ..] => {
                    let (from, to) = second.spine.edge;
                    Err(refused(WhyNoSpine::Several, second.spine.lower, Some(Mark::Segment(from, to))))
                }
                [_] => {
                    Err(kept_by(WhyNoSpine::LooseLayer).map_or_else(nowhere, |&(why, piece)| refused(why, piece, None)))
                }
                [] => {
                    let first = [WhyNoSpine::HeldShut, WhyNoSpine::LooseLayer, WhyNoSpine::SideNotHeld]
                        .into_iter()
                        .find_map(kept_by);
                    Err(first.map_or_else(nowhere, |&(why, piece)| refused(why, piece, None)))
                }
            };
        };
        let named = |crease: &TipCrease| distance_to_segment(point, crease.joined.edge) < FINEST_DETAIL;
        match self.creases.iter().position(named).map(|at| self.read(at).kept()) {
            Some(Ok(opening)) => Ok(opening),
            Some(Err(Some((why, piece)))) => Err(refused(why, piece, None)),
            Some(Err(None)) | None => Err(nowhere()),
        }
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
