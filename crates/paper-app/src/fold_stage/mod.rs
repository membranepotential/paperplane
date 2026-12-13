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
//! - `align`: the same for the tool "Align", whose line takes two actions
//!   and may be one of several (D112).
//! - `carry`: a point of "Point to point" dragged onto an edge or a crease:
//!   where on the line it lands, under the pointer or snapped to a fold
//!   through a corner or a crease end (D121).
//! - `propose`: from that line to the steps the engine accepts, with the
//!   mirrored partner and the choice of flaps, or to the refusal.
//! - `steps`: the program as a list of entries, undo and redo.
//! - `settle`: an edit of the steps, and what the shape keeps after it.
//! - `orient`: which way a shaped plane flies.
//! - `sight`: what is derived from the packet in the view, kept until the
//!   packet or the side it is seen from changes.
//! - `bench`: where the flat packet lies in the world.
//! - `aim`: where the pointer falls on the shaped plane, and where a place
//!   of the packet shows on it: a bend line is marked there (D114).
//! - `handles`: the dots by the folds and bends of the shaped plane, a
//!   second hold on the values of the sliders (D128).
//! - `folding` draws the Fold step, `shaping` the Shape step, `panels` the
//!   lists and drawings both share.
//!
//! What the player is in the middle of is one value, `Action`. Everything
//! shown is derived from it, the plane and the pointer. What costs a call
//! of the engine is derived once per packet shown and kept in `Sight`: a
//! frame in which nothing changed asks the engine nothing.
//!
//! # Keys
//!
//! While the question about later steps is open, the keys answer it and do
//! nothing else: Enter folds, Escape keeps the steps. Otherwise the arrow
//! keys walk through the steps, Enter makes the fold that waits, Escape
//! lets go of it, and Ctrl+Z and Ctrl+Shift+Z undo and redo.
//!
//! Text lives in [`text`].

mod aim;
mod align;
mod bench;
mod carry;
mod folding;
mod gesture;
mod handles;
mod hint;
mod move_list;
mod orient;
mod panels;
mod pattern_view;
// The gallery shows the crease pattern of a plane with the same drawing.
pub(crate) use panels::{Emphasis, paint_crease_pattern};
mod pick;
mod propose;
mod reopen;
mod settle;
mod shaping;
pub use shaping::{Slider, sliders};
mod sight;
mod steps;
#[cfg(test)]
mod tests;
pub mod text;
mod tools;

use std::ops::Range;

use egui::{Key, Modifiers, Ui};
use paper_fold::{Bend, Direction, FoldProgram, MirrorLine, ShapeError, Step as FoldStep, ViewFrom};

use self::align::{Aligning, Hand, Said};
use self::gesture::Gesture;
pub use self::propose::Kind;
use self::propose::{Draft, FlapPick, FlapRun, Move, Pick};
use self::settle::{Dropped, Edit};
use self::sight::Sight;
use self::steps::{Apart, Drag, History, Insight, Seen, Snapshot};
use crate::journal::Noted;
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

/// The name of a move as the list "What the line does" shows it, such as
/// "Inside reverse fold": the session log's summary names moves by it.
pub fn move_name(how: crate::journal::event::MoveName) -> &'static str {
    use crate::journal::event::MoveName;
    text::move_name(match how {
        MoveName::Fold => Move::Fold,
        MoveName::Tuck => Move::Tuck,
        MoveName::InsideReverse => Move::Reverse(paper_fold::ReverseWay::Inside),
        MoveName::OutsideReverse => Move::Reverse(paper_fold::ReverseWay::Outside),
        MoveName::Squash => Move::Squash,
    })
}

/// One row of the step list, as the player reads it: see
/// [`FoldState::list_rows`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRow {
    /// The number the list shows, from 1; 0 is the unfolded sheet.
    pub number: usize,
    /// The positions of its steps in the program: one, or two for a fold
    /// and its mirror image.
    pub steps: std::ops::Range<usize>,
    /// The name the list shows, such as "Valley folds, both sides".
    pub name: &'static str,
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

/// The five ways to choose a fold line (D18 "Folding by hand", D112): three
/// basic tools, and two advanced ones behind one button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FoldTool {
    #[default]
    PointToPoint,
    EdgeToEdge,
    TwoPoints,
    /// A line from two alignments: through a point, square to a line, a
    /// point onto a line (D112).
    Align,
    Free,
}

