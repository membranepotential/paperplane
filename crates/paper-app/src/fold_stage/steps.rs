//! The fold program as the player sees it: a list of entries, edits of it,
//! and the way back.
//!
//! An **entry** is one row of the step list: a crease, a fold, or two folds
//! that are mirror images and stand side by side in the program. The player
//! makes, undoes, deletes and turns an entry as one thing (D18 "Mirrored
//! folds").

use std::collections::BTreeSet;
use std::ops::Range;

use paper_flight::{AeroParams, Balance, Environment, FlightModel};
use paper_fold::{
    Asymmetry, Bend, Direction, FoldFailure, FoldProgram, HingeAngle, MirrorLine, NoPartner, Paper, ReverseWay, Shape,
    ShapeError, Step, Symmetry, ViewFrom, partner, shape, symmetry,
};
use paper_geom::{Angle, DVec2};

use super::Way;
use super::orient::{Folded, toward_the_thick_end};
use super::propose::halves_lie_on_each_other;
use super::reopen::{self, Opener};
use super::settle::Renumbering;
use crate::plane::{FlightReady, Plane};

/// A fold direction as the player sees it from one side of the packet.
///
/// The program stores the direction of a fold as seen from above the
/// packet (D27 "Turning the paper over"). From below a valley fold is a
/// mountain fold. [`Seen::from_stored`] and [`Seen::stored`] are the one
/// rule between the two; everything the player reads or chooses goes
/// through them: the kind buttons, the step list, the button that turns a
/// fold and the crease pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen(Direction);

impl Seen {
    pub const VALLEY: Seen = Seen(Direction::Valley);
    pub const MOUNTAIN: Seen = Seen(Direction::Mountain);

    /// How the stored direction `stored` reads from `side`.
    pub fn from_stored(stored: Direction, side: ViewFrom) -> Seen {
        Seen(match side {
            ViewFrom::Above => stored,
            ViewFrom::Below => other_way(stored),
        })
    }

    /// The direction to store for a fold seen this way from `side`.
    pub fn stored(self, side: ViewFrom) -> Direction {
        Seen::from_stored(self.0, side).0
    }

    /// The direction as the player sees it.
    pub fn direction(self) -> Direction {
        self.0
    }

    /// The other way, as seen from the same side.
    pub fn turned(self) -> Seen {
        Seen(other_way(self.0))
    }
}

/// Valley for mountain.
pub fn other_way(direction: Direction) -> Direction {
    match direction {
        Direction::Valley => Direction::Mountain,
        Direction::Mountain => Direction::Valley,
    }
}

/// What one step of an entry makes, with the direction as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    Fold(Direction),
    Tuck(Direction),
    Reverse(ReverseWay),
}

impl Made {
    /// What a step that moves paper makes; `None` for a crease.
    pub fn of(step: &Step) -> Option<Made> {
        match step {
            Step::Crease(_) => None,
            Step::Fold { direction, .. } => Some(Made::Fold(*direction)),
            Step::Tuck { direction, .. } => Some(Made::Tuck(*direction)),
            Step::Reverse { way, .. } => Some(Made::Reverse(*way)),
        }
    }
}

/// What an entry of the step list makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Crease,
    One(Made),
    /// Two steps that are mirror images, as the first makes it.
    Pair(Made),
}

/// One row of the step list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The positions of its steps in the program: one, or two for a pair.
    pub steps: Range<usize>,
    pub what: What,
}

/// The rows of the step list. `pairs` are the folds that are mirror images
/// of each other; two of them that follow each other make one row.
pub fn entries(steps: &[Step], pairs: &[(usize, usize)]) -> Vec<Entry> {
    let mut entries = Vec::with_capacity(steps.len());
    let mut at = 0;
    while let Some(step) = steps.get(at) {
        let entry = match Made::of(step) {
            None => Entry { steps: at..at + 1, what: What::Crease },
            Some(made) if pairs.contains(&(at, at + 1)) => Entry { steps: at..at + 2, what: What::Pair(made) },
            Some(made) => Entry { steps: at..at + 1, what: What::One(made) },
        };
        at = entry.steps.end;
        entries.push(entry);
    }
    entries
}

