//! The tool "Align" (D112): a fold line from two alignments, one action
//! for each of its two freedoms.
//!
//! - A click on a point: the fold goes through it.
//! - A click on an edge or a crease: the fold lays it onto itself.
//! - A point dragged onto an edge or a crease, or one of those dragged onto
//!   a point: what is dragged moves and lands on the other.
//!
//! The pair of the two actions comes from the engine
//! ([`paper_fold::readings`]), and so do its lines
//! ([`paper_fold::candidate_lines`]). What the player has done so far is an
//! [`Aligning`]: a half-made line is one of its states, never a line that
//! waits. A line that waits is a [`Draft::Aligned`] like any other draft.

use egui::Pos2;
use paper_fold::{
    Alignment, Alignments, FoldError, FoldFailure, LineSpec, NoPartner, Packet, PaperPoint, Pick as Feature, Segment,
    Step, Unaligned, candidate_lines, readings,
};
use paper_geom::DVec2;

use super::FoldTool;
use super::gesture::{Grip, PointerInput, Reach};
use super::pick::{Anchor, Edge, Picks};
use super::propose::{Draft, with_line};
use crate::plane::Plane;

/// Two lines closer than this on the packet are one line, in metres.
const SAME_LINE: f64 = 1e-6;

/// Which of a point and a line moves when one is dragged onto the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mover {
    Point,
    Line,
}

/// What one action of "Align" says about the fold line: one alignment of
/// the paper the player sees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Said {
    /// A click on a point: the fold goes through it.
    Through(Anchor),
    /// A click on an edge or a crease: the fold lays it onto itself.
    Square(Edge),
    /// A point and a line, one dragged onto the other: `moves` is the one
    /// dragged.
    Onto { point: Anchor, line: Edge, moves: Mover },
}

impl Said {
    /// The alignment, in the engine's terms.
    fn alignment(self) -> Option<Alignment> {
        Some(match self {
            Said::Through(point) => Alignment::OnFold(point.point),
            Said::Square(line) => Alignment::LineOntoItself(segment(&line)?),
            Said::Onto { point, line, moves: Mover::Point } => {
                Alignment::PointOntoLine { point: point.point, line: segment(&line)? }
            }
            Said::Onto { point, line, moves: Mover::Line } => {
                Alignment::LineOntoPoint { line: segment(&line)?, point: point.point }
            }
        })
    }

    /// The points and lines the action picked, as the engine reads picks.
    fn features(self) -> Vec<Feature> {
        let line = |edge: &Edge| segment(edge).map(Feature::Line);
        match self {
            Said::Through(point) => vec![Feature::Point(point.point)],
            Said::Square(edge) => line(&edge).into_iter().collect(),
            Said::Onto { point, line: edge, .. } => {
                std::iter::once(Feature::Point(point.point)).chain(line(&edge)).collect()
            }
        }
    }

    /// The points the action picked, on the packet: what the view marks.
    pub fn points(self) -> Vec<DVec2> {
        match self {
            Said::Through(point) | Said::Onto { point, .. } => vec![point.on_packet],
            Said::Square(_) => Vec::new(),
        }
    }

    /// The lines the action picked, on the packet.
    pub fn lines(self) -> Vec<(DVec2, DVec2)> {
        match self {
            Said::Square(line) | Said::Onto { line, .. } => vec![line.on_packet],
            Said::Through(_) => Vec::new(),
        }
    }
}

fn segment(edge: &Edge) -> Option<Segment> {
    Segment::new(edge.ends.0, edge.ends.1).ok()
}

/// The pair of alignments two actions said: of the engine's readings of
/// the points and lines they picked, the one whose two alignments are
/// these. `None` for a pair the engine's type refuses, which the engine
/// reads into nothing: two points on the fold, two lines onto themselves,
/// one point or line in both.
pub fn pair_of(first: Said, second: Said) -> Option<Alignments> {
    let (a, b) = (first.alignment()?, second.alignment()?);
    let features: Vec<Feature> = first.features().into_iter().chain(second.features()).collect();
    readings(&features).into_iter().find(|pair| {
        let (x, y) = pair.alignments();
        (x == a && y == b) || (x == b && y == a)
    })
}

/// Which side of one line moves, where the engine gives both sides as two
/// candidates: a point on the fold and a line onto itself (O4) say nothing
/// about it. A pair with an incidence names the feature that moves, and so
/// the side; its candidates are taken as they are.
#[derive(Debug, Clone, Copy)]
pub enum Side<'a> {
    /// The smaller part of the paper, for a new line (D18 "Which side
    /// moves").
    Smaller(&'a Picks),
    /// The side whose landing lies nearest to the one a step stores, for a
    /// line chosen again: the end of the line onto itself that stays.
    Stored(PaperPoint),
}

