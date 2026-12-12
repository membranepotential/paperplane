//! From what the player picked to a fold the engine accepts, or to the
//! reason it refuses.
//!
//! A **draft** is the line the player chose with a tool: two points, two
//! edges, a free line. [`propose`] turns it into the steps a press on
//! "Fold" would add: one step, or with "Mirror" on the step and its partner
//! across the mirror line (D19). It also chooses the flaps where the player
//! has not: see [`suggested`].
//!
//! Which flaps a fold may move is the engine's to say. [`choices`] asks it
//! about every run of flaps that lie on each other and lists the ones it
//! accepts, so that the player can fold one flap out of the middle of a
//! stack, as the lock of a Nakamura lock is folded.
//!
//! So is which [`Move`] a line can make (D56): a fold, a tuck or a reverse
//! fold. [`moves`] asks the engine about each and says why it refuses the
//! ones it refuses; the screen restates none of the engine's rules.

use paper_fold::{
    Alignment, Alignments, Direction, FlapChoice, FoldError, LineSpec, Location, Mark, MirrorLine, MovingPiece,
    NoPartner, Packet, PairError, PaperPoint, Preview, ReverseWay, Segment, SquashError, Step, StepRefused, ViewFrom,
    WhyNoSpine, candidate_lines, flaps, fold_pair, fold_step, preview_step, resolve_line, squash,
};
use paper_geom::{Angle, ConvexPolygon, DVec2, Isometry2, Line2};

use super::pick::{Anchor, Edge, Picks};
use super::steps::Seen;

/// Two points of a packet closer than this lie on each other, in metres.
const SAME_PLACE: f64 = 1e-6;

/// What a fold line makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Valley,
    Mountain,
    /// Fold and unfold again: a guide line.
    Crease,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Valley, Kind::Mountain, Kind::Crease];

    /// The fold the player asks for, as they see it. `None` for a crease.
    pub fn seen(self) -> Option<Seen> {
        match self {
            Kind::Valley => Some(Seen::VALLEY),
            Kind::Mountain => Some(Seen::MOUNTAIN),
            Kind::Crease => None,
        }
    }
}

/// What a fold line does with the paper on its moving side (D56). The
/// direction comes from the [`Kind`]; a crease moves no paper and makes no
/// move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Move {
    /// The flap lands on top of all paper (valley) or under all of it
    /// (mountain).
    #[default]
    Fold,
    /// The flap slides under the layers that lie on the paper it hangs on,
    /// as into a pocket (D43).
    Tuck,
    /// The tip of a flap that is folded in two goes in between its two
    /// layers, or wraps around them (D44). It has no direction.
    Reverse(ReverseWay),
    /// The flap is opened and pressed flat with its spine on the line, the
    /// hinge (D109, D113): an inside reverse fold, then a fold of one side
    /// over the hinge, valley for the upper side, mountain for the lower.
    Squash,
}

impl Move {
    pub const ALL: [Move; 5] =
        [Move::Fold, Move::Tuck, Move::Reverse(ReverseWay::Inside), Move::Reverse(ReverseWay::Outside), Move::Squash];

    /// The steps that make this move along `line` on `packet`: one, or the
    /// two of a squash, which the engine builds. `direction` is the one the
    /// player asked for, as stored; a reverse fold has none. `spine` is the
    /// spine of a reverse fold or a squash, if the player chose one.
    fn steps(
        self,
        packet: &Packet,
        line: LineSpec,
        direction: Direction,
        flaps: FlapChoice,
        spine: Option<PaperPoint>,
    ) -> Result<Vec<Step>, SquashError> {
        Ok(match self {
            Move::Fold => vec![Step::Fold { line, direction, flaps }],
            Move::Tuck => vec![Step::Tuck { line, direction, flaps }],
            Move::Reverse(way) => vec![Step::Reverse { line, way, flaps, spine }],
            Move::Squash => squash(packet, &line, &flaps, direction, spine)?.steps.to_vec(),
        })
    }

    /// The move of a step; `None` for a crease. A squash is two steps, so
    /// no step is one.
    #[cfg(test)]
    pub fn of(step: &Step) -> Option<Move> {
        match step {
            Step::Crease(_) => None,
            Step::Fold { .. } => Some(Move::Fold),
            Step::Tuck { .. } => Some(Move::Tuck),
            Step::Reverse { way, .. } => Some(Move::Reverse(*way)),
        }
    }

    /// The same move after the player chose `kind`: a crease makes none, a
    /// tuck keeps tucking the other way, and a reverse fold, which has no
    /// direction, becomes the plain fold the player asks for.
    pub fn with_kind(self, kind: Kind) -> Move {
        match (self, kind) {
            (Move::Tuck, Kind::Valley | Kind::Mountain) => Move::Tuck,
            (Move::Squash, Kind::Valley | Kind::Mountain) => Move::Squash,
            _ => Move::Fold,
        }
    }

    /// A reverse fold or a squash: the moves whose tip opens at a spine.
    pub fn opens_at_a_spine(self) -> bool {
        matches!(self, Move::Reverse(_) | Move::Squash)
    }
}

/// Inside for outside.
pub fn other_way(way: ReverseWay) -> ReverseWay {
    match way {
        ReverseWay::Inside => ReverseWay::Outside,
        ReverseWay::Outside => ReverseWay::Inside,
    }
}

/// What the player chose for a line besides where it runs: the move, the
/// flaps and the spine. A new line starts as a fold of the flaps the screen
/// suggests. A bend line uses only its flaps: nothing sets the move of one.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pick {
    pub how: Move,
    pub flaps: FlapPick,
    /// The spine a reverse fold or a squash opens at, chosen by the player
    /// where the engine finds several (D113). `None`: the engine finds it.
    /// A fold and a tuck have none, and [`Pick::spine`] says so.
    spine: Option<PaperPoint>,
    /// The steps that the line folds in place of: a reverse fold or squash
    /// whose place is chosen again after an edit. `None`: it folds on.
    replaces: Option<Replacing>,
}

/// Steps of the program that a line which waits is folded in place of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Replacing {
    pub at: usize,
    pub count: usize,
}

impl Pick {
    /// The move `how` of the flaps the screen suggests, at the spine the
    /// engine finds.
    pub fn of(how: Move) -> Pick {
        Pick { how, flaps: FlapPick::Suggested, spine: None, replaces: None }
    }

    /// The move `how`, folded in place of the steps `replaces`.
    pub fn replacing(how: Move, replaces: Replacing) -> Pick {
        Pick { replaces: Some(replaces), ..Pick::of(how) }
    }

    /// The steps the line folds in place of, if it does.
    pub fn replaces(self) -> Option<Replacing> {
        self.replaces
    }

    /// The same move with these flaps. Other flaps can open at other
    /// spines, so the spine is the engine's again.
    pub fn with_flaps(self, flaps: FlapPick) -> Pick {
        Pick { flaps, spine: None, ..self }
    }

    /// The same move at this spine: for a reverse fold or a squash only.
    pub fn at_spine(self, spine: PaperPoint) -> Pick {
        Pick { spine: self.how.opens_at_a_spine().then_some(spine), ..self }
    }

    /// The spine chosen, if the move opens at one.
    pub fn spine(self) -> Option<PaperPoint> {
        self.spine.filter(|_| self.how.opens_at_a_spine())
    }
}