/// The symmetry of the steps of `plane` that fold, without its shape: in a
/// program with a step that does not fold, the steps before it keep their
/// pairs, so their rows stay as they were.
fn unshaped_symmetry(plane: &Plane) -> Option<Symmetry> {
    let mut folding = FoldProgram { shape: Shape::default(), ..plane.program().clone() };
    folding.truncate_steps(plane.folded_steps());
    symmetry(&folding).ok()
}

/// The rows of the step list of `plane`, worked out afresh: what
/// [`Insight::refresh`] keeps in `entries`, without the rest of its work.
pub fn rows(plane: &Plane) -> Vec<Entry> {
    let pairs = unshaped_symmetry(plane).map(|symmetry| symmetry.pairs).unwrap_or_default();
    entries(&plane.program().steps, &pairs)
}

/// The entry that holds the step at position `step`.
pub fn entry_of(entries: &[Entry], step: usize) -> Option<usize> {
    entries.iter().position(|entry| entry.steps.contains(&step))
}

/// The number of steps shown after one step of the walk from `shown` steps
/// the `way` given: a whole entry, so that the two folds of a mirrored pair
/// are one press of an arrow key or of "Next" (D18 "Walking", request 159).
/// Not more than `folded`, the steps that fold.
pub fn walked(entries: &[Entry], shown: usize, way: Way, folded: usize) -> usize {
    let entry = |step: usize| entry_of(entries, step).map(|at| &entries[at].steps);
    let to = match way {
        Way::Back => shown.checked_sub(1).map_or(0, |last| entry(last).map_or(last, |steps| steps.start)),
        Way::Forward => entry(shown).map_or(shown + 1, |steps| steps.end),
    };
    to.min(folded)
}

/// An edit that goes on over several frames, such as a slider being
/// dragged. It is undone as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drag {
    /// The hinge of the fold at this step.
    Hinge(usize),
    /// The bend at this position.
    Bend(usize),
}

/// The pairs of folds whose two sides the Shape step shapes apart ("Both
/// sides alike" off), named by the steps of both their folds.
///
/// It names folds by their steps, as the hinges of the shape do, so it
/// goes where they go: an edit of the steps moves it with
/// [`Apart::renumbered`], and the history keeps it with the program it
/// belongs to ([`Snapshot`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Apart(BTreeSet<usize>);

impl Apart {
    /// True if the pair of these folds is shaped apart.
    pub fn holds(&self, steps: &[usize]) -> bool {
        steps.iter().any(|step| self.0.contains(step))
    }

    /// The same with the pair of `steps` shaped apart or alike.
    pub fn with(&self, steps: &[usize], apart: bool) -> Apart {
        let mut changed = self.clone();
        for step in steps {
            if apart {
                changed.0.insert(*step);
            } else {
                changed.0.remove(step);
            }
        }
        changed
    }

    /// The same after an edit of the steps: each fold where its paper went,
    /// a fold whose paper is gone left out.
    pub fn renumbered(&self, renumbering: &Renumbering) -> Apart {
        Apart(self.0.iter().filter_map(|&step| renumbering.step(step)).collect())
    }
}

/// What the player edits, as the history keeps it: the program, and the
/// state of the screen that names its steps.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub program: FoldProgram,
    pub apart: Apart,
}

/// How many snapshots the way back holds.
const LONGEST_HISTORY: usize = 200;

/// The snapshots before each edit, for undo, and those undone, for redo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct History {
    past: Vec<Snapshot>,
    future: Vec<Snapshot>,
    /// The drag whose first frame is already in `past`.
    dragging: Option<Dragging>,
}

/// A drag under way, and the redo list its first frame cleared: Escape
/// gives it back, so a cancelled drag leaves the history as it was before
/// the press (D128).
#[derive(Debug, Clone, PartialEq)]
struct Dragging {
    drag: Drag,
    future: Vec<Snapshot>,
}

impl History {
    /// Remembers the state before an edit.
    pub fn record(&mut self, before: Snapshot) {
        self.past.push(before);
        if self.past.len() > LONGEST_HISTORY {
            self.past.remove(0);
        }
        self.future.clear();
        self.dragging = None;
    }