impl FoldTool {
    /// In the order of their keys, 1 to 5.
    pub const ALL: [FoldTool; 5] =
        [FoldTool::PointToPoint, FoldTool::EdgeToEdge, FoldTool::TwoPoints, FoldTool::Align, FoldTool::Free];
    /// The tools behind the button "Advanced".
    pub const ADVANCED: [FoldTool; 2] = [FoldTool::Align, FoldTool::Free];

    pub fn is_advanced(self) -> bool {
        FoldTool::ADVANCED.contains(&self)
    }

    fn test_id(self) -> TestId {
        TestId::new(match self {
            FoldTool::PointToPoint => "tool-point-to-point",
            FoldTool::EdgeToEdge => "tool-edge-to-edge",
            FoldTool::TwoPoints => "tool-two-points",
            FoldTool::Align => "tool-align",
            FoldTool::Free => "tool-free",
        })
    }
}

/// A fold line that waits for its button, with its move and the flaps it
/// moves.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Waiting {
    draft: Draft,
    pick: Pick,
}

/// A list that a button of the tool row opens.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Menu {
    /// On a phone, where the tools do not fit side by side.
    Tool,
    /// The advanced tools, where the tools stand side by side (D112).
    Advanced,
    /// On a phone: valley, mountain or crease. A line that waits stays.
    Kind(Option<Waiting>),
    /// The flaps that the line that waits can move.
    Flaps(Waiting),
    /// What the line that waits does: a fold, a tuck, a reverse fold or a
    /// squash. Without a line, or for a crease, what each of them needs
    /// (request 160). The line under way behind it is there again when the
    /// list closes, also half made.
    Moves(Behind),
    /// Shape step: the flaps the bend line that waits can move. The line
    /// waits behind the list.
    BendFlaps { draft: Draft, flaps: FlapPick },
}

impl Menu {
    /// The fold line that waits behind the open list.
    fn waiting(&self) -> Option<Waiting> {
        match self {
            Menu::Tool | Menu::Advanced | Menu::BendFlaps { .. } => None,
            Menu::Kind(waiting) => *waiting,
            Menu::Moves(behind) => behind.waiting(),
            Menu::Flaps(waiting) => Some(*waiting),
        }
    }

    /// The test name of the button that opens the list (D88).
    fn opener(&self) -> &'static str {
        match self {
            Menu::Tool => "tool-menu",
            Menu::Advanced => "tool-advanced",
            Menu::Kind(_) => "kind-menu",
            Menu::Moves(_) => "fold-move",
            Menu::Flaps(_) | Menu::BendFlaps { .. } => "fold-flaps",
        }
    }

    /// What the player is in the middle of once the list closes: the line
    /// that waited behind it waits again.
    fn closed(&self) -> Action {
        match *self {
            Menu::BendFlaps { draft, flaps } => Action::Bending(Bending::waiting(draft, flaps)),
            Menu::Moves(behind) => behind.action(),
            _ => match self.waiting() {
                Some(Waiting { draft, pick }) => Action::Line(Gesture::Proposed { draft, pick }),
                None => Action::default(),
            },
        }
    }
}

/// The line under way behind the list of "Other folds" (D120): a line that
/// waits, the first point of one, or the first alignment of "Align". The
/// list shows what the moves need and leaves it as it was.
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(clippy::large_enum_variant, reason = "one value behind an open list, copied as the menu is")]
enum Behind {
    Line(Gesture<Pick>),
    /// The first alignment of "Align" is done.
    Aligned(Said),
    Nothing,
}

impl Behind {
    /// What is under way in `action`; `waiting` is the line it shows
    /// waiting, as the strong line of "Align" among several.
    fn of(action: &Action, waiting: Option<Waiting>) -> Behind {
        match (action, waiting) {
            (Action::Line(gesture), _) => Behind::Line(*gesture),
            (Action::Aligning(Aligning::Half { first, .. }), _) => Behind::Aligned(*first),
            (Action::Choosing(Menu::Moves(behind)), _) => *behind,
            (_, Some(Waiting { draft, pick })) => Behind::Line(Gesture::Proposed { draft, pick }),
            _ => Behind::Nothing,
        }
    }

