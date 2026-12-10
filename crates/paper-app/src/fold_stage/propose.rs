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

use paper_fold::{
    Direction, FlapChoice, FoldError, LineSpec, Location, Mark, MirrorLine, MovingPiece, NoPartner, Packet, PairError,
    PaperPoint, Preview, Step, ViewFrom, flaps, fold_pair, preview_step, resolve_line,
};
use paper_geom::{Angle, DVec2, Isometry2, Line2};

use super::pick::{Anchor, Edge, Picks};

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

    pub fn direction(self) -> Option<Direction> {
        match self {
            Kind::Valley => Some(Direction::Valley),
            Kind::Mountain => Some(Direction::Mountain),
            Kind::Crease => None,
        }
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
}

impl Draft {
    /// The same line with the other side moving.
    pub fn flipped(self) -> Draft {
        match self {
            Draft::PointOnto { moving, target } => Draft::PointOnto { moving: target, target: moving },
            Draft::EdgeOnto { moving, target } => Draft::EdgeOnto { moving: target, target: moving },
            Draft::Through { from, to } => Draft::Through { from: to, to: from },
            Draft::Free { from, to } => Draft::Free { from: to, to: from },
        }
    }

    /// The points the player picked for the line: none for edges and for
    /// a free line.
    pub fn points(&self) -> Vec<Anchor> {
        match *self {
            Draft::PointOnto { moving, target } => vec![moving, target],
            Draft::Through { from, to } => vec![from, to],
            Draft::EdgeOnto { .. } | Draft::Free { .. } => Vec::new(),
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
        }
    }