    /// Remembers the state before the first frame of a drag.
    pub fn record_drag(&mut self, drag: Drag, before: Snapshot) {
        if self.dragging.as_ref().map(|dragging| &dragging.drag) != Some(&drag) {
            let future = std::mem::take(&mut self.future);
            self.record(before);
            self.dragging = Some(Dragging { drag, future });
        }
    }

    /// Takes back the drag under way as if it had not been made: the state
    /// before its first frame, which leaves the history, and the redo list
    /// as it was before. `None` while no drag has changed anything.
    pub fn take_back_drag(&mut self) -> Option<Snapshot> {
        self.future = self.dragging.take()?.future;
        self.past.pop()
    }

    /// The drag is over: the next one is an edit of its own.
    pub fn settle(&mut self) {
        self.dragging = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// The state before the last edit. `None` without one, as for a plane
    /// just opened.
    pub fn undo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let before = self.past.pop()?;
        self.future.push(current);
        self.dragging = None;
        Some(before)
    }

    pub fn redo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let after = self.future.pop()?;
        self.past.push(current);
        self.dragging = None;
        Some(after)
    }
}

/// What a fold that opens is on the plane, where that is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The first pair folded while the halves of the plane lay on each other.
    Wings,
    /// The fold along the mirror line.
    Keel,
    Other,
}

/// A fold, or a pair of folds, that the Shape step can open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    /// The steps of the folds: one, or the two of a pair.
    pub steps: Vec<usize>,
    pub role: Role,
}

/// A fold, or a pair of folds, that cannot open: the engine's reason is
/// `ShapeError::Locked` or `ShapeError::LaidFlat`.
#[derive(Debug, Clone, PartialEq)]
pub struct Shut {
    pub steps: Vec<usize>,
    pub why: ShapeError,
}

/// Why a fold has no slider, in the player's terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// A later fold holds it shut, or laid it flat again.
    Later,
    /// It is a reverse fold: its tip is caught between the layers or
    /// around them, and never opens (D45).
    Reverse(ReverseWay),
    /// The reverse fold at this step holds it shut: it is the fold that the
    /// reverse fold turned the tip of.
    ByReverse(usize),
}

impl Shut {
    /// Why the fold has no slider, from the steps of its program.
    pub fn held(&self, steps: &[Step]) -> Held {
        let first = self.steps.first().and_then(|&step| steps.get(step));
        match (first, &self.why) {
            (Some(Step::Reverse { way, .. }), _) => Held::Reverse(*way),
            (_, ShapeError::Locked { by: Some(by), .. }) if matches!(steps.get(*by), Some(Step::Reverse { .. })) => {
                Held::ByReverse(*by)
            }
            _ => Held::Later,
        }
    }
}

/// The bends of a program as the mirror line pairs them.
#[derive(Debug, Clone, Default, PartialEq)]
struct BendSymmetry {
    pairs: Vec<(usize, usize)>,
    /// The first bend without a partner.
    lone: Option<usize>,
}

/// What the steps of a program are: everything but its shape.
type Steps = (Paper, Vec<Step>, MirrorLine);

/// What the screen derives from the program and shows in several places.
/// Finding it folds the program again, so each part is kept until what it
/// depends on changes. Most of it depends on the steps alone; a slider of
/// the Shape step changes only the shape, and its frame folds nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Insight {
    /// The steps that `pairs`, `lone`, `entries`, `openings`, `shut` and
    /// `thick` belong to.
    steps_of: Option<Steps>,
    /// The steps and bends that `bend_symmetry` belongs to.
    bends_of: Option<(Steps, Vec<Bend>)>,
    /// The program that `symmetry` belongs to.
    of: Option<FoldProgram>,
    /// `None` if the program does not fold.
    pub symmetry: Option<Symmetry>,
    /// The folds that are mirror images of each other, among the steps
    /// that fold.
    pairs: Vec<(usize, usize)>,
    /// The first fold that has no partner and is not its own mirror image.
    lone: Option<usize>,
    /// `None` if the program does not fold.
    bend_symmetry: Option<BendSymmetry>,
    pub entries: Vec<Entry>,
    pub openings: Vec<Opening>,
    /// The folds that stay shut, with the reason.
    pub shut: Vec<Shut>,
    /// What the step that stops the plane opens, if it opens a tip
    /// ([`reopen::opener`]): finding it folds the step's mirror image.
    stopper: Option<Opener>,
    /// [`toward_the_thick_end`] of the finished packet.
    thick: DVec2,
    /// Counts the changes of the steps, the paper and the mirror line.
    version: u64,
    /// The program that `balance` belongs to.
    balance_of: Option<FoldProgram>,
    /// How the shaped plane balances in still air. `None` if it cannot be
    /// shaped or does not fly.
    pub balance: Option<Balance>,
}