/// The lines of `pair` on `packet`, each as a line that can wait: the
/// engine's candidates, one per line, never turned. Of the two candidates
/// that are the two sides of one line, `side` takes one.
pub fn lines_of(packet: &Packet, pair: Alignments, side: Side<'_>) -> Result<Vec<Draft>, FoldError> {
    let drafts: Vec<Draft> = candidate_lines(packet, &pair)?
        .into_iter()
        .map(|candidate| Draft::Aligned { pair, line: candidate.line, lands: candidate.lands })
        .collect();
    let mut lines: Vec<Draft> = Vec::new();
    for draft in &drafts {
        if lines.iter().any(|kept| same_line(kept, draft)) {
            continue;
        }
        let sides: Vec<Draft> = drafts.iter().filter(|other| same_line(other, draft)).copied().collect();
        let chosen = match side {
            Side::Smaller(picks) => {
                sides.iter().find(|side| side.with_the_smaller_side_moving(picks) == **side).copied()
            }
            Side::Stored(stored) => {
                let distance = |draft: &Draft| match draft {
                    Draft::Aligned { lands, .. } => lands.0.distance(stored.0),
                    _ => f64::INFINITY,
                };
                sides.iter().min_by(|a, b| distance(a).total_cmp(&distance(b))).copied()
            }
        };
        lines.push(chosen.unwrap_or(*draft));
    }
    Ok(lines)
}

/// True if two aligned lines lie on each other, whichever way they run.
fn same_line(a: &Draft, b: &Draft) -> bool {
    match (a, b) {
        (Draft::Aligned { line: a, .. }, Draft::Aligned { line: b, .. }) => {
            a.dir().perp_dot(b.dir()).abs() < SAME_LINE && a.signed_distance(b.point()).abs() < SAME_LINE
        }
        _ => false,
    }
}

/// The pointer in the middle of one action.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Hand {
    #[default]
    Up,
    /// The pointer went down on `grip` and is at `pointer` now.
    Down { grip: Grip, pointer: Pos2 },
    /// A press that was taken away, as when the window lost the keyboard:
    /// the rest of it does nothing.
    Lost,
}

impl Hand {
    /// The hand after one frame of input, and the action it ended with.
    fn after(self, input: &PointerInput, reach: &Reach<'_>) -> (Hand, Option<Said>) {
        if input.cancelled {
            let held = input.held.is_some() && !input.released;
            return match self {
                Hand::Down { .. } | Hand::Lost if held => (Hand::Lost, None),
                _ => (Hand::Up, None),
            };
        }
        if self == Hand::Lost {
            let over = input.released || input.held.is_none();
            return (if over { Hand::Up } else { Hand::Lost }, None);
        }
        let mut hand = self;
        if let Some(at) = input.pressed
            && let Some(grip) = reach.grip_at(FoldTool::Align, at, None)
        {
            hand = Hand::Down { grip, pointer: at };
        }
        if let (Hand::Down { grip, .. }, Some(at)) = (hand, input.held) {
            hand = Hand::Down { grip, pointer: at };
        }
        match hand {
            Hand::Down { grip, pointer } if input.released => (Hand::Up, said(grip, pointer, reach)),
            _ => (hand, None),
        }
    }

    /// The thing the pointer holds.
    pub fn grip(self) -> Option<Grip> {
        match self {
            Hand::Down { grip, .. } => Some(grip),
            Hand::Up | Hand::Lost => None,
        }
    }
}

/// What a press on `grip` let go at `pointer` says: a click where it went
/// down, or a point dropped on a line, or a line on a point.
fn said(grip: Grip, pointer: Pos2, reach: &Reach<'_>) -> Option<Said> {
    let here = reach.grip_at(FoldTool::Align, pointer, None);
    let still = |here: &Grip| match (grip, here) {
        (Grip::Point(a), Grip::Point(b)) => a.on_packet.distance(b.on_packet) < SAME_LINE,
        (Grip::Edge(a), Grip::Edge(b)) => a.same_place(b),
        _ => false,
    };
    if here.as_ref().is_some_and(still) {
        return match grip {
            Grip::Point(point) => Some(Said::Through(point)),
            Grip::Edge(line) => Some(Said::Square(line)),
            Grip::Spot(_) => None,
        };
    }
    match grip {
        // A point lands on a line: the line under the pointer, also where a
        // point of it lies closer.
        Grip::Point(point) => {
            let line = reach.picks.edge_at(reach.to_screen, pointer, reach.within, None)?;
            Some(Said::Onto { point, line, moves: Mover::Point })
        }
        Grip::Edge(line) => {
            let point = reach.picks.anchor_at(reach.to_screen, pointer, reach.within)?;
            Some(Said::Onto { point, line, moves: Mover::Line })
        }
        Grip::Spot(_) => None,
    }
}