/// A fold line as the player chose it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Draft {
    /// The fold that lays `moving` on `target`.
    PointOnto { moving: Anchor, target: Anchor },
    /// The fold that lays the edge `moving` on the edge `target`.
    EdgeOnto { moving: Edge, target: Edge },
    /// The fold through two points of the paper. The paper on the left of
    /// the way from `from` to `to` moves.
    Through { from: Anchor, to: Anchor },
    /// A line drawn freely between two points of the packet. The paper on
    /// its left moves.
    Free { from: DVec2, to: DVec2 },
    /// A line of two alignments, made with "Align" (D112): one of the lines
    /// of `pair`, which runs along `line` on the packet and lands its
    /// moving feature at `lands` (see [`paper_fold::Candidate`]). The paper
    /// on the left of `line` moves.
    Aligned { pair: Alignments, line: Line2, lands: PaperPoint },
}

impl Draft {
    /// The same line with the other side moving.
    pub fn flipped(self) -> Draft {
        match self {
            Draft::PointOnto { moving, target } => Draft::PointOnto { moving: target, target: moving },
            Draft::EdgeOnto { moving, target } => Draft::EdgeOnto { moving: target, target: moving },
            Draft::Through { from, to } => Draft::Through { from: to, to: from },
            Draft::Free { from, to } => Draft::Free { from: to, to: from },
            Draft::Aligned { pair, line, lands } => flipped_alignments(pair, lands)
                .map_or(self, |(pair, lands)| Draft::Aligned { pair, line: line.reversed(), lands }),
        }
    }

    /// The points the player picked for the line: none for edges and for
    /// a free line.
    pub fn points(&self) -> Vec<Anchor> {
        match *self {
            Draft::PointOnto { moving, target } => vec![moving, target],
            Draft::Through { from, to } => vec![from, to],
            Draft::EdgeOnto { .. } | Draft::Free { .. } | Draft::Aligned { .. } => Vec::new(),
        }
    }

    /// The same line with its point at position `end` of [`Draft::points`]
    /// replaced.
    pub fn with_point(self, end: usize, point: Anchor) -> Draft {
        match (self, end) {
            (Draft::PointOnto { target, .. }, 0) => Draft::PointOnto { moving: point, target },
            (Draft::PointOnto { moving, .. }, 1) => Draft::PointOnto { moving, target: point },
            (Draft::Through { to, .. }, 0) => Draft::Through { from: point, to },
            (Draft::Through { from, .. }, 1) => Draft::Through { from, to: point },
            (unchanged, _) => unchanged,
        }
    }

    pub fn spec(&self) -> LineSpec {
        match *self {
            Draft::PointOnto { moving, target } => LineSpec::PointOnto { moving: moving.point, target: target.point },
            Draft::EdgeOnto { moving, target } => LineSpec::EdgeOnto { moving: moving.ends, target: target.ends },
            Draft::Through { from, to } => LineSpec::Through(from.point, to.point),
            Draft::Free { from, to } => {
                LineSpec::Free { point: from, direction: Angle::from_radians((to - from).to_angle()) }
            }
            Draft::Aligned { pair, lands, .. } => LineSpec::Aligned { pair, lands },
        }
    }

    /// The line on the packet as the picked places give it, without the
    /// engine: for drawing a line the engine refuses. `None` for two edges,
    /// whose line only the engine constructs.
    pub fn rough_line(&self) -> Option<Line2> {
        match *self {
            Draft::PointOnto { moving, target } => Line2::bisector(moving.on_packet, target.on_packet),
            Draft::EdgeOnto { .. } => None,
            Draft::Through { from, to } => Line2::through(from.on_packet, to.on_packet),
            Draft::Free { from, to } => Line2::through(from, to),
            Draft::Aligned { line, .. } => Some(line),
        }
    }

    /// The draft turned so that the smaller part of the paper moves: what a
    /// line through two points or a free line means until the player turns
    /// it (D18 "Preview before commit").
    pub fn with_the_smaller_side_moving(self, picks: &Picks) -> Draft {
        let Some(line) = self.rough_line() else { return self };
        let area = |part: Option<paper_geom::ConvexPolygon>| part.map_or(0.0, |part| part.area());
        let (left, right) = picks.outlines().iter().fold((0.0, 0.0), |(left, right), outline| {
            let split = outline.split(&line);
            (left + area(split.left), right + area(split.right))
        });
        // Equal halves stay as the player drew them.
        if left > right + paper_geom::AREA_EPS { self.flipped() } else { self }
    }
}

/// The pair with the other feature of each "onto" moving, and the landing
/// that then names the same line: the same place for a point and a line
/// (the image of the point on the line is the place of the line that lands
/// on the point), the other end for a line laid onto itself, whose
/// staying end it names. `None` if the engine refuses the pair so turned.
fn flipped_alignments(pair: Alignments, lands: PaperPoint) -> Option<(Alignments, PaperPoint)> {
    let flip = |alignment: Alignment| match alignment {
        Alignment::PointOntoLine { point, line } => Alignment::LineOntoPoint { line, point },
        Alignment::LineOntoPoint { line, point } => Alignment::PointOntoLine { point, line },
        other => other,
    };
    let (a, b) = pair.alignments();
    let onto_itself = [a, b].into_iter().find_map(|alignment| match alignment {
        Alignment::LineOntoItself(segment) => Some(segment.ends()),
        _ => None,
    });
    let lands = match onto_itself {
        Some((first, second)) if first == lands => second,
        Some((first, _)) => first,
        None => lands,
    };
    Some((Alignments::new(flip(a), flip(b)).ok()?, lands))
}

/// Flaps that lie on each other, among the flaps on the moving side of a
/// line: `count` of them, the first at position `first` of the engine's
/// list, which runs from the top of the packet down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FlapRun {
    pub first: usize,
    pub count: usize,
}

impl FlapRun {
    /// The topmost `count` flaps.
    pub fn top(count: usize) -> FlapRun {
        FlapRun { first: 0, count }
    }

    /// The run in the engine's terms, out of `total` flaps.
    pub fn choice(self, total: usize) -> FlapChoice {
        if self.is_all(total) {
            FlapChoice::All
        } else {
            FlapChoice::Only((self.first..self.first + self.count).collect())
        }
    }

    pub fn is_all(self, total: usize) -> bool {
        self.first == 0 && self.count >= total
    }

    fn fits(self, total: usize) -> bool {
        self.count > 0 && self.first + self.count <= total
    }
}

/// With at most this many flaps on the moving side, every run of them is
/// tried. With more, the runs from the top, those from the bottom and the
/// single flaps: the number of runs grows with the square of the flaps.
const FLAPS_FOR_EVERY_RUN: usize = 8;

/// The runs a player can choose from, of `total` flaps.
pub(super) fn every_run(total: usize) -> Vec<FlapRun> {
    let mut runs: Vec<FlapRun> = if total <= FLAPS_FOR_EVERY_RUN {
        (0..total).flat_map(|first| (1..=total - first).map(move |count| FlapRun { first, count })).collect()
    } else {
        let from_the_top = (1..=total).map(FlapRun::top);
        let from_the_bottom = (1..total).map(|count| FlapRun { first: total - count, count });
        let single = (0..total).map(|first| FlapRun { first, count: 1 });
        from_the_top.chain(from_the_bottom).chain(single).collect()
    };
    runs.sort();
    runs.dedup();
    runs
}