    fn waiting(self) -> Option<Waiting> {
        match self {
            Behind::Line(Gesture::Proposed { draft, pick }) => Some(Waiting { draft, pick }),
            Behind::Line(_) | Behind::Aligned(_) | Behind::Nothing => None,
        }
    }

    fn action(self) -> Action {
        match self {
            Behind::Line(gesture) => Action::Line(gesture),
            Behind::Aligned(first) => Action::Aligning(Aligning::Half { first, hand: Hand::Up }),
            Behind::Nothing => Action::default(),
        }
    }
}

/// What turns in the view. It changes only what is drawn; the program is
/// already as it will be, and so is the side the paper is seen from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Turn {
    /// The paper turns from the packet after `from` steps to the one after
    /// `to` steps: the fold just made, or a step of the walk through the
    /// list.
    Fold { from: usize, to: usize },
    /// The packet is turned over.
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Turning {
    turn: Turn,
    /// Seconds since it began.
    elapsed: f64,
}

/// What the player is in the middle of.
#[derive(Debug, Clone, PartialEq)]
enum Action {
    /// Fold step: choosing a fold line. At rest this is `Gesture::Idle`.
    Line(Gesture<Pick>),
    /// Fold step: a fold made at an earlier step waits for the answer
    /// whether the steps after the first `keep` may go. `draft` and `pick`
    /// are the line it came from, which shows again if the answer is no.
    Confirming { steps: Vec<FoldStep>, keep: usize, draft: Draft, pick: Pick },
    /// A list of the free rows is open: of the Fold step, or the flaps of
    /// a bend line in the Shape step.
    Choosing(Menu),
    /// Shape step: choosing the line of a bend, on the shaped plane (D114).
    Bending(Bending),
    /// Fold step: a line of "Align" under way, not yet a line that waits
    /// (D112). Once it is one, it waits as `Line(Gesture::Proposed)`.
    Aligning(Aligning),
    /// Shape step: a handle on the plane is held and dragged (D128).
    Holding(handles::Holding),
    /// Shape step: Escape, undo or redo ended the hold on a handle while
    /// the button is still down. The rest of that drag does nothing, and
    /// the camera does not take it (D128).
    HoldEnded,
}

/// A bend line under way in the Shape step (D114). A bend has no move:
/// only its flaps are chosen.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Bending {
    gesture: Gesture<FlapPick>,
    /// The last click or tap met no paper of the plane. The hint line says
    /// so until the next press.
    beside: bool,
}

impl Bending {
    /// The bend line `draft` waits for its button, with `flaps`.
    fn waiting(draft: Draft, flaps: FlapPick) -> Bending {
        Bending { gesture: Gesture::Proposed { draft, pick: flaps }, beside: false }
    }
}

impl Default for Action {
    fn default() -> Self {
        Action::Line(Gesture::Idle)
    }
}

impl Action {
    /// True while a fold line, or the first point of one, waits on the
    /// paper shown, also behind an open list or the question about later
    /// steps. Such a line belongs to that paper: the walk through the steps
    /// does not take it elsewhere.
    /// The fold line that waits for its button, also behind an open list.
    fn waiting(&self) -> Option<Waiting> {
        match self {
            Action::Line(Gesture::Proposed { draft, pick }) => Some(Waiting { draft: *draft, pick: *pick }),
            Action::Choosing(menu) => menu.waiting(),
            Action::Line(_)
            | Action::Confirming { .. }
            | Action::Bending(_)
            | Action::Aligning(_)
            | Action::Holding(_)
            | Action::HoldEnded => None,
        }
    }

    fn holds_a_line(&self) -> bool {
        match self {
            Action::Line(gesture) => !matches!(gesture, Gesture::Idle | Gesture::Lost),
            Action::Choosing(menu) => menu.waiting().is_some(),
            Action::Confirming { .. } => true,
            Action::Bending(_) | Action::Holding(_) | Action::HoldEnded => false,
            Action::Aligning(aligning) => *aligning != Aligning::default(),
        }
    }