/// The lines of a pair, for the player to take one of.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// Two or three lines, each a [`Draft::Aligned`].
    pub lines: Vec<Draft>,
    /// The line drawn as the fold line, with its ghost: the one a click or
    /// Enter takes.
    pub strong: usize,
    /// The step whose line is chosen again, after an edit of an earlier
    /// step moved its landing away (D112): `None` for a new line.
    pub again: Option<Again>,
}

/// A step whose aligned line no longer lands where it did, chosen again.
#[derive(Debug, Clone, PartialEq)]
pub struct Again {
    pub step: usize,
    /// The landing the step stores.
    pub stored: PaperPoint,
    /// The landing nearest to it, where the engine names one.
    pub nearest: Option<PaperPoint>,
    /// What becomes of the next step with each line of the choice, in the
    /// order of [`Choice::lines`].
    pub images: Vec<Image>,
}

/// What becomes of the step after an aligned step chosen again, with one
/// line of the choice.
#[derive(Debug, Clone, PartialEq)]
pub enum Image {
    /// The next step is not the step's mirror image: it stays as it is.
    Unrelated,
    /// The next step is its mirror image, made again from the line taken.
    Made(Step),
    /// The next step is its mirror image, but the line taken has none: the
    /// next step keeps its own line.
    Kept(NoPartner),
}

impl Choice {
    /// The line a click or Enter takes.
    pub fn strong(&self) -> Draft {
        self.lines[self.strong]
    }

    /// Makes the next line strong.
    pub fn next(&mut self) {
        self.strong = (self.strong + 1) % self.lines.len().max(1);
    }

    /// The line nearest to `at` on the packet.
    pub fn nearest(&self, at: DVec2) -> usize {
        let distance = |draft: &Draft| match draft {
            Draft::Aligned { line, .. } => line.signed_distance(at).abs(),
            _ => f64::INFINITY,
        };
        let by_distance = self.lines.iter().enumerate().map(|(index, draft)| (index, distance(draft)));
        by_distance.min_by(|a, b| a.1.total_cmp(&b.1)).map_or(self.strong, |(index, _)| index)
    }
}

/// Two actions for which the engine finds no line.
#[derive(Debug, Clone, PartialEq)]
pub struct Unfixed {
    pub said: [Said; 2],
    /// Why: `Unaligned` (parallel, dependent, no line), or a feature the
    /// engine cannot place.
    pub why: FoldError,
}

/// How far the player is with a line of "Align".
#[derive(Debug, Clone, PartialEq)]
pub enum Aligning {
    /// No action done; the pointer may be in the middle of the first.
    Start(Hand),
    /// One action done: half a line. The pointer may be in the middle of
    /// the second.
    Half { first: Said, hand: Hand },
    /// The pair gives several lines; the player takes one.
    Choosing(Choice),
    /// The engine finds no line for the two actions. The next action
    /// starts over.
    Refused { unfixed: Box<Unfixed>, hand: Hand },
}

impl Default for Aligning {
    fn default() -> Self {
        Aligning::Start(Hand::Up)
    }
}

/// What a frame of input makes of an [`Aligning`].
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    Aligning(Aligning),
    /// One line: it waits for its button.
    Waits(Draft),
}

impl Aligning {
    /// What the player has done after one frame of pointer input. `lines`
    /// gives the lines of a pair on the packet shown ([`lines_of`]).
    pub fn after(
        self,
        input: &PointerInput,
        reach: &Reach<'_>,
        lines: &dyn Fn(Alignments) -> Result<Vec<Draft>, FoldError>,
    ) -> Next {
        let started = |hand: Hand, said: Option<Said>, otherwise: Aligning| match said {
            Some(first) => Next::Aligning(Aligning::Half { first, hand }),
            None => Next::Aligning(otherwise),
        };
        match self {
            Aligning::Start(hand) => {
                let (hand, said) = hand.after(input, reach);
                started(hand, said, Aligning::Start(hand))
            }
            Aligning::Refused { unfixed, hand } => {
                let (hand, said) = hand.after(input, reach);
                started(hand, said, Aligning::Refused { unfixed, hand })
            }
            Aligning::Half { first, hand } => match hand.after(input, reach) {
                (hand, None) => Next::Aligning(Aligning::Half { first, hand }),
                (hand, Some(second)) => paired(first, second, hand, lines),
            },
            // The lines take a click, not a grip: see `folding`.
            Aligning::Choosing(choice) => Next::Aligning(Aligning::Choosing(choice)),
        }
    }