    /// The line on the packet as the picked places give it, without the
    /// engine: for drawing a line the engine refuses. `None` for two edges,
    /// whose line only the engine constructs.
    fn rough_line(&self) -> Option<Line2> {
        match *self {
            Draft::PointOnto { moving, target } => Line2::bisector(moving.on_packet, target.on_packet),
            Draft::EdgeOnto { .. } => None,
            Draft::Through { from, to } => Line2::through(from.on_packet, to.on_packet),
            Draft::Free { from, to } => Line2::through(from, to),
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
fn every_run(total: usize) -> Vec<FlapRun> {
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
fn plain_runs(direction: Direction, total: usize) -> impl Iterator<Item = FlapRun> {
    (1..=total).map(move |count| match direction {
        Direction::Valley => FlapRun::top(count),
        Direction::Mountain => FlapRun { first: total - count, count },
    })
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
    pub flaps: FlapPick,
    /// The side the player sees the packet from. A valley fold is a fold
    /// toward the player; the engine's directions are those of a viewer
    /// above the packet.
    pub side: ViewFrom,
}

impl Ask<'_> {
    /// The direction of the fold in the engine's terms. `None` for a crease.
    fn direction(&self) -> Option<Direction> {
        let seen = self.kind.direction()?;
        Some(match (self.side, seen) {
            (ViewFrom::Above, seen) => seen,
            (ViewFrom::Below, Direction::Valley) => Direction::Mountain,
            (ViewFrom::Below, Direction::Mountain) => Direction::Valley,
        })
    }
}

/// The steps that the draft would add, or why it cannot be folded.
/// What a line the player has chosen comes to. The refusal is boxed: it
/// carries the paper it would move, and is the rare case.
pub type Proposal = Result<Offer, Box<Refusal>>;

pub fn propose(ask: &Ask<'_>) -> Proposal {
    let spec = ask.draft.spec();
    let Some(direction) = ask.direction() else {
        return attempt(ask, Step::Crease(spec)).map(|made| made.offer(Flaps { chosen: FlapRun::top(0), total: 0 }));
    };
    let total = flaps(ask.packet, &spec).map_err(|error| refusal(ask, Why::Fold(error), ask.packet))?.len().max(1);
    let step = |run: FlapRun| Step::Fold { line: spec, direction, flaps: run.choice(total) };
    if let FlapPick::Run(run) = ask.flaps
        && run.fits(total)
        && let Ok(made) = attempt(ask, step(run))
    {
        return Ok(made.offer(Flaps { chosen: run, total }));
    }
    let mut tried: Vec<(FlapRun, Result<Made, Box<Refusal>>)> =
        plain_runs(direction, total).map(|run| (run, attempt(ask, step(run)))).collect();
    if let Some(at) = suggested(&tried, ask) {
        let (run, made) = tried.swap_remove(at);
        return made.map(|made| made.offer(Flaps { chosen: run, total }));
    }
    // No flaps from the top or the bottom: the largest run inside the
    // stack that the engine takes.
    let mut inside: Vec<FlapRun> =
        every_run(total).into_iter().filter(|run| !tried.iter().any(|(tried, _)| tried == run)).collect();
    inside.sort_by_key(|run| std::cmp::Reverse(run.count));
    for run in inside {
        if let Ok(made) = attempt(ask, step(run)) {
            return Ok(made.offer(Flaps { chosen: run, total }));
        }
    }
    // Nothing folds: the reason for all flaps.
    let (run, all) = tried.pop().expect("there is at least one flap");
    all.map(|made| made.offer(Flaps { chosen: run, total }))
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
            let step = Step::Fold { line: spec, direction, flaps: run.choice(total) };
            attempt(ask, step).ok().map(|made| Choice { run, area: area(&made) })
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
    let paired = legal().filter(|(_, made)| made.steps.len() == 2).map(|(at, _)| at).max();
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
}

impl Made {
    fn offer(self, flaps: Flaps) -> Offer {
        let lines = self.previews.iter().map(|preview| preview.line.line).collect();
        let moving = self.previews.iter().map(|preview| preview.moving.iter().map(moved).collect()).collect();
        Offer { steps: self.steps, lines, moving, flaps }
    }
}

fn moved(piece: &MovingPiece) -> Moved {
    let placed = |placement: &Isometry2| piece.outline.transformed(placement).vertices().to_vec();
    Moved { from: placed(&piece.from), to: placed(&piece.to) }
}

/// Tries one step, with its partner while "Mirror" is on.
fn attempt(ask: &Ask<'_>, step: Step) -> Result<Made, Box<Refusal>> {
    let first = preview_step(ask.packet, &step).map_err(|error| refusal(ask, Why::Fold(error), ask.packet))?;
    let step = on_the_paper_that_moves(step, &ask.draft, ask.picks, &first.moving);
    let Some(mirror) = ask.mirror else { return Ok(Made { steps: vec![step], previews: vec![first] }) };
    match fold_pair(ask.packet, &mirror, &step) {
        Ok(pair) => match pair.partner {
            None => Ok(Made { steps: vec![step], previews: vec![first] }),
            Some(partner) => {
                let second = preview_step(&first.after, &partner)
                    .map_err(|error| refusal(ask, Why::Partner(error), &first.after))?;
                Ok(Made { steps: vec![step, partner], previews: vec![first, second] })
            }
        },
        Err(PairError::First(error)) => Err(refusal(ask, Why::Fold(error), ask.packet)),
        Err(PairError::NoPartner(none)) => Err(refusal(ask, Why::NoPartner(none), ask.packet)),
        Err(PairError::Partner { error, .. }) => Err(refusal(ask, Why::Partner(error), &first.after)),
    }
}

/// The step with its line named by points of the paper that moves.
///
/// Where layers lie on each other, several points of the paper share one
/// place, and the pointer cannot tell them apart. For the fold itself any of
/// them gives the same line. Its partner is constructed from the mirror
/// images of these points, after the fold: a point that the fold has moved
/// would put the partner's line elsewhere. So the moving point or edge is
/// taken from the paper that moves, and the target from paper that stays.
fn on_the_paper_that_moves(step: Step, draft: &Draft, picks: &Picks, moving: &[MovingPiece]) -> Step {
    let Step::Fold { direction, flaps, .. } = &step else { return step };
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
    };
    Step::Fold { line, direction: *direction, flaps: flaps.clone() }
}

/// The place a refusal names, if it names one.
fn place_of(error: &FoldError) -> Option<Location> {
    match error {
        FoldError::Sliver { at, .. }
        | FoldError::WouldTear { at, .. }
        | FoldError::Blocked { at, .. }
        | FoldError::TooThick { at, .. } => Some(*at),
        FoldError::LineUndefined
        | FoldError::LineMissesPaper
        | FoldError::NoSuchFlap { .. }
        | FoldError::NoFlapChosen
        | FoldError::TooManyFacets { .. } => None,
    }
}

/// A refusal with what the view shows of it. `asked_of` is the packet the
/// refused step was tried on: for a partner, the packet after the fold.
fn refusal(ask: &Ask<'_>, why: Why, asked_of: &Packet) -> Box<Refusal> {
    let place = match &why {
        Why::Fold(error) | Why::Partner(error) | Why::NoPartner(NoPartner::Refused(error)) => place_of(error),
        Why::NoPartner(NoPartner::PacketNotSymmetric { at }) => Some(*at),
        Why::NoPartner(_) => None,
    };
    let instead = match &why {
        Why::Fold(FoldError::Sliver { instead, .. }) => *instead,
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
    use paper_fold::{Paper, Preset, fold_step};

    use super::super::pick::Ticks;
    use super::*;

    const W: f64 = 0.21;
    const H: f64 = 0.297;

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
        Ask { packet, picks, draft, kind, mirror, flaps: FlapPick::Suggested, side: ViewFrom::Above }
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

        let chosen = propose(&Ask { flaps: FlapPick::Run(inside.run), ..asked }).expect("the engine takes it");
        assert_eq!(chosen.flaps.chosen, inside.run);
        let wanted = fold_step(&before, &preset.steps[7]).expect("the preset's lock");
        let mine = folded(&before, &chosen);
        assert_eq!(mine.facets().len(), wanted.facets().len());
        for (mine, theirs) in mine.facets().iter().zip(wanted.facets()) {
            assert!((mine.packet_outline().centroid() - theirs.packet_outline().centroid()).length() < 1e-6);
        }
        // Every choice offered folds.
        for choice in &offered {
            assert!(propose(&Ask { flaps: FlapPick::Run(choice.run), ..asked }).is_ok(), "{choice:?}");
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