    /// The action as it goes on in `view`: what belongs to the other step
    /// ends when the player leaves it.
    fn in_view(self, view: FoldView) -> Action {
        let shaping = matches!(
            self,
            Action::Bending(_) | Action::Holding(_) | Action::HoldEnded | Action::Choosing(Menu::BendFlaps { .. })
        );
        if shaping == (view == FoldView::Shaped) { self } else { Action::default() }
    }
}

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
    /// Open a list of the free rows, or close the open one.
    Menu(Option<Menu>),
    /// Open the crease pattern large, zoom it, or close it (row 100).
    Pattern(pattern_view::PatternView),
    /// Make these steps after the first `keep` steps.
    Fold {
        steps: Vec<FoldStep>,
        keep: usize,
    },
    /// The other side of the line shown moves.
    Flip,
    /// The line shown moves these flaps.
    Flaps(FlapRun),
    /// The line shown makes this move, with the flaps suggested for it.
    Move(Move),
    /// The reverse fold or squash shown opens at this spine (D113).
    Spine(paper_fold::PaperPoint),
    /// Choose again the aligned line of this step, which no longer lands
    /// where it did (D112).
    Again(usize),
    /// The line that waits behind the open list of moves makes this move,
    /// chosen there with an arrow key: the list stays open.
    Choose(Move),
    /// Choose again where the tip of this reverse fold or squash opens,
    /// after the place it opened at is gone (D113).
    Reopen(usize),
    /// The step at `step` takes this line in place of its own, after it
    /// was chosen again.
    Reland {
        step: usize,
        line: Draft,
    },
    /// The line that waits becomes this one: the nearest line the engine
    /// offers for a refused one, or the line with a measure typed in.
    Line(Draft),
    /// Look at the paper from the other side.
    TurnOver,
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
    /// The side the Fold step looks at the paper from. It is the player's
    /// view and no part of the plane: the program stores sheet points and
    /// the engine's directions, which mean the same from either side.
    side: ViewFrom,
    action: Action,
    /// What turns in the view. A press on the paper ends it.
    turning: Option<Turning>,
    history: History,
    insight: Insight,
    sight: Sight,
    /// The pairs of folds whose two sides the player shapes apart.
    apart: Apart,
    refused: Option<ShapeRefusal>,
    /// What the last edit of the steps took from the shape: the player is
    /// told until the next change, see [`FoldState::changed`].
    dropped: Option<Dropped>,
    /// The line that waits as the journal was last told of it, see
    /// `folding::note_line`.
    journaled: Option<sight::Asked>,
    /// Whether the crease pattern shows large over the view.
    pattern: pattern_view::PatternView,
}

/// How a change of what the player edits goes into the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Record {
    /// An edit of its own: one undo takes it back.
    Edit,
    /// A frame of a drag: the drag is undone as one.
    Drag(Drag),
    /// Undo or redo, which have moved the history themselves.
    Kept,
}

impl Default for FoldState {
    fn default() -> Self {
        FoldState {
            tab: FoldTab::default(),
            tool: FoldTool::default(),
            kind: Kind::default(),
            mirror: true,
            progress: Progress::Finished,
            side: ViewFrom::Above,
            action: Action::default(),
            turning: None,
            history: History::default(),
            insight: Insight::default(),
            sight: Sight::default(),
            apart: Apart::default(),
            refused: None,
            dropped: None,
            journaled: None,
            pattern: pattern_view::PatternView::InPanel,
        }
    }
}

impl FoldState {
    /// The number the step list shows for the row that holds the step at
    /// position `step` of the program, counted from 1. The two folds of a
    /// mirrored pair share a row, so a row number is not a step position
    /// plus one. It belongs to the plane the screen showed last.
    pub fn row_of_step(&self, step: usize) -> usize {
        steps::entry_of(&self.insight.entries, step).unwrap_or(step) + 1
    }

    /// The side the step list names the folds from: the side the paper is
    /// turned to in the Fold step (`flat`), from above in the Shape step.
    fn list_side(&self, flat: bool) -> ViewFrom {
        if flat { self.side } else { ViewFrom::Above }
    }

    /// The rows of the step list of `plane` as the player reads them in
    /// the Fold step (`flat`) or the Shape step: numbered from 1 and named
    /// as the list names them. Worked out afresh, so it is true at once
    /// after a frame that changed the steps, where [`FoldState::row_of_step`]
    /// is a frame behind. The session journal names steps by these rows.
    pub fn list_rows(&self, plane: &Plane, flat: bool) -> Vec<ListRow> {
        let side = self.list_side(flat);
        let rows = steps::rows(plane).into_iter().enumerate();
        rows.map(|(index, entry)| ListRow {
            number: index + 1,
            steps: entry.steps,
            name: text::entry(entry.what, side),
        })
        .collect()
    }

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