    /// True while the pointer belongs to the tool and not to the camera.
    pub fn holds_the_pointer(&self) -> bool {
        matches!(self.hand(), Some(Hand::Down { .. } | Hand::Lost))
    }

    /// The pointer in the middle of an action.
    pub fn hand(&self) -> Option<Hand> {
        match self {
            Aligning::Start(hand) | Aligning::Half { hand, .. } | Aligning::Refused { hand, .. } => Some(*hand),
            Aligning::Choosing(_) => None,
        }
    }

    /// The action done, while the second is awaited.
    #[cfg(test)]
    pub fn first(&self) -> Option<Said> {
        match self {
            Aligning::Half { first, .. } => Some(*first),
            _ => None,
        }
    }
}

/// What two actions come to.
fn paired(first: Said, second: Said, hand: Hand, lines: &dyn Fn(Alignments) -> Result<Vec<Draft>, FoldError>) -> Next {
    let Some(pair) = pair_of(first, second) else {
        // The engine's type refuses the pair: the second action starts over.
        return Next::Aligning(Aligning::Half { first: second, hand });
    };
    let refused = |why: FoldError| {
        Next::Aligning(Aligning::Refused { unfixed: Box::new(Unfixed { said: [first, second], why }), hand })
    };
    match lines(pair) {
        Err(why) => refused(why),
        Ok(found) => match found.as_slice() {
            [] => refused(FoldError::Unaligned(Unaligned::NoLine)),
            [one] => Next::Waits(*one),
            _ => Next::Aligning(Aligning::Choosing(Choice { lines: found, strong: 0, again: None })),
        },
    }
}

/// The lines of the aligned step at `step` of `plane`, which no longer
/// lands where it did after an edit of an earlier step, to choose again
/// (D112): on the packet before the step, the lines of the pair it stores,
/// so that only the landing changes. `None` if the step is no aligned line,
/// or its pair gives no line there.
pub fn again(plane: &Plane, step: usize) -> Option<Choice> {
    let LineSpec::Aligned { pair, lands } = *plane.program().steps.get(step)?.line() else { return None };
    let packet = plane.packet_after(step);
    if packet.step_count() != step {
        return None;
    }
    let lines = lines_of(packet, pair, Side::Stored(lands)).ok().filter(|lines| !lines.is_empty())?;
    let nearest = match plane.fold_failure() {
        Some(FoldFailure::Step { error: FoldError::Unaligned(Unaligned::NoneNear { nearest }), .. }) => Some(*nearest),
        _ => None,
    };
    let old = plane.program().steps.get(step)?;
    let images =
        lines.iter().map(|line| image_chosen_again(plane, step, &with_line(old.clone(), line.spec()))).collect();
    Some(Choice { lines, strong: 0, again: Some(Again { step, stored: lands, nearest, images }) })
}

/// What becomes of the next step when the aligned step at `step` takes the
/// line of `chosen`. The next step is the step's mirror image if it stores
/// the mirror image of the step's pair: "Mirror" made the two together, and
/// an edit of an earlier step left both stale. It is then made again as
/// the partner of `chosen` (`paper_fold::partner`), so both are chosen
/// again together, or kept with its own line where `chosen` has no partner.
pub fn image_chosen_again(plane: &Plane, step: usize, chosen: &Step) -> Image {
    let program = plane.program();
    let packet = plane.packet_after(step);
    let mirrored = |pair: Alignments| {
        let across = program.mirror.on_paper(&program.paper)?;
        pair.mapped(|PaperPoint(point)| PaperPoint(across.reflect(point)))
    };
    let is_image = match (chosen.line(), program.steps.get(step + 1).map(Step::line)) {
        (LineSpec::Aligned { pair, .. }, Some(LineSpec::Aligned { pair: next, .. })) => {
            mirrored(*pair).is_some_and(|image| image == *next)
        }
        _ => false,
    };
    if !is_image || packet.step_count() != step {
        return Image::Unrelated;
    }
    match paper_fold::partner(packet, &program.mirror, chosen) {
        Ok(partner) => Image::Made(partner),
        Err(none) => Image::Kept(none),
    }
}