/// The runs that a fold takes when the player has not chosen: one flap,
/// two, and so on to all, from the top for a valley fold, which lifts
/// them, and from the bottom for a mountain fold, which takes them down.
/// A reverse fold, which turns its two layers opposite ways, counts from
/// the top.
fn plain_runs(direction: Direction, how: Move, total: usize) -> impl Iterator<Item = FlapRun> {
    let from_the_top = direction == Direction::Valley || how.opens_at_a_spine();
    (1..=total)
        .map(move |count| if from_the_top { FlapRun::top(count) } else { FlapRun { first: total - count, count } })
}

/// Which flaps a fold moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlapPick {
    /// The screen chooses: see [`suggested`].
    #[default]
    Suggested,
    /// The player chose these.
    Run(FlapRun),
}

/// The flaps a fold moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flaps {
    pub chosen: FlapRun,
    /// How many flaps lie on the moving side of the line.
    pub total: usize,
}

/// A choice of flaps that the engine accepts for a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub run: FlapRun,
    /// The area of the paper that the fold moves, in m².
    pub area: f64,
}

/// A piece of paper that a fold moves, as it lies on the packet before and
/// after.
#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    pub from: Vec<DVec2>,
    pub to: Vec<DVec2>,
}

/// A fold that can be made.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// The step, and after it its partner if "Mirror" gives it one.
    pub steps: Vec<Step>,
    /// The fold line of each step, on the packet.
    pub lines: Vec<Line2>,
    /// The paper that each step moves.
    pub moving: Vec<Vec<Moved>>,
    pub flaps: Flaps,
    /// The moved paper where it lands and stays in sight, as the player
    /// sees the packet: what the ghost fills. Convex outlines on the
    /// packet. All of it for a fold, whose flap lands on top.
    pub in_sight: Vec<Vec<DVec2>>,
    /// Where the moved paper ends up under paper that stays: under the
    /// layers above it for a tuck, between the layers of its flap for an
    /// inside reverse fold. Convex outlines on the packet. Empty for a
    /// fold.
    pub hidden: Vec<Vec<DVec2>>,
    /// Whether "Mirror" adds the mirror image of each step: the button
    /// then folds both sides.
    pub both_sides: bool,
    /// The packet after the steps.
    pub after: Packet,
}

/// Which fold of a pair the engine refuses, and why.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// The fold itself.
    Fold(FoldError),
    /// The fold can be made, its mirror image cannot.
    Partner(FoldError),
    /// The fold has no mirror image.
    NoPartner(NoPartner),
    /// A squash: no choice of flaps moves the paper that one of its steps
    /// must move and nothing else, since other paper is joined to it.
    JoinedFlaps,
}

/// A fold that cannot be made.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub why: Why,
    /// The line asked for, on the packet, where the picked places give one.
    pub line: Option<Line2>,
    /// The place the engine names, on the packet.
    pub at: Option<Mark>,
    /// The nearest line the engine would take, on the packet.
    pub instead: Option<Line2>,
    /// The paper on the moving side of the line.
    pub would_move: Vec<Moved>,
    /// The steps the engine was asked to make: the step, and its partner
    /// when the partner is refused. After the program's steps shown, they
    /// meet the same refusal again, as the journal keeps them.
    pub asked: Vec<Step>,
}

/// What [`propose`] is asked.
#[derive(Debug, Clone, Copy)]
pub struct Ask<'a> {
    pub packet: &'a Packet,
    pub picks: &'a Picks,
    pub draft: Draft,
    pub kind: Kind,
    /// The mirror line while "Mirror" is on.
    pub mirror: Option<MirrorLine>,
    pub pick: Pick,
    /// The side the player sees the packet from. A valley fold is a fold
    /// toward the player; the engine's directions are those of a viewer
    /// above the packet.
    pub side: ViewFrom,
}

impl Ask<'_> {
    /// The direction of the fold in the engine's terms. `None` for a crease.
    fn direction(&self) -> Option<Direction> {
        Some(self.kind.seen()?.stored(self.side))
    }

    /// The same question about another move, with the flaps the screen
    /// suggests for it.
    fn with_move(&self, how: Move) -> Ask<'_> {
        Ask { pick: Pick::of(how), ..*self }
    }
}

/// The steps that the draft would add, or why it cannot be folded.
/// What a line the player has chosen comes to. The refusal is boxed: it
/// carries the paper it would move, and is the rare case.
pub type Proposal = Result<Offer, Box<Refusal>>;

pub fn propose(ask: &Ask<'_>) -> Proposal {
    let spec = ask.draft.spec();
    let offer = |made: Made, flaps: Flaps| made.offer(flaps, ask);
    let Some(direction) = ask.direction() else {
        return attempt(ask, vec![Step::Crease(spec)])
            .map(|made| offer(made, Flaps { chosen: FlapRun::top(0), total: 0 }));
    };
    let total = flaps(ask.packet, &spec)
        .map_err(|error| {
            // The line itself is refused: so is a step along it with any flaps.
            let asked = vec![Step::Fold { line: spec, direction, flaps: FlapChoice::All }];
            refusal(ask, Why::Fold(error), ask.packet, asked)
        })?
        .len()
        .max(1);
    let step = |run: FlapRun| made_of(ask, spec, direction, run.choice(total));
    if let FlapPick::Run(run) = ask.pick.flaps
        && run.fits(total)
        && let Ok(made) = step(run)
    {
        return Ok(offer(made, Flaps { chosen: run, total }));
    }
    let mut tried: Vec<(FlapRun, Result<Made, Box<Refusal>>)> =
        plain_runs(direction, ask.pick.how, total).map(|run| (run, step(run))).collect();
    if let Some(at) = suggested(&tried, ask) {
        let (run, made) = tried.swap_remove(at);
        return made.map(|made| offer(made, Flaps { chosen: run, total }));
    }
    // No flaps from the top or the bottom: the largest run inside the
    // stack that the engine takes.
    let mut inside: Vec<FlapRun> =
        every_run(total).into_iter().filter(|run| !tried.iter().any(|(tried, _)| tried == run)).collect();
    inside.sort_by_key(|run| std::cmp::Reverse(run.count));
    for run in inside {
        if let Ok(made) = step(run) {
            return Ok(offer(made, Flaps { chosen: run, total }));
        }
    }
    // Nothing folds: the reason for all flaps.
    let (run, all) = tried.pop().expect("there is at least one flap");
    all.map(|made| offer(made, Flaps { chosen: run, total }))
}

/// Why a move is not offered for a line.
#[derive(Debug, Clone, PartialEq)]
pub enum NotHere {
    /// The engine refuses it.
    Refused(Why),
    /// A tuck of a flap that no layers lie on: it would land where the
    /// fold lands, so it is the fold.
    NothingAbove,
    /// A reverse fold whose line turns the tip the other way: the engine
    /// refuses it as paper through paper and makes the other way.
    OtherWay,
    /// No fold line waits, so the engine has nothing to answer for: the
    /// entry says what line the move needs (request 160).
    NoLine,
    /// The line makes a crease, which moves no paper.
    Crease,
}

/// The list of moves where the engine has no fold to answer for: while no
/// line waits, or while the kind of line is a crease. Every move is greyed
/// out with what it needs, so that the list says what it holds and how to
/// reach it.
pub fn not_yet(kind: Kind) -> Vec<Offered> {
    let not = if kind == Kind::Crease { NotHere::Crease } else { NotHere::NoLine };
    Move::ALL.iter().map(|&how| (how, Err(not.clone()))).collect()
}