impl Insight {
    /// Brings everything up to date with the plane's program.
    pub fn refresh(&mut self, plane: &Plane) {
        let program = plane.program();
        if self.of.as_ref() == Some(program) {
            return;
        }
        let folds = plane.fold_failure().is_none();
        let steps: Steps = (program.paper, program.steps.clone(), program.mirror);
        if self.steps_of.as_ref() != Some(&steps) {
            let unshaped = unshaped_symmetry(plane);
            self.pairs = unshaped.as_ref().map(|symmetry| symmetry.pairs.clone()).unwrap_or_default();
            self.lone = unshaped.and_then(|symmetry| match symmetry.broken {
                Some(Asymmetry::Step { step }) => Some(step),
                _ => None,
            });
            self.entries = entries(&program.steps, &self.pairs);
            (self.openings, self.shut) = openings(plane, &self.pairs);
            self.stopper = match plane.fold_failure() {
                Some(FoldFailure::Step { step, .. }) => reopen::opener(plane, *step),
                _ => None,
            };
            self.thick = toward_the_thick_end(plane.packet());
            self.steps_of = Some(steps.clone());
            self.version += 1;
        }
        let bent = (steps, program.shape.bends.clone());
        if self.bends_of.as_ref() != Some(&bent) {
            self.bend_symmetry = if !folds {
                None
            } else if program.shape.bends.is_empty() {
                Some(BendSymmetry::default())
            } else {
                let without_hinges = Shape { hinges: Vec::new(), ..program.shape.clone() };
                symmetry(&FoldProgram { shape: without_hinges, ..program.clone() }).ok().map(|symmetry| {
                    let lone = match symmetry.broken {
                        Some(Asymmetry::Bend { bend }) => Some(bend),
                        _ => None,
                    };
                    BendSymmetry { pairs: symmetry.bend_pairs, lone }
                })
            };
            self.bends_of = Some(bent);
        }
        // In the order of `paper_fold::symmetry`: a fold, the hinges, a bend.
        self.symmetry = self.bend_symmetry.clone().map(|bends| {
            let broken = self
                .lone
                .map(|step| Asymmetry::Step { step })
                .or_else(|| uneven_hinges(&self.pairs, &program.shape.hinges))
                .or(bends.lone.map(|bend| Asymmetry::Bend { bend }));
            Symmetry { pairs: self.pairs.clone(), bend_pairs: bends.pairs, broken }
        });
        self.of = Some(program.clone());
    }

    /// A number that changes when the steps, the paper or the mirror line
    /// of the program change, and not when only its shape does.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The finished packet of the plane, with what the orientation needs of
    /// it, kept with the steps.
    pub fn folded<'a>(&self, plane: &'a Plane) -> Folded<'a> {
        let program = plane.program();
        let current =
            self.steps_of.as_ref().is_some_and(|(paper, steps, _)| *paper == program.paper && *steps == program.steps);
        if current { Folded { packet: plane.packet(), thick: self.thick } } else { Folded::of(plane.packet()) }
    }

    /// What the step that stops the plane opens, if it opens a tip.
    pub fn stopper(&self) -> Option<Opener> {
        self.stopper
    }

    /// The first fold of the plane that has no partner and is not its own
    /// mirror image, among the steps that fold.
    pub fn lone_fold(&self) -> Option<usize> {
        self.lone
    }

    /// Brings the balance up to date with the plane's shape. It costs a few
    /// hundred evaluations of the force model, so the screen asks for it
    /// when the player has let go of a slider, not while it moves.
    pub fn refresh_balance(&mut self, plane: &Plane) {
        let program = plane.program();
        if self.balance_of.as_ref() == Some(program) {
            return;
        }
        let model = plane.flight_ready().ok().map(FlightReady::geometry).and_then(|plane| FlightModel::new(plane).ok());
        self.balance = model.map(|model| model.handling(&Environment::default(), &AeroParams::default()).balance);
        self.balance_of = Some(program.clone());
    }

    /// True if the balance belongs to the shape the plane has now.
    pub fn balance_is_current(&self, plane: &Plane) -> bool {
        self.balance_of.as_ref() == Some(plane.program())
    }

    /// The pair of the bend at `bend`, if it has one: the earlier first.
    pub fn bend_pair(&self, bend: usize) -> Option<(usize, usize)> {
        let pairs = self.symmetry.as_ref().map_or(&[][..], |symmetry| &symmetry.bend_pairs);
        pairs.iter().copied().find(|&(a, b)| a == bend || b == bend)
    }
}