#[cfg(test)]
mod tests {
    use paper_fold::{Paper, ViewFrom};

    use super::*;
    use crate::fold_stage::pick::Ticks;

    const W: f64 = 0.21;
    const H: f64 = 0.297;

    /// The sheet seen from above, a millimetre to the point.
    fn to_screen(at: DVec2) -> Option<Pos2> {
        Some(Pos2::new((at.x * 1000.0) as f32, (at.y * 1000.0) as f32))
    }

    fn on_packet(at: Pos2) -> Option<DVec2> {
        Some(DVec2::new(f64::from(at.x), f64::from(at.y)) / 1000.0)
    }

    fn screen(x: f64, y: f64) -> Pos2 {
        to_screen(DVec2::new(x, y)).expect("on the screen")
    }

    fn press(at: Pos2) -> PointerInput {
        PointerInput { pressed: Some(at), held: Some(at), ..PointerInput::default() }
    }

    fn hold(at: Pos2) -> PointerInput {
        PointerInput { held: Some(at), ..PointerInput::default() }
    }

    const LET_GO: PointerInput =
        PointerInput { pressed: None, held: None, released: true, cancelled: false, clicked: None };

    /// A click and a drag, frame by frame.
    fn act(aligning: Aligning, from: Pos2, to: Pos2, reach: &Reach<'_>, packet: &Packet) -> Next {
        let lines = |pair: Alignments| lines_of(packet, pair, Side::Smaller(reach.picks));
        let mut next = Next::Aligning(aligning);
        for input in [press(from), hold(to), LET_GO] {
            next = match next {
                Next::Aligning(aligning) => aligning.after(&input, reach, &lines),
                waits => return waits,
            };
        }
        next
    }

    /// A point on the fold and a line onto itself (O4): one line, square
    /// to the line through the point. A second click on another point
    /// starts over, since two points on the fold are no pair.
    #[test]
    fn a_point_and_a_line_clicked_give_the_line_through_the_point_square_to_it() {
        let packet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let picks = Picks::of(&packet, Ticks::Off, ViewFrom::Above);
        let reach =
            Reach { picks: &picks, to_screen: &to_screen, on_packet: &on_packet, within: 12.0, free_hand: false };
        let corner = screen(0.0, H);
        let Next::Aligning(half) = act(Aligning::default(), corner, corner, &reach, &packet) else { panic!("half") };
        assert!(matches!(half.first(), Some(Said::Through(_))), "{half:?}");
        let other_corner = screen(W, H);
        let Next::Aligning(again) = act(half.clone(), other_corner, other_corner, &reach, &packet) else {
            panic!("two points are no pair")
        };
        let Some(Said::Through(point)) = again.first() else { panic!("starts over: {again:?}") };
        assert!(point.point.0.distance(DVec2::new(W, H)) < 1e-9);
        let bottom = screen(W / 3.0, 0.0);
        let Next::Waits(Draft::Aligned { line, .. }) = act(half, bottom, bottom, &reach, &packet) else {
            panic!("one line waits")
        };
        assert!(line.signed_distance(DVec2::new(0.0, 0.0)).abs() < 1e-9, "through the left edge: {line:?}");
        assert!(line.dir().y.abs() > 0.999, "square to the bottom edge: {line:?}");
    }

    /// Two lines each onto itself are no pair, and a parallel O7 is refused
    /// with the engine's reason.
    #[test]
    fn a_point_dragged_onto_a_parallel_line_beside_a_line_onto_itself_is_refused() {
        let packet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let picks = Picks::of(&packet, Ticks::Off, ViewFrom::Above);
        let reach =
            Reach { picks: &picks, to_screen: &to_screen, on_packet: &on_packet, within: 12.0, free_hand: false };
        let left = screen(0.0, H / 3.0);
        let Next::Aligning(half) = act(Aligning::default(), left, left, &reach, &packet) else { panic!("half") };
        assert!(matches!(half.first(), Some(Said::Square(_))), "{half:?}");
        let (corner, right) = (screen(0.0, H), screen(W, H / 3.0));
        let Next::Aligning(Aligning::Refused { unfixed, .. }) = act(half, corner, right, &reach, &packet) else {
            panic!("refused")
        };
        assert_eq!(unfixed.why, FoldError::Unaligned(Unaligned::Parallel));
    }
}
