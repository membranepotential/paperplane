//! The fold program as the player sees it: a list of entries, edits of it,
//! and the way back.
//!
//! An **entry** is one row of the step list: a crease, a fold, or two folds
//! that are mirror images and stand side by side in the program. The player
//! makes, undoes, deletes and turns an entry as one thing (D18 "Mirrored
//! folds").

use std::ops::Range;

use paper_fold::{
    Direction, FoldProgram, HingeAngle, MirrorLine, NoPartner, Paper, Shape, ShapeError, Step, Symmetry, partner,
    shape, symmetry,
};
use paper_flight::{AeroParams, Balance, Environment, FlightModel};
use paper_geom::Angle;

use super::propose::halves_lie_on_each_other;
use crate::plane::{FlightReady, Plane};

/// What an entry of the step list makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Crease,
    Fold(Direction),
    /// Two folds that are mirror images. The direction is that of the first.
    Pair(Direction),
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
        let entry = match step {
            Step::Crease(_) => Entry { steps: at..at + 1, what: What::Crease },
            Step::Fold { direction, .. } if pairs.contains(&(at, at + 1)) => {
                Entry { steps: at..at + 2, what: What::Pair(*direction) }
            }
            Step::Fold { direction, .. } => Entry { steps: at..at + 1, what: What::Fold(*direction) },
        };
        at = entry.steps.end;
        entries.push(entry);
    }
    entries
}

/// The entry that holds the step at position `step`.
pub fn entry_of(entries: &[Entry], step: usize) -> Option<usize> {
    entries.iter().position(|entry| entry.steps.contains(&step))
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

/// How many programs the way back holds.
const LONGEST_HISTORY: usize = 200;

/// The programs before each edit, for undo, and those undone, for redo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct History {
    past: Vec<FoldProgram>,
    future: Vec<FoldProgram>,
    /// The drag whose first frame is already in `past`.
    dragging: Option<Drag>,
}

impl History {
    /// Remembers the program before an edit.
    pub fn record(&mut self, before: &FoldProgram) {
        self.past.push(before.clone());
        if self.past.len() > LONGEST_HISTORY {
            self.past.remove(0);
        }
        self.future.clear();
        self.dragging = None;
    }

    /// Remembers the program before the first frame of a drag.
    pub fn record_drag(&mut self, drag: Drag, before: &FoldProgram) {
        if self.dragging != Some(drag) {
            self.record(before);
            self.dragging = Some(drag);
        }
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

    /// The program before the last edit. `None` without one, as for a
    /// plane just opened.
    pub fn undo(&mut self, current: &FoldProgram) -> Option<FoldProgram> {
        let before = self.past.pop()?;
        self.future.push(current.clone());
        self.dragging = None;
        Some(before)
    }

    pub fn redo(&mut self, current: &FoldProgram) -> Option<FoldProgram> {
        let after = self.future.pop()?;
        self.past.push(current.clone());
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

/// What the screen derives from the program and shows in several places.
/// Finding it folds the program again, so it is kept until the program
/// changes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Insight {
    /// The program that `symmetry` and `entries` belong to.
    of: Option<FoldProgram>,
    /// The steps that `openings` belong to.
    openings_of: Option<(Paper, Vec<Step>, MirrorLine)>,
    /// `None` if the program does not fold.
    pub symmetry: Option<Symmetry>,
    /// The folds that are mirror images of each other, among the steps
    /// that fold.
    pairs: Vec<(usize, usize)>,
    pub entries: Vec<Entry>,
    pub openings: Vec<Opening>,
    /// The folds that stay shut, with the reason.
    pub shut: Vec<Shut>,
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
        if self.of.as_ref() != Some(program) {
            self.symmetry = symmetry(program).ok();
            self.pairs = match &self.symmetry {
                Some(symmetry) => symmetry.pairs.clone(),
                // In a program with a step that does not fold, the steps
                // before it keep their pairs, so their rows stay as they were.
                None => {
                    let mut folding = program.clone();
                    folding.truncate_steps(plane.folded_steps());
                    symmetry(&folding).map(|symmetry| symmetry.pairs).unwrap_or_default()
                }
            };
            self.entries = entries(&program.steps, &self.pairs);
            self.of = Some(program.clone());
        }
        let key = (program.paper, program.steps.clone(), program.mirror);
        if self.openings_of.as_ref() != Some(&key) {
            (self.openings, self.shut) = openings(plane, &self.pairs);
            self.openings_of = Some(key);
            self.version += 1;
        }
    }

    /// A number that changes when the steps, the paper or the mirror line
    /// of the program change, and not when only its shape does.
    pub fn version(&self) -> u64 {
        self.version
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
        if !matches!(step, Step::Fold { .. }) || pairs.iter().any(|&(_, later)| later == at) {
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
        let (valley, pair) = (What::Fold(Direction::Valley), What::Pair(Direction::Valley));
        assert_eq!(rows, [(0..1, What::Crease), (1..3, pair), (3..5, pair), (5..6, valley), (6..8, pair)]);
        assert_eq!(entry_of(&insight.entries, 4), Some(2));
        let wings = Opening { steps: vec![6, 7], role: Role::Wings };
        assert!(insight.openings.contains(&wings), "{:?}", insight.openings);
        assert!(insight.openings.iter().all(|opening| opening.steps != [1, 2]), "the corner folds are held shut");
    }

    #[test]
    fn undo_goes_back_one_edit_and_a_drag_is_one_edit() {
        let (plane, _) = dart();
        let start = plane.program().clone();
        let mut history = History::default();
        let mut program = start.clone();
        for degrees in [80.0, 70.0, 60.0] {
            history.record_drag(Drag::Hinge(6), &program);
            program.shape.hinges[0].angle = Angle::from_degrees(degrees);
        }
        history.settle();
        let dragged = program.clone();
        history.record(&program);
        program.truncate_steps(6);

        program = history.undo(&program).expect("the deletion is undone");
        assert_eq!(program, dragged);
        program = history.undo(&program).expect("the whole drag is undone");
        assert_eq!(program, start);
        assert!(!history.can_undo() && history.can_redo());
        assert_eq!(history.undo(&program), None, "a plane just opened has no edit to take back");
        program = history.redo(&program).expect("the drag again");
        assert_eq!(program, dragged);
    }
}