/// Two angles of a shape count as equal up to this, in radians: the
/// tolerance of `paper_fold::symmetry`.
const SAME_ANGLE: f64 = 1e-9;

/// The first pair of folds that the hinges open to different angles, or
/// only one of them: the rule of `paper_fold::symmetry` (D19 "A program is
/// symmetric"), which needs only the pairs. The screen applies it itself so
/// that a slider frame does not fold the program again; a test holds the
/// two to the same answers.
fn uneven_hinges(pairs: &[(usize, usize)], hinges: &[HingeAngle]) -> Option<Asymmetry> {
    let angle_of = |step: usize| hinges.iter().find(|hinge| hinge.step == step).map(|hinge| hinge.angle.radians());
    let same = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() < SAME_ANGLE,
        (None, None) => true,
        _ => false,
    };
    let uneven = pairs.iter().find(|&&(step, partner)| !same(angle_of(step), angle_of(partner)));
    uneven.map(|&(step, partner)| Asymmetry::Hinges { step, partner })
}

/// The angle at which a fold is tried to find out whether it opens.
const TRIAL_ANGLE: Angle = Angle::from_degrees(90.0);

/// The folds that can open and those that stay shut, pairs together, in
/// the order of their steps.
fn openings(plane: &Plane, pairs: &[(usize, usize)]) -> (Vec<Opening>, Vec<Shut>) {
    let program = plane.program();
    if plane.fold_failure().is_some() {
        return (Vec::new(), Vec::new());
    }
    let packet = plane.packet();
    // Why the folds do not open, if they do not.
    let shut = |steps: &[usize]| {
        let hinges = steps.iter().map(|&step| HingeAngle { step, angle: TRIAL_ANGLE }).collect();
        let tried = shape(packet, &Shape { hinges, bends: Vec::new(), orientation: program.shape.orientation });
        // A fold that runs into other paper at the trial angle still opens
        // by a smaller angle.
        tried.err().filter(|error| !matches!(error, ShapeError::Collides { .. }))
    };
    let is_open = |step: usize| program.shape.hinges.iter().any(|hinge| hinge.step == step);
    let mut wings_named = false;
    let mut found = Vec::new();
    let mut stay = Vec::new();
    for (at, step) in program.steps.iter().enumerate() {
        if !step.is_fold() || pairs.iter().any(|&(_, later)| later == at) {
            continue;
        }
        let pair = pairs.iter().find(|&&(earlier, _)| earlier == at);
        let steps: Vec<usize> = pair.map_or_else(|| vec![at], |&(a, b)| vec![a, b]);
        if !steps.iter().any(|&step| is_open(step))
            && let Some(why) = shut(&steps)
        {
            if matches!(why, ShapeError::Locked { .. } | ShapeError::LaidFlat { .. }) {
                stay.push(Shut { steps, why });
            }
            continue;
        }
        let before = plane.packet_after(at);
        let role = if pair.is_some() && !wings_named && halves_lie_on_each_other(before, &program.mirror) {
            wings_named = true;
            Role::Wings
        } else if pair.is_none() && matches!(partner(before, &program.mirror, step), Err(NoPartner::OnMirrorLine)) {
            Role::Keel
        } else {
            Role::Other
        };
        found.push(Opening { steps, role });
    }
    (found, stay)
}

