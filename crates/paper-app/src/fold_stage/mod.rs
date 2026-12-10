//! The fold screen: the Fold step (flat view) and the Shape step (shaped
//! view) of D18.
//!
//! # Entry points
//!
//! ```text
//! pub const TOP_BAR_BUTTONS: usize
//! pub fn show(
//!     ui: &mut egui::Ui,
//!     frame: &ScreenFrame<'_, FoldTab>,
//!     view: FoldView,
//!     state: &mut FoldState,
//!     plane: &mut Plane,
//! ) -> ScreenOutput
//! impl FoldState {
//!     pub fn plane_replaced(&mut self)
//!     pub fn start_at_the_sheet(&mut self)
//! }
//! ```
//!
//! The shell calls [`show`] once per frame while the Fold or the Shape step
//! is open. The contract is described in the README, section "Screens", and
//! in [`crate::screen`]. In short, this screen reads and changes the plane
//! only through [`Plane::program`] and [`Plane::set_program`], keeps its own
//! state in [`FoldState`], fills the areas of the layout with `ui::widgets`,
//! and returns what the 3D view shows.
//!
//! # How it is built
//!
//! The decisions are pure functions, the egui code around them is thin:
//!
//! - `pick`: what the pointer can take hold of on a packet.
//! - `gesture`: from pointer input to a fold line the player chose.
//! - `propose`: from that line to the steps the engine accepts, with the
//!   mirrored partner and the choice of flaps, or to the refusal.
//! - `steps`: the program as a list of entries, its edits, undo and redo.
//! - `bench`: where the flat packet lies in the world.
//! - `folding` draws the Fold step, `shaping` the Shape step, `panels` the
//!   lists and drawings both share.
//!
//! What the player is in the middle of is one value, `Action`. Everything
//! shown is derived from it, the plane and the pointer in each frame.
//!
//! Text lives in [`text`].

mod bench;
mod folding;
mod gesture;
mod panels;
// The gallery shows the crease pattern of a plane with the same drawing.
pub(crate) use panels::{Emphasis, paint_crease_pattern};
mod pick;
mod propose;
mod shaping;
mod steps;
#[cfg(test)]
mod tests;
pub mod text;

use std::collections::BTreeSet;
use std::ops::Range;

use egui::{Key, Modifiers, Ui};
use paper_fold::{Bend, FoldProgram, MirrorLine, ShapeError, Step as FoldStep};
use paper_geom::Line2;

use self::gesture::Gesture;
pub use self::propose::Kind;
use self::propose::{Draft, FlapPick};
use self::steps::{History, Insight};
use crate::plane::Plane;
use crate::screen::{ScreenFrame, ScreenOutput};
use crate::state::FoldView;
use crate::ui::registry::TestId;
use crate::ui::widgets::{self, Answer, Icon, Tab};

/// How many buttons this screen puts into the top bar: undo and redo.
pub const TOP_BAR_BUTTONS: usize = 2;

/// How much room the camera leaves around the paper: 1 fits it exactly.
const ROOM: f64 = 1.2;

/// How far the Fold step shows the program: the finished packet, or the
/// paper after its first steps, for walking through a fold sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Progress {
    /// After every step that folds, also after steps added later.
    #[default]
    Finished,
    /// After the first `n` steps; `0` is the unfolded sheet.
    After(usize),
}

impl Progress {
    /// The number of steps shown, out of the `folded` steps that fold.
    pub fn steps(self, folded: usize) -> usize {
        match self {
            Progress::Finished => folded,
            Progress::After(n) => n.min(folded),
        }
    }

    fn at(steps: usize, folded: usize) -> Progress {
        if steps >= folded { Progress::Finished } else { Progress::After(steps) }
    }
}

/// The tabs of the pull-up sheet on a phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FoldTab {
    #[default]
    Steps,
    Pattern,
    Balance,
}

impl Tab for FoldTab {
    const ALL: &'static [FoldTab] = &[FoldTab::Steps, FoldTab::Pattern, FoldTab::Balance];

    fn label(self) -> &'static str {
        text::tab(self)
    }

    fn test_id(self) -> TestId {
        TestId::new(match self {
            FoldTab::Steps => "tab-steps",
            FoldTab::Pattern => "tab-pattern",
            FoldTab::Balance => "tab-balance",
        })
    }
}

/// The four ways to choose a fold line (D18 "Folding by hand").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FoldTool {
    #[default]
    PointToPoint,
    EdgeToEdge,
    TwoPoints,
    Free,
}

