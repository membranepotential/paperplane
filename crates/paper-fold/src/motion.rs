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

use std::cmp::Ordering;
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
/// point of the sheet on each fold at which the tip can open, in the order
/// of [`in_sheet_order`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NoSpineAt {
    pub why: WhyNoSpine,
    pub piece: usize,
    pub on_sheet: Mark,
    pub candidates: Vec<DVec2>,
}

/// The ways in which the moved paper of a step can land, as far as the
/// paper as it lies decides it.
#[derive(Debug, Clone)]
pub(crate) enum Ways<T> {
    /// The paper leaves one way.
    One(T),
    /// The tip of a reverse fold can open at each of these places by the
    /// rule of D110, and at each place in each of its ways: more than one
    /// where a layer in the opening can go with either side. The other
    /// rules of a step decide, see [`Ways::fold`]; if they do not, the
    /// step is refused for this reason.
    OneOf(Vec<Vec<T>>, NoSpineAt),
}

impl<T> Ways<T> {
    pub fn map<U>(self, mut to: impl FnMut(T) -> U) -> Ways<U> {
        match self {
            Ways::One(way) => Ways::One(to(way)),
            Ways::OneOf(places, otherwise) => {
                let places = places.into_iter().map(|ways| ways.into_iter().map(&mut to).collect());
                Ways::OneOf(places.collect(), otherwise)
            }
        }
    }

    /// Folds the paper the way it lands. The only way there is folds or
    /// fails as `fold` says.
    ///
    /// Among several, a place folds if `fold` accepts exactly one of its
    /// ways: if it accepts two, the paper does not say on which side a
    /// layer in the opening goes. The paper decides if the places that fold
    /// all give the same result. If none folds, or two give different
    /// results, `refused` makes the refusal of the reason.
    ///
    /// The cost: `fold` runs once for every way of every place, but at a
    /// place no further than its second way that folds.
    pub fn fold<U: PartialEq, E>(
        self,
        mut fold: impl FnMut(T) -> Result<U, E>,
        refused: impl FnOnce(NoSpineAt) -> E,
    ) -> Result<U, E> {
        match self {
            Ways::One(way) => fold(way),
            Ways::OneOf(places, otherwise) => {
                let mut given = places.into_iter().filter_map(|ways| {
                    let mut folded = ways.into_iter().filter_map(|way| fold(way).ok());
                    folded.next().filter(|_| folded.next().is_none())
                });
                match given.next() {
                    Some(first) if given.all(|other| other == first) => Ok(first),
                    _ => Err(refused(otherwise)),
                }
            }
        }
    }
}

/// The halves of the moved paper, the lower one first, in each way the
/// paper can land.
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
) -> Result<Ways<Vec<Half>>, NoSpineAt> {
    let moving: Vec<usize> = (0..pieces.len()).filter(|&piece| pieces[piece].1).collect();
    match motion {
        Motion::Fold(direction) => Ok(Ways::One(vec![Half { members: moving, direction, landing: Landing::Outside }])),
        Motion::Tuck(direction) => {
            let hangs_on = hangs_on(pieces, joined, line, &moving);
            Ok(Ways::One(vec![Half { members: moving, direction, landing: Landing::Against { hangs_on } }]))
        }
        Motion::Reverse(way) => {
            let (lower_turns, upper_turns) = match way {
                ReverseWay::Inside => (Direction::Valley, Direction::Mountain),
                ReverseWay::Outside => (Direction::Mountain, Direction::Valley),
            };
            let half = |members: Vec<usize>, direction| {
                let hangs_on = hangs_on(pieces, joined, line, &members);
                Half { members, direction, landing: Landing::Against { hangs_on } }
            };
            let opened = Tip::of(pieces, joined, line, &moving).opening(spine)?;
            Ok(opened.map(|Opening { lower, upper, .. }| vec![half(lower, lower_turns), half(upper, upper_turns)]))
        }
    }
}

/// The staying pieces that `members` are joined to along `line`.
pub(crate) fn hangs_on(pieces: &[(&Facet, bool)], joined: &[Joined], line: &Line2, members: &[usize]) -> Vec<usize> {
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

/// The order of two points of the sheet: by x, then by y. What a refusal
/// shows is chosen in this order, so that it does not depend on the order
/// in which the facets of the packet are listed: two piles of the same
/// paper differ in that order wherever two facets share no area.
fn in_sheet_order(a: DVec2, b: DVec2) -> Ordering {
    a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y))
}

/// The most layers in an opening, joined to neither side, for which every
/// choice of sides is tried: eight choices at a place. A tip with more of
/// them at a place is refused there ([`WhyNoSpine::LooseLayer`]).
pub(crate) const MOST_LOOSE_LAYERS: usize = 3;