    /// What the player edits now, as the history keeps it.
    fn snapshot(&self, plane: &Plane) -> Snapshot {
        Snapshot { program: plane.program().clone(), apart: self.apart.clone() }
    }

    /// The player changed what they edit, which was `before`: the program,
    /// its shape or the pairs shaped apart. This is the one place that says
    /// what such a change ends. The history records `before`. The message
    /// about what the last edit of the steps dropped ends, and so does a
    /// refused change of the shape: both were about the program before.
    fn changed(&mut self, before: Snapshot, record: Record) {
        match record {
            Record::Edit => self.history.record(before),
            Record::Drag(drag) => self.history.record_drag(drag, before),
            Record::Kept => {}
        }
        self.refused = None;
        self.dropped = None;
    }

    /// Gives the plane this program and the screen these pairs shaped apart.
    fn change(&mut self, plane: &mut Plane, to: Snapshot, record: Record) {
        let before = self.snapshot(plane);
        plane.set_program(to.program);
        self.apart = to.apart;
        self.changed(before, record);
    }

    /// Gives the plane this program, as one edit.
    fn edit_program(&mut self, plane: &mut Plane, program: FoldProgram) {
        let apart = self.apart.clone();
        self.change(plane, Snapshot { program, apart }, Record::Edit);
    }

    /// Shows the end of the program, with nothing in the player's hand.
    fn show_the_end(&mut self) {
        self.progress = Progress::Finished;
        self.action = Action::default();
        self.turning = None;
    }

    /// Changes the steps of the plane, if the edit can be made. The shape
    /// keeps what still means the same paper, and the pairs shaped apart
    /// move with their folds, see `settle`.
    fn change_steps(&mut self, plane: &mut Plane, edit: &Edit) -> bool {
        let Some(edited) = settle::edited(plane.program(), edit) else { return false };
        let apart = self.apart.renumbered(&edited.renumbered);
        self.change(plane, Snapshot { program: edited.program, apart }, Record::Edit);
        self.show_the_end();
        self.dropped = Some(edited.dropped).filter(|dropped| !dropped.is_nothing());
        true
    }