#[cfg(test)]
mod tests {
    use paper_fold::Preset;

    use super::*;
    use crate::plane::Origin;

    fn dart() -> (Plane, Insight) {
        let plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        let mut insight = Insight::default();
        insight.refresh(&plane);
        (plane, insight)
    }

    #[test]
    fn the_dart_has_five_entries_and_its_wings_and_keel_open() {
        let (_, insight) = dart();
        let rows: Vec<(Range<usize>, What)> =
            insight.entries.iter().map(|entry| (entry.steps.clone(), entry.what)).collect();
        let (valley, pair) = (What::One(Made::Fold(Direction::Valley)), What::Pair(Made::Fold(Direction::Valley)));
        assert_eq!(rows, [(0..1, What::Crease), (1..3, pair), (3..5, pair), (5..6, valley), (6..8, pair)]);
        assert_eq!(entry_of(&insight.entries, 4), Some(2));
        let wings = Opening { steps: vec![6, 7], role: Role::Wings };
        assert!(insight.openings.contains(&wings), "{:?}", insight.openings);
        assert!(insight.openings.iter().all(|opening| opening.steps != [1, 2]), "the corner folds are held shut");
    }

    /// The screen judges the hinges itself and keeps the rest of the answer
    /// with the steps; it says what `paper_fold::symmetry` says.
    #[test]
    fn the_symmetry_of_the_screen_is_the_engines() {
        for preset in Preset::ALL {
            let mut plane = Plane::new(Origin::Preset(preset));
            let mut insight = Insight::default();
            let mut shapes = vec![plane.program().shape.clone()];
            let mut uneven = plane.program().shape.clone();
            if let Some(hinge) = uneven.hinges.first_mut() {
                hinge.angle = Angle::from_degrees(hinge.angle.degrees() - 10.0);
            }
            shapes.push(uneven);
            let mut one_bend = plane.program().shape.clone();
            one_bend.bends.truncate(1);
            shapes.push(one_bend);
            shapes.push(Shape { hinges: Vec::new(), bends: Vec::new(), ..plane.program().shape.clone() });
            for shaped in shapes {
                plane.set_program(FoldProgram { shape: shaped, ..plane.program().clone() });
                insight.refresh(&plane);
                assert_eq!(insight.symmetry, symmetry(plane.program()).ok(), "{preset:?}: {:?}", plane.program().shape);
            }
        }
    }

    #[test]
    fn a_stored_direction_reads_the_other_way_from_below() {
        assert_eq!(Seen::from_stored(Direction::Mountain, ViewFrom::Above), Seen::MOUNTAIN);
        assert_eq!(Seen::from_stored(Direction::Mountain, ViewFrom::Below), Seen::VALLEY);
        for side in [ViewFrom::Above, ViewFrom::Below] {
            for seen in [Seen::VALLEY, Seen::MOUNTAIN] {
                assert_eq!(Seen::from_stored(seen.stored(side), side), seen, "the one rule both ways");
            }
        }
    }

    #[test]
    fn undo_goes_back_one_edit_and_a_drag_is_one_edit() {
        let (plane, _) = dart();
        let start = Snapshot { program: plane.program().clone(), apart: Apart::default() };
        let mut history = History::default();
        let mut now = start.clone();
        for degrees in [80.0, 70.0, 60.0] {
            history.record_drag(Drag::Hinge(6), now.clone());
            now.program.shape.hinges[0].angle = Angle::from_degrees(degrees);
        }
        history.settle();
        let dragged = now.clone();
        history.record(now.clone());
        now.program.truncate_steps(6);
        now.apart = now.apart.with(&[6, 7], true);

        now = history.undo(now).expect("the deletion is undone");
        assert_eq!(now, dragged);
        now = history.undo(now).expect("the whole drag is undone");
        assert_eq!(now, start);
        assert!(!history.can_undo() && history.can_redo());
        assert_eq!(history.undo(now.clone()), None, "a plane just opened has no edit to take back");
        now = history.redo(now).expect("the drag again");
        assert_eq!(now, dragged);
    }
}