impl FoldTool {
    pub const ALL: [FoldTool; 4] = [FoldTool::PointToPoint, FoldTool::EdgeToEdge, FoldTool::TwoPoints, FoldTool::Free];

    fn test_id(self) -> TestId {
        TestId::new(match self {
            FoldTool::PointToPoint => "tool-point-to-point",
            FoldTool::EdgeToEdge => "tool-edge-to-edge",
            FoldTool::TwoPoints => "tool-two-points",
            FoldTool::Free => "tool-free",
        })
    }
}

/// A list the tool row opens on a phone, where the tools do not fit side by
/// side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    Tool,
    Kind,
}

/// The paper turning from the packet after `from` steps to the one after
/// `to` steps: the fold just made, or a step of the walk through the list.
/// It changes only what is drawn; the program is already as it will be.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turning {
    from: usize,
    to: usize,
    /// Seconds since it began.
    elapsed: f64,
}

/// What the player is in the middle of.
#[derive(Debug, Clone, PartialEq)]
enum Action {
    /// Fold step: choosing a fold line. At rest this is `Gesture::Idle`.
    Line(Gesture),
    /// Fold step: a fold made at an earlier step waits for the answer
    /// whether the steps after the first `keep` may go. `draft` and `flaps`
    /// are the line it came from, which shows again if the answer is no.
    Confirming { steps: Vec<FoldStep>, keep: usize, draft: Draft, flaps: FlapPick },
    /// Fold step: the paper turns.
    Turning(Turning),
    /// Fold step on a phone: a list of the tool row is open.
    Choosing(Menu),
    /// Shape step: choosing the line of a bend, on the packet laid flat.
    Bending(Gesture),
}

impl Default for Action {
    fn default() -> Self {
        Action::Line(Gesture::Idle)
    }
}

impl Action {
    /// The action as it goes on in `view`: what belongs to the other step
    /// ends when the player leaves it.
    fn in_view(self, view: FoldView) -> Action {
        match (view, &self) {
            (FoldView::Flat, Action::Bending(_)) => Action::default(),
            (FoldView::Shaped, Action::Bending(_)) | (FoldView::Flat, _) => self,
            (FoldView::Shaped, _) => Action::default(),
        }
    }
}

/// The length of the free line that stands for the nearest line the engine
/// offers, in metres. Only its direction matters.
const NEAREST_LINE: f64 = 0.1;

/// What the player asked for in a frame, through a control or a key.
#[derive(Debug, Clone, PartialEq)]
enum Command {
    /// Show the paper after this many steps.
    Show(usize),
    /// Show the paper one step earlier or later.
    Walk(Way),
    Tool(FoldTool),
    Kind(Kind),
    Mirror(bool),
    /// Open a list of the narrow tool row, or close the open one.
    Menu(Option<Menu>),
    /// Make these steps after the first `keep` steps.
    Fold {
        steps: Vec<FoldStep>,
        keep: usize,
    },
    /// The other side of the line shown moves.
    Flip,
    /// The line shown moves this many flaps.
    Flaps(usize),
    /// Move the refused line onto this one, which the engine offers.
    Nearest(Line2),
    Cancel,
    /// The answer to whether later steps may go.
    Answer(Answer),
    /// Take these steps out of the program.
    Delete(Range<usize>),
    /// Make the folds of these steps the other way.
    Turn(Range<usize>),
    MirrorLine(MirrorLine),
    /// Open the folds of these steps to this angle.
    Hinge {
        steps: Vec<usize>,
        degrees: f64,
    },
    /// Shape the two folds of a pair apart, or together again.
    Apart {
        steps: Vec<usize>,
        apart: bool,
    },
    /// Bend these bends to this signed angle.
    BendAngle {
        bends: Vec<usize>,
        degrees: f64,
    },
    BendRemove(Vec<usize>),
    /// Lay the plane flat to draw a bend line.
    BendStart,
    Bend(Vec<Bend>),
}

/// A control of the Shape step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShapeControl {
    /// The slider of the fold at this step, or of its pair.
    Hinge(usize),
    /// The slider of the bend at this position, or of its pair.
    Bend(usize),
}

/// A change of the shape that the engine refused. The control keeps its
/// last value that works, and says why it goes no further.
#[derive(Debug, Clone, PartialEq)]
struct ShapeRefusal {
    control: ShapeControl,
    error: ShapeError,
}