    /// Does what the player asked for.
    fn apply(&mut self, plane: &mut Plane, command: Command) {
        let folded = plane.folded_steps();
        let shown = self.progress.steps(folded);
        // While the question is open, only its answer counts.
        if matches!(self.action, Action::Confirming { .. }) && !matches!(command, Command::Answer(_)) {
            return;
        }
        match command {
            Command::Show(steps) => {
                self.progress = Progress::at(steps, folded);
                self.action = Action::default();
                self.turning = None;
            }
            Command::Walk(way) => {
                // A whole row of the step list: both folds of a mirrored
                // pair, which turn together.
                let to = steps::walked(&self.insight.entries, shown, way, folded);
                // A walk that goes nowhere does nothing, and a line that
                // waits keeps the paper it was drawn on (D27 "Walking").
                if to != shown && !self.action.holds_a_line() {
                    self.progress = Progress::at(to, folded);
                    self.action = Action::default();
                    self.turning = Some(Turning { turn: Turn::Fold { from: shown, to }, elapsed: 0.0 });
                }
            }
            Command::Tool(tool) => match &mut self.action {
                // The key of "Align" again: the next of its lines (D112).
                Action::Aligning(Aligning::Choosing(choice)) if tool == FoldTool::Align => choice.next(),
                _ => {
                    self.tool = tool;
                    self.action = Action::default();
                }
            },
            Command::Kind(kind) => {
                self.kind = kind;
                self.close_the_list();
                // Another kind of line moves other flaps, and a crease or a
                // direction makes no reverse fold.
                self.change_line(|draft, pick| (draft, Pick::of(pick.how.with_kind(kind))));
            }
            Command::Mirror(on) => self.mirror = on,
            Command::Menu(Some(menu)) => self.action = Action::Choosing(menu),
            Command::Menu(None) => self.close_the_list(),
            Command::Pattern(view) => {
                // The large pattern lies over the rows, and with them over
                // the button of an open list.
                if view != pattern_view::PatternView::InPanel {
                    self.close_the_list();
                }
                self.pattern = view;
            }
            Command::Fold { steps, keep } => match self.action.waiting() {
                // A place chosen again folds in place of the steps it opened
                // before; the later steps stay.
                Some(Waiting { pick, .. })
                    if pick.replaces().is_some_and(|old| old.at == keep && old.count == steps.len()) =>
                {
                    self.change_steps(plane, &Edit::Replace { at: keep, steps });
                }
                // A fold at an earlier step asks before it replaces the later
                // ones, also when it comes from behind an open list.
                Some(Waiting { draft, pick }) if keep < plane.program().steps.len() => {
                    self.action = Action::Confirming { steps, keep, draft, pick };
                }
                _ => self.fold(plane, &steps, keep),
            },
            Command::Flip => self.change_line(|draft, pick| (draft.flipped(), pick.with_flaps(FlapPick::Suggested))),
            Command::Flaps(run) => {
                self.close_the_list();
                self.change_line(|draft, pick| (draft, pick.with_flaps(FlapPick::Run(run))));
            }
            Command::Move(how) => {
                self.close_the_list();
                self.change_line(|draft, _| (draft, Pick::of(how)));
            }
            Command::Line(line) => self.change_line(|_, pick| (line, pick)),
            Command::Spine(spine) => self.change_line(|draft, pick| (draft, pick.at_spine(spine))),
            Command::Again(step) => {
                if let Some(choice) = align::again(plane, step) {
                    self.progress = Progress::at(step, folded);
                    self.turning = None;
                    self.tool = FoldTool::Align;
                    self.action = Action::Aligning(Aligning::Choosing(choice));
                }
            }
            Command::Choose(how) => {
                if let Action::Choosing(Menu::Moves(Behind::Line(Gesture::Proposed { pick, .. }))) = &mut self.action {
                    *pick = Pick::of(how);
                }
            }
            Command::Reopen(step) => {
                if let Some(again) = reopen::waiting_again(plane, step, self.mirror) {
                    self.progress = Progress::at(step, folded);
                    self.turning = None;
                    self.kind = match again.hinge.map(|stored| Seen::from_stored(stored, self.side).direction()) {
                        Some(Direction::Valley) => Kind::Valley,
                        Some(Direction::Mountain) => Kind::Mountain,
                        None if self.kind == Kind::Crease => Kind::Valley,
                        None => self.kind,
                    };
                    self.action = Action::Line(Gesture::Proposed { draft: again.draft, pick: again.pick });
                }
            }
            Command::Reland { step, line } => {
                if let Some(old) = plane.program().steps.get(step) {
                    let new = propose::with_line(old.clone(), line.spec());
                    let image = match align::image_chosen_again(plane, step, &new) {
                        align::Image::Made(image) => Some(image),
                        align::Image::Unrelated | align::Image::Kept(_) => None,
                    };
                    let steps = std::iter::once(new.clone()).chain(image).collect();
                    self.change_steps(plane, &Edit::Replace { at: step, steps });
                }
                self.action = Action::default();
            }
            Command::TurnOver => {
                self.side = match self.side {
                    ViewFrom::Above => ViewFrom::Below,
                    ViewFrom::Below => ViewFrom::Above,
                };
                // What was picked on the other side lies elsewhere now.
                self.action = Action::default();
                self.turning = Some(Turning { turn: Turn::Over, elapsed: 0.0 });
            }
            Command::Cancel => self.action = Action::default(),
            Command::Answer(answer) => {
                if let Action::Confirming { steps, keep, draft, pick } = std::mem::take(&mut self.action) {
                    match answer {
                        Answer::Confirm => self.fold(plane, &steps, keep),
                        Answer::Cancel => self.action = Action::Line(Gesture::Proposed { draft, pick }),
                    }
                }
            }
            Command::Delete(steps) => {
                self.change_steps(plane, &Edit::Delete(steps));
            }
            Command::Turn(steps) => {
                self.change_steps(plane, &Edit::Turn(steps));
            }
            Command::MirrorLine(mirror) => {
                // The two halves of the plane are other paper now.
                let mirrored = FoldProgram { mirror, ..plane.program().clone() };
                let written = &plane.start_program().shape.orientation;
                let mirrored = shaping::with_its_nose_found(mirrored, self.insight.folded(plane), written);
                self.edit_program(plane, mirrored);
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
        if self.change_steps(plane, &Edit::FoldOn { keep, steps: steps.to_vec() }) {
            let turn = Turn::Fold { from: keep, to: keep + steps.len() };
            self.turning = Some(Turning { turn, elapsed: 0.0 });
        }
    }

    /// Closes an open list of the tool row. A line that waited behind it
    /// waits again.
    fn close_the_list(&mut self) {
        if let Action::Choosing(menu) = &self.action {
            self.action = menu.closed();
        }
    }

    /// Changes the line that waits for its button, of a fold or of a bend.
    /// A bend keeps only the flaps of the changed pick: it has no move.
    fn change_line(&mut self, change: impl FnOnce(Draft, Pick) -> (Draft, Pick)) {
        match &mut self.action {
            Action::Line(Gesture::Proposed { draft, pick }) => (*draft, *pick) = change(*draft, *pick),
            Action::Bending(Bending { gesture: Gesture::Proposed { draft, pick: flaps }, .. }) => {
                let (changed, pick) = change(*draft, Pick::of(Move::Fold).with_flaps(*flaps));
                (*draft, *flaps) = (changed, pick.flaps);
            }
            _ => {}
        }
    }

    /// Undo takes back the last edit of the player. A plane just opened
    /// has none, and the button is off: its steps are walked through with
    /// "Previous" and taken out with "Delete this step".
    /// Returns whether there was an edit to undo.
    fn undo(&mut self, plane: &mut Plane) -> bool {
        let before = self.history.undo(self.snapshot(plane));
        before.map(|before| self.put_back(plane, before)).is_some()
    }

    /// Returns whether there was an edit to redo.
    fn redo(&mut self, plane: &mut Plane) -> bool {
        let after = self.history.redo(self.snapshot(plane));
        after.map(|after| self.put_back(plane, after)).is_some()
    }

    /// Gives the plane a program of the history. The view shows the paper
    /// where the two programs differ: after the last step that is new, or
    /// where steps went. If only the shape differs, the view stays.
    fn put_back(&mut self, plane: &mut Plane, snapshot: Snapshot) {
        let now = &plane.program().steps;
        let then = &snapshot.program.steps;
        let same_start = now.iter().zip(then).take_while(|(now, then)| now == then).count();
        let rest = |steps: &[FoldStep]| steps.len() - same_start;
        let same_end = now.iter().rev().zip(then.iter().rev()).take_while(|(now, then)| now == then).count();
        let same_end = same_end.min(rest(now)).min(rest(then));
        let shown = (now != then).then(|| then.len() - same_end);
        let progress = self.progress;
        self.change(plane, snapshot, Record::Kept);
        self.show_the_end();
        self.progress = match shown {
            Some(steps) => Progress::at(steps, plane.folded_steps()),
            None => progress,
        };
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
    if view == FoldView::Shaped {
        state.turning = None;
    }
    if !ui.input(|input| input.pointer.any_down()) {
        state.history.settle();
        state.insight.refresh_balance(plane);
    }
    let history = history_buttons(ui, frame, state);
    let mut output = match view {
        FoldView::Flat => folding::show(ui, frame, state, plane),
        FoldView::Shaped => shaping::show(ui, frame, state, plane),
    };
    let holding = matches!(state.action, Action::Holding(_));
    let noted = match history {
        Some(Way::Back) => state.undo(plane).then_some(Noted::FoldUndone),
        Some(Way::Forward) => state.redo(plane).then_some(Noted::FoldRedone),
        None => None,
    };
    // Undo or redo during a hold on a handle acts on the history as it
    // stands, in which the drag so far is the last edit: undo takes it back
    // and redo brings it again. The hold ends, and the rest of the drag
    // does nothing (D128).
    if holding && noted.is_some() {
        state.action = Action::HoldEnded;
    }
    if let Some(noted) = noted {
        crate::journal::note::note(ui.ctx(), noted);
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
fn history_buttons(ui: &mut Ui, frame: &ScreenFrame<'_, FoldTab>, state: &FoldState) -> Option<Way> {
    // While the question about later steps is open, the keys are its own.
    let asked = matches!(state.action, Action::Confirming { .. });
    let (can_undo, can_redo) = (state.history.can_undo() && !asked, state.history.can_redo() && !asked);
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
    // A key typed into a text field is the field's own (D88).
    if asked || ui.memory(|memory| memory.focused().is_some()) {
        return pressed;
    }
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