/// A move, and whether the screen offers it for a line.
pub type Offered = (Move, Result<(), NotHere>);

/// Each move of [`Move::ALL`] for the line of `ask`, and why the screen
/// does not offer it, if it does not: the engine's answer for each, with
/// the flaps it suggests. Empty for a crease, which makes no move.
pub fn moves(ask: &Ask<'_>) -> Vec<Offered> {
    if ask.kind == Kind::Crease {
        return Vec::new();
    }
    let answers: Vec<(Move, Proposal)> = Move::ALL.iter().map(|&how| (how, propose(&ask.with_move(how)))).collect();
    let made = |how: Move| answers.iter().find(|(this, _)| *this == how).and_then(|(_, answer)| answer.as_ref().ok());
    let fits = |how: Move, answer: &Proposal| match (how, answer) {
        (Move::Tuck, Ok(tuck)) => match made(Move::Fold) {
            Some(fold) if fold.after.facets() == tuck.after.facets() => Err(NotHere::NothingAbove),
            _ => Ok(()),
        },
        (_, Ok(_)) => Ok(()),
        // A tip that opens at several spines asks which (D113): the move
        // can be chosen, and its dots say where.
        (_, Err(refusal)) if matches!(refusal.why, Why::Fold(FoldError::NoSpine { why: WhyNoSpine::Several, .. })) => {
            Ok(())
        }
        (Move::Reverse(way), Err(refusal))
            if matches!(refusal.why, Why::Fold(FoldError::PassesThrough { .. }))
                && made(Move::Reverse(other_way(way))).is_some() =>
        {
            Err(NotHere::OtherWay)
        }
        (_, Err(refusal)) => Err(NotHere::Refused(refusal.why.clone())),
    };
    answers.iter().map(|(how, answer)| (*how, fits(*how, answer))).collect()
}

/// Every choice of flaps that the engine accepts for the line of `ask`,
/// from the top of the packet down. Empty for a crease, which moves no
/// paper, and for a line the engine refuses.
pub fn choices(ask: &Ask<'_>) -> Vec<Choice> {
    let spec = ask.draft.spec();
    let (Some(direction), Ok(on_the_side)) = (ask.direction(), flaps(ask.packet, &spec)) else {
        return Vec::new();
    };
    let total = on_the_side.len().max(1);
    let area = |made: &Made| -> f64 {
        made.previews.first().map_or(0.0, |preview| preview.moving.iter().map(|piece| piece.outline.area()).sum())
    };
    every_run(total)
        .into_iter()
        .filter_map(|run| {
            let made = made_of(ask, spec, direction, run.choice(total));
            made.ok().map(|made| Choice { run, area: area(&made) })
        })
        .collect()
}

/// Which flaps a fold moves when the player has not said: the position in
/// `tried` of the run.
///
/// As many as the engine accepts. One case differs: while the paper is
/// folded in half along the mirror line and "Mirror" is on, a fold through
/// all layers turns both halves to the same side. The player who folds a
/// wing means one half, and the partner fold makes the other. So there the
/// largest choice that has a partner wins.
fn suggested(tried: &[(FlapRun, Result<Made, Box<Refusal>>)], ask: &Ask<'_>) -> Option<usize> {
    let legal = || tried.iter().enumerate().filter_map(|(at, (_, made))| made.as_ref().ok().map(|made| (at, made)));
    let in_half = ask.mirror.is_some_and(|mirror| halves_lie_on_each_other(ask.packet, &mirror));
    // `tried` runs from one flap to all of them.
    let paired = legal().filter(|(_, made)| made.both_sides).map(|(at, _)| at).max();
    paired.filter(|_| in_half).or_else(|| legal().map(|(at, _)| at).max())
}

/// True if the paper is folded in half along the mirror line, so that the
/// two halves of the plane lie on each other.
pub fn halves_lie_on_each_other(packet: &Packet, mirror: &MirrorLine) -> bool {
    let Some(across) = mirror.on_paper(packet.paper()) else { return false };
    let outline = packet.paper().outline();
    let mut beside = outline.vertices().iter().filter(|corner| across.signed_distance(**corner).abs() > SAME_PLACE);
    let lies_on_its_image = |corner: &DVec2| {
        let places = packet.locate(PaperPoint(*corner)).zip(packet.locate(PaperPoint(across.reflect(*corner))));
        places.is_some_and(|(corner, image)| corner.distance(image) < SAME_PLACE)
    };
    beside.clone().next().is_some() && beside.all(lies_on_its_image)
}

/// Steps the engine accepts, with what each does.
#[derive(Debug, Clone, PartialEq)]
struct Made {
    steps: Vec<Step>,
    previews: Vec<Preview>,
    /// Each step is followed by its mirror image.
    both_sides: bool,
}

impl Made {
    fn offer(self, flaps: Flaps, ask: &Ask<'_>) -> Offer {
        let lines = self.previews.iter().map(|preview| preview.line.line).collect();
        let moving: Vec<Vec<Moved>> =
            self.previews.iter().map(|preview| preview.moving.iter().map(moved).collect()).collect();
        let (in_sight, hidden) = match ask.pick.how {
            Move::Fold => (moving.iter().flatten().map(|piece| piece.to.clone()).collect(), Vec::new()),
            Move::Tuck | Move::Reverse(_) | Move::Squash => {
                let before = std::iter::once(ask.packet).chain(self.previews.iter().map(|preview| &preview.after));
                let seen = before.zip(&self.previews).map(|(before, preview)| landing(before, preview, ask.side));
                let (in_sight, hidden): (Vec<_>, Vec<_>) = seen.unzip();
                (in_sight.concat(), hidden.concat())
            }
        };
        let after = self.previews.last().map_or_else(|| ask.packet.clone(), |preview| preview.after.clone());
        Offer { steps: self.steps, lines, moving, flaps, in_sight, hidden, after, both_sides: self.both_sides }
    }
}

/// Where the paper that a step moved lies, seen from `side`, on the packet
/// after the step: the parts in sight, and the parts hidden. A part is
/// hidden where a staying layer lies nearer the viewer than a moved one and
/// covers it, and no moved layer nearer still covers that place. A part in
/// sight is a moved layer with every staying layer nearer than it cut away.
fn landing(before: &Packet, preview: &Preview, side: ViewFrom) -> (Vec<Vec<DVec2>>, Vec<Vec<DVec2>>) {
    let step = before.step_count();
    let facets = preview.after.facets();
    let outlines: Vec<ConvexPolygon> = facets.iter().map(paper_fold::Facet::packet_outline).collect();
    let moved = |at: usize| facets[at].moved_by.contains(&step);
    // The packet lists its facets from the bottom up.
    let nearer = |a: usize, b: usize| match side {
        ViewFrom::Above => a > b,
        ViewFrom::Below => a < b,
    };
    let all = 0..facets.len();
    let mut found = Vec::new();
    for cover in all.clone().filter(|&at| !moved(at)) {
        for under in all.clone().filter(|&at| moved(at) && nearer(cover, at)) {
            let Some(part) = outlines[cover].intersection(&outlines[under]) else { continue };
            let shown = all.clone().any(|at| moved(at) && nearer(at, cover) && outlines[at].overlaps(&part));
            if !shown {
                found.push(part.vertices().to_vec());
            }
        }
    }
    let in_sight = all.clone().filter(|&at| moved(at)).flat_map(|under| {
        let covers = all.clone().filter(move |&cover| !moved(cover) && nearer(cover, under));
        covers.fold(vec![outlines[under].clone()], |pieces, cover| {
            pieces.into_iter().flat_map(|piece| outside(piece, &outlines[cover])).collect()
        })
    });
    (in_sight.map(|piece| piece.vertices().to_vec()).collect(), found)
}