/// What the fold screen keeps between frames and between visits.
#[derive(Debug, Clone)]
pub struct FoldState {
    /// The open tab of the pull-up sheet.
    pub tab: FoldTab,
    pub tool: FoldTool,
    /// What a fold line makes: a valley fold, a mountain fold or a crease.
    pub kind: Kind,
    /// "Mirror": a fold is made together with its mirror image across the
    /// mirror line (D19).
    pub mirror: bool,
    /// How far the Fold step shows the program.
    pub progress: Progress,
    action: Action,
    history: History,
    insight: Insight,
    /// The pairs of folds whose two sides the player shapes apart, named by
    /// the earlier step.
    apart: BTreeSet<usize>,
    refused: Option<ShapeRefusal>,
}

impl Default for FoldState {
    fn default() -> Self {
        FoldState {
            tab: FoldTab::default(),
            tool: FoldTool::default(),
            kind: Kind::default(),
            mirror: true,
            progress: Progress::Finished,
            action: Action::default(),
            history: History::default(),
            insight: Insight::default(),
            apart: BTreeSet::new(),
            refused: None,
        }
    }
}

impl FoldState {
    /// The gallery opened another plane: the walk through the steps starts
    /// over, and there is nothing to undo. The chosen tool, kind and tab
    /// stay.
    pub fn plane_replaced(&mut self) {
        *self =
            FoldState { tab: self.tab, tool: self.tool, kind: self.kind, mirror: self.mirror, ..FoldState::default() };
    }

    /// Shows the unfolded sheet of the plane, as the start of a walk
    /// through its steps: for a plane opened to be folded step by step.
    /// Call it after [`FoldState::plane_replaced`].
    pub fn start_at_the_sheet(&mut self) {
        self.progress = Progress::After(0);
    }

    /// The plane's program is replaced by an edit of the player.
    fn edit(&mut self, plane: &mut Plane, program: FoldProgram) {
        self.history.record(plane.program());
        self.put(plane, program);
    }

    /// Gives the plane a program and shows its end.
    fn put(&mut self, plane: &mut Plane, program: FoldProgram) {
        plane.set_program(program);
        self.progress = Progress::Finished;
        self.action = Action::default();
        self.refused = None;
    }

    /// Does what the player asked for.
    fn apply(&mut self, plane: &mut Plane, command: Command) {
        let folded = plane.folded_steps();
        let shown = self.progress.steps(folded);
        match command {
            Command::Show(steps) => {
                self.progress = Progress::at(steps, folded);
                self.action = Action::default();
            }
            Command::Walk(way) => {
                let to = match way {
                    Way::Back => shown.saturating_sub(1),
                    Way::Forward => (shown + 1).min(folded),
                };
                self.progress = Progress::at(to, folded);
                self.action = if to == shown {
                    Action::default()
                } else {
                    Action::Turning(Turning { from: shown, to, elapsed: 0.0 })
                };
            }
            Command::Tool(tool) => {
                self.tool = tool;
                self.action = Action::default();
            }
            Command::Kind(kind) => {
                self.kind = kind;
                if matches!(self.action, Action::Choosing(_)) {
                    self.action = Action::default();
                }
            }
            Command::Mirror(on) => self.mirror = on,
            Command::Menu(menu) => self.action = menu.map_or_else(Action::default, Action::Choosing),
            Command::Fold { steps, keep } => match self.action {
                // A fold at an earlier step asks before it replaces the later ones.
                Action::Line(Gesture::Proposed { draft, flaps }) if keep < plane.program().steps.len() => {
                    self.action = Action::Confirming { steps, keep, draft, flaps };
                }
                _ => self.fold(plane, &steps, keep),
            },
            Command::Flip => self.change_line(|draft, _| (draft.flipped(), FlapPick::Suggested)),
            Command::Flaps(count) => self.change_line(|draft, _| (draft, FlapPick::Count(count))),
            Command::Nearest(line) => {
                let nearest = Draft::Free { from: line.point(), to: line.at(NEAREST_LINE) };
                self.change_line(|_, flaps| (nearest, flaps));
            }
            Command::Cancel => self.action = Action::default(),
            Command::Answer(answer) => {
                if let Action::Confirming { steps, keep, draft, flaps } = std::mem::take(&mut self.action) {
                    match answer {
                        Answer::Confirm => self.fold(plane, &steps, keep),
                        Answer::Cancel => self.action = Action::Line(Gesture::Proposed { draft, flaps }),
                    }
                }
            }
            Command::Delete(steps) => self.edit(plane, steps::without(plane.program(), steps)),
            Command::Turn(steps) => self.edit(plane, steps::turned(plane.program(), steps)),
            Command::MirrorLine(mirror) => {
                self.history.record(plane.program());
                plane.set_program(FoldProgram { mirror, ..plane.program().clone() });
            }
            shape @ (Command::Hinge { .. }
            | Command::Apart { .. }
            | Command::BendAngle { .. }
            | Command::BendRemove(_)
            | Command::BendStart
            | Command::Bend(_)) => self.apply_to_shape(plane, shape),
        }
    }