/// A way in which the tip of a reverse fold can open at a place between
/// its layers (D110).
#[derive(Debug, Clone)]
pub(crate) struct Opening {
    /// The moved pieces below the place, bottom to top.
    pub lower: Vec<usize>,
    /// The moved pieces above it, bottom to top.
    pub upper: Vec<usize>,
    /// One fold of the spine, the folds that join the two sides: one that
    /// runs to the fold line. It is the fold that was read as the place
    /// where the tip opens, if that one runs to the fold line; if not, the
    /// one whose middle comes first on the sheet.
    pub spine: Joined,
}

impl Opening {
    /// A point of the sheet on the spine. Among the places that
    /// [`Tip::places`] finds, it names the place of this opening in a step.
    pub fn name(&self) -> DVec2 {
        (self.spine.edge.0 + self.spine.edge.1) / 2.0
    }
}

/// A place between the layers of a tip at which it can open.
#[derive(Debug, Clone)]
struct Place {
    /// The ways in which the tip opens here. One, if the rule gives every
    /// layer to a side. If layers lie in the opening that are joined to
    /// neither side, one for each choice of sides for them that keeps the
    /// lower side under the upper one. Never empty.
    ways: Vec<Opening>,
    /// A piece of a layer in the opening that is joined to neither side.
    loose: Option<usize>,
}

impl Place {
    fn name(&self) -> DVec2 {
        self.ways[0].name()
    }