/// The parts of `piece` outside `cover`, as convex pieces: cut along each
/// edge of the cover in turn, the part beyond the edge is outside.
fn outside(piece: ConvexPolygon, cover: &ConvexPolygon) -> Vec<ConvexPolygon> {
    if !piece.overlaps(cover) {
        return vec![piece];
    }
    let mut rest = Some(piece);
    let mut found = Vec::new();
    // The corners of a polygon run anticlockwise: its inside lies on the
    // left of each edge.
    for (a, b) in cover.edges() {
        let Some(line) = Line2::through(a, b) else { continue };
        let Some(inside) = rest.take() else { break };
        let split = inside.split(&line);
        found.extend(split.right);
        rest = split.left;
    }
    found
}

fn moved(piece: &MovingPiece) -> Moved {
    let placed = |placement: &Isometry2| piece.outline.transformed(placement).vertices().to_vec();
    Moved { from: placed(&piece.from), to: placed(&piece.to) }
}

/// The steps of the move of `ask` along `spec` with these flaps, tried.
/// A squash the engine cannot build is refused with its reason.
fn made_of(ask: &Ask<'_>, spec: LineSpec, direction: Direction, flaps: FlapChoice) -> Result<Made, Box<Refusal>> {
    let steps = ask.pick.how.steps(ask.packet, spec, direction, flaps, ask.pick.spine());
    steps.map_err(|error| squash_refused(ask, error)).and_then(|steps| attempt(ask, steps))
}

/// Why the engine builds no squash, as the screen shows a refusal: the
/// place is named on the packet the refused step was tried on.
fn squash_refused(ask: &Ask<'_>, error: SquashError) -> Box<Refusal> {
    let packet = ask.packet;
    match error {
        SquashError::Flap(error) => refusal(ask, Why::Fold(error), packet, Vec::new()),
        SquashError::Open(StepRefused::Refused { step, error }) => refusal(ask, Why::Fold(error), packet, vec![*step]),
        SquashError::Open(StepRefused::NoSuchFlaps) => refusal(ask, Why::JoinedFlaps, packet, Vec::new()),
        SquashError::Flatten { open, refused } => {
            let opened = fold_step(packet, &open).ok();
            let asked_of = opened.as_ref().unwrap_or(packet);
            match refused {
                StepRefused::Refused { step, error } => refusal(ask, Why::Fold(error), asked_of, vec![*open, *step]),
                StepRefused::NoSuchFlaps => refusal(ask, Why::JoinedFlaps, asked_of, vec![*open]),
            }
        }
    }
}

/// Tries the steps of a move in turn, each followed by its partner while
/// "Mirror" is on: a fold and its mirror image, or the two steps of a
/// squash each followed by its image.
fn attempt(ask: &Ask<'_>, steps: Vec<Step>) -> Result<Made, Box<Refusal>> {
    let one = steps.len() == 1;
    let mut made = Made { steps: Vec::new(), previews: Vec::new(), both_sides: false };
    for step in steps {
        let before = made.previews.last().map_or(ask.packet, |preview| &preview.after);
        let asked = |more: &[Step]| made.steps.iter().chain(more).cloned().collect::<Vec<_>>();
        let first = preview_step(before, &step)
            .map_err(|error| refusal(ask, Why::Fold(error), before, asked(std::slice::from_ref(&step))))?;
        // Only the line the player drew is named by picked points; the
        // engine names the lines of a squash.
        let step = if one { on_the_paper_that_moves(step, &ask.draft, ask, &first.moving) } else { step };
        let partner = match ask.mirror {
            None => None,
            Some(mirror) => match fold_pair(before, &mirror, &step) {
                Ok(pair) => pair.partner,
                Err(PairError::First(error)) => return Err(refusal(ask, Why::Fold(error), before, asked(&[step]))),
                Err(PairError::NoPartner(none)) => {
                    return Err(refusal(ask, Why::NoPartner(none), before, asked(&[step])));
                }
                Err(PairError::Partner { error, partner }) => {
                    return Err(refusal(ask, Why::Partner(error), &first.after, asked(&[step, *partner])));
                }
            },
        };
        let second = match &partner {
            Some(partner) => Some(preview_step(&first.after, partner).map_err(|error| {
                refusal(ask, Why::Partner(error), &first.after, asked(&[step.clone(), partner.clone()]))
            })?),
            None => None,
        };
        made.both_sides = partner.is_some();
        made.steps.push(step);
        made.previews.push(first);
        made.steps.extend(partner);
        made.previews.extend(second);
    }
    Ok(made)
}

/// The step with its line named by points of the paper that moves.
///
/// Where layers lie on each other, several points of the paper share one
/// place, and the pointer cannot tell them apart. For the fold itself any of
/// them gives the same line. Its partner is constructed from the mirror
/// images of these points, after the fold: a point that the fold has moved
/// would put the partner's line elsewhere. So the moving point or edge is
/// taken from the paper that moves, and the target from paper that stays.
/// For a line of two alignments the same holds for the feature that moves
/// and the one it lands on; the landing is then the engine's for the pair
/// so named.
fn on_the_paper_that_moves(step: Step, draft: &Draft, ask: &Ask<'_>, moving: &[MovingPiece]) -> Step {
    if !step.is_fold() {
        return step;
    }
    let (picks, packet) = (ask.picks, ask.packet);
    let moves = |point: DVec2| moving.iter().any(|piece| piece.outline.contains(point));
    let point = |anchor: &Anchor, wanted: bool| {
        let there = picks.sharing_the_place_of(anchor);
        there.into_iter().find(|point| moves(point.0) == wanted).unwrap_or(anchor.point)
    };
    let edge = |edge: &Edge, wanted: bool| {
        let middle = |edge: &Edge| (edge.ends.0.0 + edge.ends.1.0) / 2.0;
        let others = picks.edges_sharing_the_place_of(edge);
        std::iter::once(*edge).chain(others).find(|edge| moves(middle(edge)) == wanted).unwrap_or(*edge).ends
    };
    let line = match draft {
        Draft::PointOnto { moving, target } => {
            LineSpec::PointOnto { moving: point(moving, true), target: point(target, false) }
        }
        Draft::EdgeOnto { moving, target } => {
            LineSpec::EdgeOnto { moving: edge(moving, true), target: edge(target, false) }
        }
        Draft::Through { .. } | Draft::Free { .. } => return step,
        Draft::Aligned { pair, line: drawn, .. } => {
            let anchor = |at: PaperPoint| Some(Anchor { point: at, on_packet: packet.locate(at)?, measure: None });
            let named_point = |at: PaperPoint, wanted: bool| anchor(at).map_or(at, |anchor| point(&anchor, wanted));
            let named_line = |segment: Segment, wanted: bool| {
                let (a, b) = segment.ends();
                let Some((on_a, on_b)) = packet.locate(a).zip(packet.locate(b)) else { return segment };
                let (a, b) = edge(&Edge { ends: (a, b), on_packet: (on_a, on_b) }, wanted);
                Segment::new(a, b).unwrap_or(segment)
            };
            let named = |alignment: Alignment| match alignment {
                Alignment::PointOntoLine { point, line } => {
                    Alignment::PointOntoLine { point: named_point(point, true), line: named_line(line, false) }
                }
                Alignment::LineOntoPoint { line, point } => {
                    Alignment::LineOntoPoint { line: named_line(line, true), point: named_point(point, false) }
                }
                on_the_line @ (Alignment::OnFold(_) | Alignment::LineOntoItself(_)) => on_the_line,
            };
            let (a, b) = pair.alignments();
            let Ok(renamed) = Alignments::new(named(a), named(b)) else { return step };
            if renamed == *pair {
                return step;
            }
            // The same line, as the pair so named gives it.
            let same = |candidate: &paper_fold::Candidate| {
                candidate.line.dir().dot(drawn.dir()) > 1.0 - SAME_PLACE
                    && candidate.line.signed_distance(drawn.point()).abs() < SAME_PLACE
            };
            let found = candidate_lines(packet, &renamed).ok().and_then(|lines| lines.into_iter().find(same));
            match found {
                Some(candidate) => LineSpec::Aligned { pair: renamed, lands: candidate.lands },
                None => return step,
            }
        }
    };
    with_line(step, line)
}