    /// Adds steps after the first `keep` steps, and lets the paper turn.
    fn fold(&mut self, plane: &mut Plane, steps: &[FoldStep], keep: usize) {
        self.edit(plane, shaping::with_its_nose_found(steps::folded_on(plane.program(), keep, steps)));
        self.action = Action::Turning(Turning { from: keep, to: keep + steps.len(), elapsed: 0.0 });
    }

    /// Changes the line that waits for its button, of a fold or of a bend.
    fn change_line(&mut self, change: impl FnOnce(Draft, FlapPick) -> (Draft, FlapPick)) {
        if let Action::Line(gesture) | Action::Bending(gesture) = &mut self.action
            && let Gesture::Proposed { draft, flaps } = *gesture
        {
            let (draft, flaps) = change(draft, flaps);
            *gesture = Gesture::Proposed { draft, flaps };
        }
    }

    fn undo(&mut self, plane: &mut Plane) {
        let program = plane.program();
        // A plane just opened has no edits behind it: undo unfolds its last entry.
        let last = self.insight.entries.last().map(|entry| entry.steps.clone());
        let before = self.history.undo(program, || last.map(|steps| steps::without(program, steps)));
        if let Some(before) = before {
            self.put(plane, before);
        }
    }

    fn redo(&mut self, plane: &mut Plane) {
        if let Some(after) = self.history.redo(plane.program()) {
            self.put(plane, after);
        }
    }

    fn can_undo(&self, plane: &Plane) -> bool {
        self.history.can_undo() || !plane.program().steps.is_empty()
    }
}

/// Draws the fold screen for one frame. See the module documentation.
pub fn show(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    view: FoldView,
    state: &mut FoldState,
    plane: &mut Plane,
) -> ScreenOutput {
    state.insight.refresh(plane);
    state.action = std::mem::take(&mut state.action).in_view(view);
    if !ui.input(|input| input.pointer.any_down()) {
        state.history.settle();
    }
    let history = history_buttons(ui, frame, state, plane);
    let mut output = match view {
        FoldView::Flat => folding::show(ui, frame, state, plane),
        FoldView::Shaped => shaping::show(ui, frame, state, plane),
    };
    match history {
        Some(Way::Back) => state.undo(plane),
        Some(Way::Forward) => state.redo(plane),
        None => {}
    }
    // The frame after an edit shows its result.
    output.animating |= history.is_some();
    output
}

/// A direction in the history or in the walk through the steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Back,
    Forward,
}

/// Undo and redo in the top bar, and their keys.
fn history_buttons(ui: &mut Ui, frame: &ScreenFrame<'_, FoldTab>, state: &FoldState, plane: &Plane) -> Option<Way> {
    let (can_undo, can_redo) = (state.can_undo(plane), state.history.can_redo());
    let pressed = widgets::row(ui, "fold-history", frame.areas.top_bar, |ui| {
        let undo = widgets::icon_button(ui, TestId::new("undo"), Icon::Undo, text::UNDO, can_undo).clicked();
        let redo = widgets::icon_button(ui, TestId::new("redo"), Icon::Redo, text::REDO, can_redo).clicked();
        if undo {
            Some(Way::Back)
        } else if redo {
            Some(Way::Forward)
        } else {
            None
        }
    });
    let keys = ui.input_mut(|input| {
        let mut pressed = |modifiers: Modifiers, key: Key| folding::pressed_anew(input, modifiers, key);
        let redo = pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) | pressed(Modifiers::COMMAND, Key::Y);
        let undo = pressed(Modifiers::COMMAND, Key::Z);
        if redo && can_redo {
            Some(Way::Forward)
        } else if undo && can_undo {
            Some(Way::Back)
        } else {
            None
        }
    });
    pressed.or(keys)
}