    fn same_ways(&self, other: &Place) -> bool {
        self.ways.iter().map(|way| &way.lower).eq(other.ways.iter().map(|way| &way.lower))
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

impl TipCrease {
    fn middle(&self) -> DVec2 {
        (self.joined.edge.0 + self.joined.edge.1) / 2.0
    }
}

/// What a crease of a tip is to the rule of D110.
enum Reading {
    /// The tip opens here.
    Opens(Place),
    /// The paper on its two sides does not part: it is joined elsewhere
    /// too, or the crease is no fold, or no fold between the two sides
    /// runs to the fold line.
    Held,
    /// The tip would open here, but this piece would have to go with both
    /// sides: it holds the tip shut.
    Shut(usize),
    /// The tip could open here, but more than [`MOST_LOOSE_LAYERS`] layers
    /// lie in the opening that are joined to neither side. This piece is
    /// one of them.
    Loose(usize),
    /// The tip would open here, but the side with this piece hangs on no
    /// paper that stays, so nothing turns it the other way.
    Unhung(usize),
}

impl Reading {
    /// The place, or what keeps the tip from opening here: the reason and
    /// the piece that shows it. `None` where the tip has no place to open
    /// at all.
    fn kept(self) -> Result<Place, Option<(WhyNoSpine, usize)>> {
        match self {
            Reading::Opens(place) => Ok(place),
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
/// that folded them, and never the order in which the pile lists pieces
/// that share no area. Why these conditions and no more:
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
/// **Where the rule leaves more than one way.** A tip may open at several
/// places. A layer that lies in the opening and is joined to neither side
/// may go with either, as long as the lower side stays under the upper
/// one. Each such choice is a way to open the tip ([`Ways::OneOf`]), and
/// the other rules of a fold step decide between them: paper that would
/// pass through paper, or is blocked, does not fold. A place folds if
/// exactly one of its ways folds. If the places that fold all give the
/// same paper, the paper decides and the step needs no name
/// ([`Ways::fold`]). If not, the step is refused with the places; it can
/// name the place by a point of the sheet on its spine. No step can name
/// the side of a layer in the opening.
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

    /// The middle of a piece on the sheet.
    fn middle(&self, piece: usize) -> DVec2 {
        self.pieces[piece].0.outline.centroid()
    }

    /// Of these pieces, the one whose middle comes first on the sheet.
    fn first_on_sheet(&self, pieces: impl IntoIterator<Item = usize>) -> Option<usize> {
        pieces.into_iter().min_by(|&a, &b| in_sheet_order(self.middle(a), self.middle(b)))
    }

    /// Reads the crease at `at` as the place where the tip opens.
    ///
    /// Pieces that anything but a fold on the line of the crease joins stay
    /// together: that gives groups. The lower side is the group of the
    /// piece under the crease, and every group with a piece under a piece
    /// of the lower side. The upper side is the group of the piece on the
    /// crease, and every group with a piece on a piece of the upper side.
    /// A group in neither is a layer in the opening.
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
        // For each group, the other groups with a piece on one of its
        // pieces, and those with a piece under one of them.
        let (mut above, mut below) = (vec![Vec::new(); groups.len()], vec![Vec::new(); groups.len()]);
        for &(lower, upper) in &self.lies_under {
            if group_of[lower] != group_of[upper] {
                above[group_of[lower]].push(group_of[upper]);
                below[group_of[upper]].push(group_of[lower]);
            }
        }
        let reach = |from: usize, next: &[Vec<usize>]| {
            let mut reached = vec![false; groups.len()];
            reached[from] = true;
            let mut todo = vec![from];
            while let Some(group) = todo.pop() {
                for &further in &next[group] {
                    if !reached[further] {
                        reached[further] = true;
                        todo.push(further);
                    }
                }
            }
            reached
        };
        let (lower, upper) = (reach(group_of[under], &below), reach(group_of[on], &above));
        let piece = |position: usize| self.moving[position];
        // Paper that would have to go with both sides holds them together.
        // The pieces that show it lie on the wrong side: a piece of such
        // paper on a piece of the upper side, or, if it is the paper on the
        // crease, under a piece of the lower side.
        let both = |group: usize| lower[group] && upper[group];
        if (0..groups.len()).any(both) {
            let on_the_wrong_side = self.lies_under.iter().filter_map(|&(low, high)| {
                let (low_group, high_group) = (group_of[low], group_of[high]);
                if low_group == high_group {
                    None
                } else if both(high_group) && high_group != group_of[on] && upper[low_group] {
                    Some(piece(high))
                } else if both(low_group) && low_group == group_of[on] && lower[high_group] {
                    Some(piece(low))
                } else {
                    None
                }
            });
            return Reading::Shut(self.first_on_sheet(on_the_wrong_side).unwrap_or(piece(on)));
        }
        // The layers in the opening, each with its piece that comes first
        // on the sheet, in the order of these pieces.
        let mut loose: Vec<(usize, usize)> = (0..groups.len())
            .filter(|&group| !lower[group] && !upper[group])
            .filter_map(|group| Some((group, self.first_on_sheet(groups[group].iter().map(|&at| piece(at)))?)))
            .collect();
        loose.sort_by(|&(_, a), &(_, b)| in_sheet_order(self.middle(a), self.middle(b)));
        let shown = loose.first().map(|&(_, piece)| piece);
        if loose.len() > MOST_LOOSE_LAYERS {
            return Reading::Loose(shown.unwrap_or_default());
        }
        // One way for each choice of sides for the layers in the opening.
        let (mut ways, mut kept) = (Vec::new(), None);
        for choice in 0..1usize << loose.len() {
            let below_the_opening = |position: usize| {
                let group = group_of[position];
                let chosen = |bit: usize| choice >> bit & 1 == 1;
                lower[group] || loose.iter().position(|&(layer, _)| layer == group).is_some_and(chosen)
            };
            // Paper does not pass through paper: no piece of the upper
            // side lies under a piece of the lower side.
            if self.lies_under.iter().any(|&(low, high)| !below_the_opening(low) && below_the_opening(high)) {
                continue;
            }
            match self.sides(crease, below_the_opening) {
                Ok(opening) => ways.push(opening),
                Err(reading) => kept = kept.or(Some(reading)),
            }
        }
        if ways.is_empty() { kept.unwrap_or(Reading::Held) } else { Reading::Opens(Place { ways, loose: shown }) }
    }

    /// The opening at `crease` with the two sides that `below_the_opening`
    /// gives, by the position of a piece among the moved ones; or why
    /// these are no two sides of a tip.
    fn sides(&self, crease: &TipCrease, below_the_opening: impl Fn(usize) -> bool) -> Result<Opening, Reading> {
        let (lower, upper): (Vec<usize>, Vec<usize>) =
            self.moving.iter().partition(|&&piece| below_the_opening(self.position(piece)));
        for side in [&lower, &upper] {
            if hangs_on(self.pieces, self.joined, self.line, side).is_empty() {
                return Err(Reading::Unhung(self.first_on_sheet(side.iter().copied()).unwrap_or_default()));
            }
        }
        // The folds that join the two sides all lie on the line of the
        // crease. One of them must run to the fold line: the two sides turn
        // about the point where it ends.
        let joins = |other: &&TipCrease| {
            let below = |piece: usize| below_the_opening(self.position(piece));
            other.reaches_fold_line && below(other.joined.lower) != below(other.joined.upper)
        };
        let reaching = self.creases.iter().filter(joins).min_by(|a, b| in_sheet_order(a.middle(), b.middle()));
        match if crease.reaches_fold_line { Some(crease) } else { reaching } {
            Some(spine) => Ok(Opening { lower, upper, spine: spine.joined }),
            None => Err(Reading::Held),
        }
    }

    /// Every place at which the tip can open, in the order of their names
    /// on the sheet, and for every other fold that runs to the fold line
    /// what keeps the tip from opening there. Folds that give the same
    /// sides are one place, named by the one that comes first on the sheet.
    fn places(&self) -> (Vec<Place>, Vec<(WhyNoSpine, usize)>) {
        let mut places: Vec<Place> = Vec::new();
        let mut kept: Vec<(WhyNoSpine, usize)> = Vec::new();
        for at in (0..self.creases.len()).filter(|&at| self.creases[at].reaches_fold_line) {
            match self.read(at).kept() {
                Ok(place) => match places.iter_mut().find(|known| known.same_ways(&place)) {
                    Some(known) if in_sheet_order(place.name(), known.name()).is_lt() => *known = place,
                    Some(_) => {}
                    None => places.push(place),
                },
                Err(None) => {}
                Err(Some(kept_here)) => kept.push(kept_here),
            }
        }
        places.sort_by(|a, b| in_sheet_order(a.name(), b.name()));
        (places, kept)
    }

    /// A refusal that shows `piece`, at `on_sheet` or at its middle, and
    /// carries the names of `places`.
    fn refused(&self, places: &[Place], why: WhyNoSpine, piece: usize, on_sheet: Option<Mark>) -> NoSpineAt {
        let on_sheet = on_sheet.unwrap_or(Mark::Point(self.middle(piece)));
        NoSpineAt { why, piece, on_sheet, candidates: places.iter().map(Place::name).collect() }
    }

    /// The ways in which the tip opens: at the place that `spine` names, a
    /// point of the sheet on a fold that opens, or without a name at every
    /// place there is.
    pub fn opening(&self, spine: Option<DVec2>) -> Result<Ways<Opening>, NoSpineAt> {
        let nowhere = |places: &[Place]| {
            let piece = self.first_on_sheet(self.moving.iter().copied()).unwrap_or_default();
            self.refused(places, WhyNoSpine::NoFold, piece, None)
        };
        let of_place = |Place { mut ways, loose }: Place, places: &dyn Fn() -> Vec<Place>| {
            if ways.len() == 1 {
                return Ways::One(ways.remove(0));
            }
            let layer = loose.unwrap_or(ways[0].spine.lower);
            let otherwise = self.refused(&places(), WhyNoSpine::LooseLayer, layer, None);
            Ways::OneOf(vec![ways], otherwise)
        };
        let Some(point) = spine else {
            let (mut places, kept) = self.places();
            return match places.as_slice() {
                [] => {
                    let kept_by = |why: WhyNoSpine| {
                        self.first_on_sheet(kept.iter().filter(|&&(known, _)| known == why).map(|&(_, piece)| piece))
                    };
                    Err([WhyNoSpine::HeldShut, WhyNoSpine::LooseLayer, WhyNoSpine::SideNotHeld]
                        .into_iter()
                        .find_map(|why| Some(self.refused(&places, why, kept_by(why)?, None)))
                        .unwrap_or_else(|| nowhere(&places)))
                }
                [only] => Ok(of_place(only.clone(), &|| places.clone())),
                [_, second, ..] => {
                    let (from, to) = second.ways[0].spine.edge;
                    let (from, to) = if in_sheet_order(from, to).is_le() { (from, to) } else { (to, from) };
                    let on_sheet = Some(Mark::Segment(from, to));
                    let several = self.refused(&places, WhyNoSpine::Several, second.ways[0].spine.lower, on_sheet);
                    Ok(Ways::OneOf(places.drain(..).map(|place| place.ways).collect(), several))
                }
            };
        };
        // The name is a point of the sheet on a fold. A fold lies where the
        // line of an earlier step lay, and a step may move its line by up to
        // `FINEST_DETAIL` onto a corner. So a point this close to a fold
        // means the fold, as a point of a line construction this close to a
        // corner means the corner. Of several folds that close, the nearest.
        let nearest = (0..self.creases.len())
            .map(|at| (distance_to_segment(point, self.creases[at].joined.edge), at))
            .filter(|&(distance, _)| distance < FINEST_DETAIL)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        // The other places are read only for a refusal.
        let places = || self.places().0;
        match nearest.map(|(_, at)| self.read(at).kept()) {
            Some(Ok(place)) => Ok(of_place(place, &places)),
            Some(Err(Some((why, piece)))) => Err(self.refused(&places(), why, piece, None)),
            Some(Err(None)) | None => Err(nowhere(&places())),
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