/// The same step along another line.
pub fn with_line(step: Step, line: LineSpec) -> Step {
    match step {
        Step::Crease(_) => Step::Crease(line),
        Step::Fold { direction, flaps, .. } => Step::Fold { line, direction, flaps },
        Step::Tuck { direction, flaps, .. } => Step::Tuck { line, direction, flaps },
        Step::Reverse { way, flaps, spine, .. } => Step::Reverse { line, way, flaps, spine },
    }
}

/// The place a refusal names, if it names one.
fn place_of(error: &FoldError) -> Option<Location> {
    match error {
        FoldError::Sliver { at, .. }
        | FoldError::NearGuide { at, .. }
        | FoldError::WouldTear { at, .. }
        | FoldError::Blocked { at, .. }
        | FoldError::TooThick { at, .. }
        | FoldError::PassesThrough { at, .. }
        | FoldError::NoSpine { at, .. } => Some(*at),
        FoldError::LineUndefined
        | FoldError::LineMissesPaper
        | FoldError::NoSuchFlap { .. }
        | FoldError::NoFlapChosen
        | FoldError::TooManyFacets { .. }
        | FoldError::Unaligned(_) => None,
    }
}

/// A refusal with what the view shows of it. `asked_of` is the packet the
/// refused step was tried on: for a partner, the packet after the fold.
fn refusal(ask: &Ask<'_>, why: Why, asked_of: &Packet, asked: Vec<Step>) -> Box<Refusal> {
    let place = match &why {
        Why::Fold(error) | Why::Partner(error) | Why::NoPartner(NoPartner::Refused(error)) => place_of(error),
        Why::NoPartner(NoPartner::PacketNotSymmetric { at }) => Some(*at),
        Why::NoPartner(_) | Why::JoinedFlaps => None,
    };
    let instead = match &why {
        Why::Fold(FoldError::Sliver { instead, .. } | FoldError::NearGuide { instead, .. }) => *instead,
        _ => None,
    };
    let constructed = resolve_line(ask.packet, &ask.draft.spec()).map(|line| line.constructed);
    let line = constructed.ok().or_else(|| ask.draft.rough_line());
    Box::new(Refusal {
        why,
        line,
        at: place.and_then(|place| place.on_packet(asked_of)),
        instead,
        would_move: line.map_or_else(Vec::new, |line| left_of(ask.picks, &line)),
        asked,
    })
}

/// The paper on the left of a line, and where a fold along it would put it.
pub fn left_of(picks: &Picks, line: &Line2) -> Vec<Moved> {
    let over = Isometry2::reflection(line);
    let parts = picks.outlines().iter().filter_map(|outline| outline.split(line).left);
    parts
        .map(|part| Moved { to: part.transformed(&over).vertices().to_vec(), from: part.vertices().to_vec() })
        .collect()
}

#[cfg(test)]
mod tests {
    use paper_fold::{Paper, Preset, fold_step, resolve_line};

    use super::super::pick::Ticks;
    use super::*;

    const W: f64 = 0.21;
    const H: f64 = 0.297;

    fn at(x: f64, y: f64) -> PaperPoint {
        PaperPoint(DVec2::new(x, y))
    }

    fn anchor(picks: &Picks, packet: &Packet, on_sheet: DVec2) -> Anchor {
        let place = packet.locate(PaperPoint(on_sheet)).expect("on the sheet");
        *picks.anchors().iter().find(|anchor| anchor.on_packet.distance(place) < 1e-9).expect("a landmark lies there")
    }

    /// The edge whose two ends lie where these points of the sheet lie.
    fn edge(picks: &Picks, packet: &Packet, from: DVec2, to: DVec2) -> Edge {
        let place = |point: DVec2| packet.locate(PaperPoint(point)).expect("on the sheet");
        let wanted = Edge { ends: (PaperPoint(from), PaperPoint(to)), on_packet: (place(from), place(to)) };
        *picks.edges().iter().find(|edge| edge.same_place(&wanted)).expect("an edge lies there")
    }

    fn folded(packet: &Packet, offer: &Offer) -> Packet {
        offer.steps.iter().fold(packet.clone(), |packet, step| fold_step(&packet, step).expect("an offer folds"))
    }

    fn ask<'a>(packet: &'a Packet, picks: &'a Picks, draft: Draft, kind: Kind) -> Ask<'a> {
        let mirror = Some(MirrorLine::LongCentreLine);
        Ask { packet, picks, draft, kind, mirror, pick: Pick::default(), side: ViewFrom::Above }
    }

    /// What the list of moves costs the first time a line waits: the line
    /// itself and each move, with "Mirror" on, on the Zip Dart before its
    /// reverse folds, its tucks, its fold in half and its wings, along the
    /// landmarks nearest to the lines of those steps. Run it in a release
    /// build:
    /// `cargo test -p paper-app --release --lib propose::tests::the_list_of_moves_is_fast -- --ignored --nocapture`.
    #[test]
    #[ignore = "a timing, meaningful only in a release build"]
    fn the_list_of_moves_is_fast() {
        let program = paper_fold::parse_program(include_str!("../../../paper-fold/tests/corpus/zip_dart.ron"))
            .expect("the corpus reads");
        let anchor = |picks: &Picks, packet: &Packet, on_sheet: DVec2| {
            let place = packet.locate(PaperPoint(on_sheet)).expect("on the sheet");
            let distance = |anchor: &&Anchor| anchor.on_packet.distance(place);
            *picks.anchors().iter().min_by(|a, b| distance(a).total_cmp(&distance(b))).expect("landmarks")
        };
        for (at, from, to) in [
            (3, DVec2::new(0.0, 0.087), DVec2::new(0.105, 0.192)),
            (7, DVec2::new(0.1575, 0.087), DVec2::new(0.1575, 0.0)),
            (9, DVec2::new(0.105, 0.0), DVec2::new(0.105, 0.192)),
            (10, DVec2::new(0.105, 0.192), DVec2::new(0.13125, 0.0)),
        ] {
            let packet = program.steps[..at]
                .iter()
                .try_fold(Packet::unfolded(program.paper).expect("valid paper"), |packet, step| {
                    fold_step(&packet, step)
                })
                .expect("the Zip Dart folds");
            let picks = Picks::of(&packet, Ticks::Off, ViewFrom::Above);
            let draft = Draft::Through { from: anchor(&picks, &packet, from), to: anchor(&picks, &packet, to) };
            let ask = ask(&packet, &picks, draft, Kind::Valley);
            let start = std::time::Instant::now();
            let rounds = 20;
            for _ in 0..rounds {
                let _ = propose(&ask);
                let _ = moves(&ask);
            }
            let taken = start.elapsed() / rounds;
            println!("step {at}: {} facets, the line and its moves in {taken:?}", packet.facets().len());
        }
    }

    /// The decisions of this module, without a pointer: what a player picks
    /// on the packet, with "Mirror" on, folds the classic dart of the presets.
    #[test]
    fn the_picks_of_a_player_fold_the_classic_dart_with_mirror_on() {
        let preset = Preset::ClassicDart.program();
        let wanted = paper_fold::fold(&preset).expect("the dart folds");
        let nose = DVec2::new(W / 2.0, H);
        let mut packet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let mut steps = Vec::new();
        // What the player picks for each fold: a line through two points, or
        // an edge laid on the centre line.
        type Pick = Box<dyn Fn(&Picks, &Packet) -> Draft>;
        let onto_centre = |from: DVec2, to: DVec2| -> Pick {
            Box::new(move |picks, packet| Draft::EdgeOnto {
                moving: edge(picks, packet, from, to),
                target: edge(picks, packet, DVec2::new(W / 2.0, 0.0), nose),
            })
        };
        let centre: fn() -> Pick = || {
            Box::new(|picks, packet| Draft::Through {
                from: anchor(picks, packet, DVec2::new(W / 2.0, 0.0)),
                to: anchor(picks, packet, DVec2::new(W / 2.0, H)),
            })
        };
        let folds: [(Kind, Pick); 5] = [
            (Kind::Crease, centre()),
            (Kind::Valley, onto_centre(DVec2::new(0.0, H), nose)),
            (Kind::Valley, onto_centre(nose, DVec2::new(0.0, 0.192))),
            (Kind::Valley, centre()),
            // The second corner fold ends where it meets the long edge.
            (Kind::Valley, onto_centre(nose, DVec2::new(0.0, H - W / 2.0 / 22.5_f64.to_radians().tan()))),
        ];
        for (kind, pick) in folds {
            let picks = Picks::of(&packet, Ticks::Off, ViewFrom::Above);
            let offer =
                propose(&ask(&packet, &picks, pick(&picks, &packet), kind)).expect("the dart's folds are legal");
            packet = folded(&packet, &offer);
            steps.extend(offer.steps);
        }
        assert_eq!(steps.len(), preset.steps.len(), "three pairs, the crease and the centre fold");
        assert_eq!(packet.facets().len(), wanted.facets().len());
        for (mine, theirs) in packet.facets().iter().zip(wanted.facets()) {
            let (mine, theirs) = (mine.packet_outline(), theirs.packet_outline());
            assert!(
                (mine.centroid() - theirs.centroid()).length() < 1e-6 && (mine.area() - theirs.area()).abs() < 1e-9
            );
        }
        assert!(
            matches!(&steps[6], Step::Fold { flaps: FlapChoice::Only(flaps), .. } if flaps == &[0, 1]),
            "the first wing takes the half on top: {:?}",
            steps[6]
        );
    }

    /// With "Mirror" on, a fold on one side of an unsymmetric packet has no
    /// partner, and is refused with the place that breaks the symmetry.
    #[test]
    fn a_fold_without_a_mirror_image_is_refused_as_a_pair_and_accepted_alone() {
        let sheet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let picks = Picks::of(&sheet, Ticks::Off, ViewFrom::Above);
        let corner = Draft::PointOnto {
            moving: anchor(&picks, &sheet, DVec2::new(0.0, H)),
            target: anchor(&picks, &sheet, DVec2::new(W / 2.0, H)),
        };
        let alone = Ask { mirror: None, ..ask(&sheet, &picks, corner, Kind::Valley) };
        let one_corner = folded(&sheet, &propose(&alone).expect("a corner folds to the middle of its edge"));

        let picks = Picks::of(&one_corner, Ticks::Off, ViewFrom::Above);
        let other = Draft::PointOnto {
            moving: anchor(&picks, &one_corner, DVec2::new(W, 0.0)),
            target: anchor(&picks, &one_corner, DVec2::new(W, H / 2.0)),
        };
        let refused = propose(&ask(&one_corner, &picks, other, Kind::Valley)).expect_err("the packet is not symmetric");
        assert!(matches!(refused.why, Why::NoPartner(NoPartner::PacketNotSymmetric { .. })), "{:?}", refused.why);
        assert!(refused.at.is_some() && refused.line.is_some() && !refused.would_move.is_empty());
        let alone = Ask { mirror: None, ..ask(&one_corner, &picks, other, Kind::Valley) };
        assert_eq!(propose(&alone).expect("alone it folds").steps.len(), 1);
    }

    #[test]
    fn a_line_through_two_points_moves_the_smaller_side_until_it_is_flipped() {
        let sheet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let picks = Picks::of(&sheet, Ticks::Off, ViewFrom::Above);
        // From the middle of the top edge to the middle of the left edge:
        // the top left corner is the smaller side, on the right of this way.
        let drawn = Draft::Through {
            from: anchor(&picks, &sheet, DVec2::new(W / 2.0, H)),
            to: anchor(&picks, &sheet, DVec2::new(0.0, H / 2.0)),
        };
        let turned = drawn.with_the_smaller_side_moving(&picks);
        assert_eq!(turned, drawn.flipped());
        assert_eq!(turned.with_the_smaller_side_moving(&picks), turned);
        let area = |offer: &Offer| -> f64 {
            let pieces = offer.moving.iter().flatten();
            pieces.map(|piece| paper_geom::ConvexPolygon::new(piece.from.clone()).expect("convex").area()).sum()
        };
        let alone = |draft| Ask { mirror: None, ..ask(&sheet, &picks, draft, Kind::Valley) };
        let (small, large) = (propose(&alone(turned)).expect("folds"), propose(&alone(drawn)).expect("folds"));
        assert!(area(&small) < area(&large));
    }

    #[test]
    fn a_line_beside_the_paper_is_refused_in_the_engines_words() {
        let sheet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let picks = Picks::of(&sheet, Ticks::Off, ViewFrom::Above);
        let beside = Draft::Free { from: DVec2::new(-0.05, 0.0), to: DVec2::new(-0.05, 0.1) };
        let refused =
            propose(&Ask { mirror: None, ..ask(&sheet, &picks, beside, Kind::Valley) }).expect_err("no paper");
        assert!(matches!(refused.why, Why::Fold(FoldError::LineMissesPaper)), "{:?}", refused.why);
    }

    /// The finding of the review: the lock of the Nakamura lock folds one
    /// flap inside the stack, which the screen could not choose. The engine
    /// is asked about every run of flaps, and the lock is among its answers.
    #[test]
    fn the_engine_says_which_flaps_can_move_also_inside_the_stack() {
        let preset = Preset::NakamuraLock.program();
        let Step::Fold { flaps: FlapChoice::Only(lock), .. } = &preset.steps[7] else { panic!("the lock fold") };
        assert_eq!(lock, &[1], "the preset folds the second flap from the top");
        let before = preset.steps[..7].iter().fold(Packet::unfolded(preset.paper).expect("valid"), |packet, step| {
            fold_step(&packet, step).expect("the Nakamura lock folds")
        });
        let picks = Picks::of(&before, Ticks::Off, ViewFrom::Above);
        // The lock line: across the packet, 109.3 mm above the bottom edge.
        let draft = Draft::Free { from: DVec2::new(0.15, 0.1093), to: DVec2::new(0.06, 0.1093) };
        let asked = Ask { mirror: None, ..ask(&before, &picks, draft, Kind::Valley) };
        let offered = choices(&asked);
        let inside = offered.iter().find(|choice| choice.run == FlapRun { first: 1, count: 1 });
        let inside = inside.unwrap_or_else(|| panic!("the flap inside is offered: {offered:?}"));
        let largest = offered.iter().map(|choice| choice.area).fold(0.0, f64::max);
        assert!(inside.area < largest / 2.0, "it is the small tip, by its area: {offered:?}");

        let pick = Pick::default().with_flaps(FlapPick::Run(inside.run));
        let chosen = propose(&Ask { pick, ..asked }).expect("the engine takes it");
        assert_eq!(chosen.flaps.chosen, inside.run);
        let wanted = fold_step(&before, &preset.steps[7]).expect("the preset's lock");
        let mine = folded(&before, &chosen);
        assert_eq!(mine.facets().len(), wanted.facets().len());
        for (mine, theirs) in mine.facets().iter().zip(wanted.facets()) {
            assert!((mine.packet_outline().centroid() - theirs.packet_outline().centroid()).length() < 1e-6);
        }
        // Every choice offered folds.
        for choice in &offered {
            let pick = Pick::default().with_flaps(FlapPick::Run(choice.run));
            assert!(propose(&Ask { pick, ..asked }).is_ok(), "{choice:?}");
        }
    }

    /// Review R32: `on_the_paper_that_moves` renames a step's construction
    /// onto points of the paper that moves and of the paper that stays,
    /// also where the construction comes back stored ("Choose the place
    /// again" keeps it). On A4 folded in half, each place of the packet's
    /// outer edges holds two points of the sheet, one of each half; a fold
    /// of one flap that stays clear of the crease moves one of them. The
    /// stored constructions, each tried with every choice of points:
    ///
    /// - the outer corner onto a point of the bottom edge 30 mm from it
    ///   (`PointOnto`), with the corner on the paper that moves or on the
    ///   paper that stays, and the target on either point at its place;
    /// - the outer side edge onto the crease (`EdgeOnto`), with the side
    ///   edge on either paper and its ends in either order.
    ///
    /// Each renamed construction has its moving feature on the paper that
    /// moves and gives the same line on the packet as the stored one.
    ///
    /// Why it cannot be wrong elsewhere: every point it takes lies within
    /// `SAME_PLACE` of the point it replaces (`Picks::sharing_the_place_of`,
    /// `Edge::same_place`), the line of a `PointOnto` or `EdgeOnto` depends
    /// only on the places of its features, and `edge_onto` does not depend
    /// on the order of an edge's ends. A target is never on the paper that
    /// moves: it lies across the fold from the moving feature, where no
    /// paper moves (checked below). A pair of alignments is renamed only
    /// if the renamed pair gives the drawn line, which the function checks
    /// itself.
    #[test]
    fn a_stored_construction_renamed_onto_the_paper_that_moves_keeps_its_line() {
        let in_half = Step::Fold {
            line: LineSpec::Through(at(W / 2.0, H), at(W / 2.0, 0.0)),
            direction: Direction::Valley,
            flaps: FlapChoice::All,
        };
        let before = fold_step(&Packet::unfolded(Paper::A4_80).expect("A4"), &in_half).expect("folds in half");
        let picks = Picks::of(&before, Ticks::Off, ViewFrom::Above);
        let place = |point: PaperPoint| before.locate(point).expect("on the sheet");
        let line_of = |spec: &LineSpec| resolve_line(&before, spec).expect("the line resolves").line;
        let one_flap =
            |line: LineSpec| Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::Only(vec![0]) };
        // The two points of the sheet at one place, one of each half.
        let twins = |x: f64, y: f64| {
            let twins = [at(x, y), at(W - x, y)];
            assert!(place(twins[0]).distance(place(twins[1])) < 1e-9, "the halves lie on each other");
            twins
        };
        let (corners, targets) = (twins(0.0, 0.0), twins(0.03, 0.0));
        let anchor = |point: PaperPoint| Anchor { point, on_packet: place(point), measure: None };
        let edge = |ends: (PaperPoint, PaperPoint)| Edge { ends, on_packet: (place(ends.0), place(ends.1)) };
        let side = |corner: PaperPoint| (corner, at(corner.0.x, H));
        let crease = (at(W / 2.0, 0.0), at(W / 2.0, H));
        let middle = |(a, b): (PaperPoint, PaperPoint)| PaperPoint((a.0 + b.0) / 2.0);
        let mut drafts = Vec::new();
        for (corner, target) in corners.into_iter().flat_map(|corner| targets.map(|target| (corner, target))) {
            drafts.push((
                Draft::PointOnto { moving: anchor(corner), target: anchor(target) },
                LineSpec::PointOnto { moving: corner, target },
                (target, middle(side(corner))),
            ));
        }
        for corner in corners {
            let (a, b) = side(corner);
            for ends in [(a, b), (b, a)] {
                drafts.push((
                    Draft::EdgeOnto { moving: edge(ends), target: edge(crease) },
                    LineSpec::EdgeOnto { moving: ends, target: crease },
                    (middle(crease), middle(ends)),
                ));
            }
        }
        for (draft, stored, (target, twin_side)) in drafts {
            let moving = preview_step(&before, &one_flap(stored)).expect("one flap folds").moving;
            let moves = |point: PaperPoint| moving.iter().any(|piece| piece.outline.contains(point.0));
            let twin = PaperPoint(DVec2::new(W - twin_side.0.x, twin_side.0.y));
            assert!(moves(twin_side) != moves(twin), "one of the two halves moves: {stored:?}");
            assert!(!moves(target), "no paper at the target's place moves: {stored:?}");
            let asked = Ask { mirror: None, ..ask(&before, &picks, draft, Kind::Valley) };
            let renamed = on_the_paper_that_moves(one_flap(stored), &draft, &asked, &moving);
            let case = format!("{stored:?} -> {:?}", renamed.line());
            let moved = match *renamed.line() {
                LineSpec::PointOnto { moving, .. } => moving,
                LineSpec::EdgeOnto { moving, .. } => middle(moving),
                _ => panic!("{case}"),
            };
            assert!(moves(moved), "{case}");
            let (old, new) = (line_of(&stored), line_of(renamed.line()));
            assert!(new.dir().dot(old.dir()) > 1.0 - 1e-12, "{case}");
            assert!(new.signed_distance(old.point()).abs() < 1e-9, "{case}");
        }
    }

    #[test]
    fn the_halves_lie_on_each_other_only_after_the_centre_fold() {
        let dart = Preset::ClassicDart.program();
        let mirror = MirrorLine::LongCentreLine;
        let mut packet = Packet::unfolded(dart.paper).expect("valid");
        let mut seen = Vec::new();
        for step in &dart.steps {
            packet = fold_step(&packet, step).expect("the dart folds");
            seen.push(halves_lie_on_each_other(&packet, &mirror));
        }
        assert_eq!(seen, [false, false, false, false, false, true, false, true]);
    }
}
