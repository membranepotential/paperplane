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
//! impl FoldState { pub fn plane_replaced(&mut self) }
//! ```
//!
//! The shell calls [`show`] once per frame while the Fold or the Shape step
//! is open, after it has drawn the top bar, the bottom bar's background and,
//! on a phone, the sheet with its tabs. The contract is described in the
//! README, section "Screens", and in [`crate::screen`]. In short, this
//! screen:
//!
//! - reads and changes the plane only through [`Plane::program`] and
//!   [`Plane::set_program`]; packet, flat panels and the shaped plane follow
//!   by themselves ([`Plane::packet`], [`Plane::flat`], [`Plane::flight_ready`]);
//! - keeps its own state between frames and between visits in [`FoldState`].
//!   The shell stores it, never looks inside except for `tab`, and calls
//!   [`FoldState::plane_replaced`] when the gallery opens another plane;
//! - fills `frame.areas`: both side panels or the open sheet tab, the tool
//!   row, the hint line, and its place in the top bar (undo and redo), using
//!   only `ui::widgets`;
//! - returns what the 3D view shows: the paper and where it lies, a ghost,
//!   lines and marks, and the camera. It finds what the pointer touches
//!   with `frame.view`, and returns [`crate::screen::Pointer::Screen`] when
//!   it uses a press for folding, so the camera stays.
//!
//! Text lives in [`text`]. What is shown now is a placeholder with real data
//! (steps, crease pattern, sheet), so the layout can be judged; the folding
//! tools of D18 replace it.

pub mod text;

use std::sync::Arc;

use egui::{Key, Modifiers, Ui};
use paper_fold::{Direction, FoldFailure, Paper, PlaneGeometry, SheetSize, Step as FoldStep};
use paper_geom::{Angle, DVec2, DVec3};
use paper_render::Pose;

use crate::plane::{FlightReady, Plane};
use crate::screen::{CameraRequest, PanelAreas, Placed, SceneContent, ScreenFrame, ScreenOutput};
use crate::state::FoldView;
use crate::ui::pen::Pen;
use crate::ui::registry::TestId;
use crate::ui::widgets::{self, Canvas, Icon, Tab, Tone, Unit};
use crate::ui::{text as shell_text, theme};
use crate::view::{Bounds, Orbit};

/// How many buttons this screen puts into the top bar: undo and redo.
pub const TOP_BAR_BUTTONS: usize = 2;

/// The flat packet lies on the floor, a little lifted so its exaggerated
/// thickness stays above the boards.
const FOLD_SPOT: DVec3 = DVec3::new(1.2, 0.002, 0.0);
/// The shaped plane hangs at hip height, near where it was folded.
const SHAPE_SPOT: DVec3 = DVec3::new(1.2, 0.7, 0.0);
/// How much room the camera leaves around the paper: 1 fits it exactly.
const ROOM: f64 = 1.2;
/// The size the camera assumes for paper that cannot be shown: a sheet.
const SHEET_RADIUS: f64 = 0.18;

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

    fn previous(self, folded: usize) -> Progress {
        Progress::After(self.steps(folded).saturating_sub(1))
    }

    fn next(self, folded: usize) -> Progress {
        Progress::at(self.steps(folded) + 1, folded)
    }
}

/// What the 3D view shows: in the Fold step the packet after the steps
/// chosen in the steps list, flat on the floor and seen from the near end
/// like a sheet on a desk; in the Shape step the shaped plane, seen from
/// the front left. A plane that cannot be shaped shows flat.
fn scene(view: FoldView, state: &FoldState, plane: &Plane) -> (SceneContent, CameraRequest) {
    let (geometry, spot, yaw, pitch): (Option<&Arc<PlaneGeometry>>, _, _, _) = match view {
        FoldView::Flat => (plane.flat_after(state.progress.steps(plane.folded_steps())), FOLD_SPOT, 0.0, 58.0),
        FoldView::Shaped => {
            (plane.flight_ready().ok().map(FlightReady::geometry).or(plane.flat()), SHAPE_SPOT, -38.0, 22.0)
        }
    };
    let pose = Pose::at(spot);
    let subject = geometry
        .and_then(|geometry| Bounds::of(geometry, pose))
        .unwrap_or(Bounds { centre: spot, radius: SHEET_RADIUS });
    let orbit = Orbit { subject, yaw: Angle::from_degrees(yaw), pitch: Angle::from_degrees(pitch), room: ROOM };
    let paper = geometry.map(|geometry| Placed { geometry: Arc::clone(geometry), pose });
    (SceneContent { paper, ..SceneContent::default() }, CameraRequest::Orbit(orbit))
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

/// The four ways to make a fold (D18 "Folding by hand").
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

/// What the fold screen keeps between frames and between visits.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldState {
    /// The open tab of the pull-up sheet.
    pub tab: FoldTab,
    pub tool: FoldTool,
    pub direction: Direction,
    /// How far the Fold step shows the program.
    pub progress: Progress,
}

impl FoldState {
    /// The gallery opened another plane: the walk through the steps starts
    /// over. The chosen tool, direction and tab stay.
    pub fn plane_replaced(&mut self) {
        self.progress = Progress::Finished;
    }
}

impl Default for FoldState {
    fn default() -> Self {
        FoldState {
            tab: FoldTab::default(),
            tool: FoldTool::default(),
            direction: Direction::Valley,
            progress: Progress::Finished,
        }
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
    if view == FoldView::Flat {
        walk_with_keys(ui, state, plane);
    }
    match frame.areas.panels {
        PanelAreas::Sides { left, right } => {
            widgets::panel(ui, "fold-left", left, |ui| {
                widgets::panel_title(ui, text::CREASE_PATTERN);
                crease_pattern(ui, state, plane);
                widgets::separator(ui);
                widgets::panel_title(ui, text::STEPS);
                steps(ui, view, state, plane);
            });
            widgets::panel(ui, "fold-right", right, |ui| {
                widgets::panel_title(ui, text::SHEET);
                sheet(ui, plane);
                widgets::separator(ui);
                widgets::panel_title(ui, text::BALANCE);
                widgets::note(ui, text::BALANCE_LATER);
            });
        }
        PanelAreas::Sheet { tab, body: Some(body) } => {
            widgets::panel_body(ui, "fold-sheet", body, |ui| match tab {
                FoldTab::Steps => steps(ui, view, state, plane),
                FoldTab::Pattern => crease_pattern(ui, state, plane),
                FoldTab::Balance => {
                    sheet(ui, plane);
                    widgets::separator(ui);
                    widgets::note(ui, text::BALANCE_LATER);
                }
            });
        }
        PanelAreas::Sheet { body: None, .. } => {}
    }

    widgets::tool_row(ui, "fold-tools", frame.areas.tool_row, |ui| match view {
        FoldView::Flat => tools(ui, state),
        FoldView::Shaped => shape_sliders(ui, plane),
    });

    // Undo and redo arrive with the fold tools; their place is kept.
    widgets::row(ui, "fold-history", frame.areas.top_bar, |ui| {
        widgets::icon_button(ui, TestId::new("undo"), Icon::Undo, text::UNDO, false);
        widgets::icon_button(ui, TestId::new("redo"), Icon::Redo, text::REDO, false);
    });

    let (hint, tone) = hint(view, state, plane);
    widgets::hint_line(ui, frame.areas.hint, &hint, tone);
    // The placeholder never folds, so it leaves the pointer to the camera.
    let (scene, camera) = scene(view, state, plane);
    ScreenOutput::new(scene, camera)
}

fn hint(view: FoldView, state: &FoldState, plane: &Plane) -> (String, Tone) {
    if let Some(problem) = shell_text::plane_problem(plane) {
        return (problem, Tone::Problem);
    }
    match (view, state.progress) {
        (FoldView::Flat, Progress::After(steps)) => (text::progress(steps, plane.program().steps.len()), Tone::Guide),
        (FoldView::Flat, Progress::Finished) => (text::tool_hint(state.tool).to_owned(), Tone::Guide),
        (FoldView::Shaped, _) => (text::SHAPE_HINT.to_owned(), Tone::Guide),
    }
}

/// The arrow keys walk through the steps.
fn walk_with_keys(ui: &Ui, state: &mut FoldState, plane: &Plane) {
    let folded = plane.folded_steps();
    let (back, forward) = ui.input_mut(|input| {
        let back =
            input.consume_key(Modifiers::NONE, Key::ArrowLeft) | input.consume_key(Modifiers::NONE, Key::ArrowUp);
        let forward =
            input.consume_key(Modifiers::NONE, Key::ArrowRight) | input.consume_key(Modifiers::NONE, Key::ArrowDown);
        (back, forward)
    });
    if back {
        state.progress = state.progress.previous(folded);
    }
    if forward {
        state.progress = state.progress.next(folded);
    }
}

fn tools(ui: &mut Ui, state: &mut FoldState) {
    for tool in FoldTool::ALL {
        if widgets::tool_button(ui, tool.test_id(), text::tool(tool), state.tool == tool, true).clicked() {
            state.tool = tool;
        }
    }
    widgets::tool_gap(ui);
    let directions = [
        (Direction::Valley, text::VALLEY, text::VALLEY_TIP, "direction-valley"),
        (Direction::Mountain, text::MOUNTAIN, text::MOUNTAIN_TIP, "direction-mountain"),
    ];
    for (direction, label, tip, id) in directions {
        let response = widgets::tool_button(ui, TestId::new(id), label, state.direction == direction, true);
        if response.on_hover_text(tip).clicked() {
            state.direction = direction;
        }
    }
}

/// One slider per opened fold: its angle in degrees, 180° pressed flat.
fn shape_sliders(ui: &mut Ui, plane: &mut Plane) {
    let hinges = plane.program().shape.hinges.clone();
    if hinges.is_empty() {
        widgets::note(ui, text::NOTHING_OPENS);
    }
    for (index, hinge) in hinges.iter().enumerate() {
        let mut degrees = hinge.angle.degrees();
        let id = TestId::indexed("hinge", hinge.step);
        if widgets::inline_slider(ui, id, &text::hinge(hinge.step), &mut degrees, 0.0..=180.0, Unit::Degrees).changed()
        {
            let mut program = plane.program().clone();
            program.shape.hinges[index].angle = paper_geom::Angle::from_degrees(degrees);
            plane.set_program(program);
        }
    }
}

/// The list of steps. In the Fold step, choosing a step shows the paper
/// after it, row 0 being the unfolded sheet; steps from the first that fails
/// on cannot be shown. The Shape step always shows the finished plane, so
/// there the list only lists.
fn steps(ui: &mut Ui, view: FoldView, state: &mut FoldState, plane: &Plane) {
    let program = plane.program();
    if program.steps.is_empty() {
        widgets::note(ui, text::BLANK_SHEET);
        return;
    }
    let walking = view == FoldView::Flat;
    let folded = plane.folded_steps();
    // `None` while shaping: no row is the one shown.
    let shown = walking.then(|| state.progress.steps(folded));
    if let Some(shown) = shown {
        walk_buttons(ui, state, shown, folded);
        if widgets::list_row(ui, TestId::indexed("fold-step", 0), 0, text::UNFOLDED, shown == 0).clicked() {
            state.progress = Progress::at(0, folded);
        }
    }
    let failed = plane.fold_failure().and_then(|failure| match failure {
        FoldFailure::Step { step, .. } => Some(*step),
        FoldFailure::Paper(_) => None,
    });
    for (index, step) in program.steps.iter().enumerate() {
        let name = match step {
            FoldStep::Crease(_) => text::CREASE,
            FoldStep::Fold { direction, .. } => text::fold(*direction),
        };
        let label = if failed == Some(index) { format!("{name}: {}", text::CANNOT_FOLD) } else { name.to_owned() };
        let number = index + 1;
        let row = widgets::list_row(ui, TestId::indexed("fold-step", number), number, &label, shown == Some(number));
        if walking && row.clicked() {
            state.progress = Progress::at(number, folded);
        }
    }
}

/// Previous and Next, which step through the program.
fn walk_buttons(ui: &mut Ui, state: &mut FoldState, shown: usize, folded: usize) {
    ui.horizontal(|ui| {
        let back = widgets::tool_button(ui, TestId::new("fold-previous"), text::PREVIOUS, false, shown > 0);
        if back.on_hover_text(text::PREVIOUS_TIP).clicked() {
            state.progress = state.progress.previous(folded);
        }
        let forward = widgets::tool_button(ui, TestId::new("fold-next"), text::NEXT, false, shown < folded);
        if forward.on_hover_text(text::NEXT_TIP).clicked() {
            state.progress = state.progress.next(folded);
        }
    });
}

fn sheet(ui: &mut Ui, plane: &Plane) {
    let paper = plane.program().paper;
    widgets::number_readout(ui, text::SIZE, &sheet_size(paper.size));
    widgets::number_readout(ui, text::PAPER, &Unit::GramsPerSquareMetre.format(paper.grammage.gsm()));
    widgets::number_readout(ui, text::MASS, &Unit::Grams.format(paper.mass() * 1000.0));
    let panels = match plane.flight_ready() {
        Ok(ready) => ready.geometry().panels().len(),
        Err(_) => plane.flat().map_or(0, |flat| flat.panels().len()),
    };
    widgets::number_readout(ui, text::PANELS, &panels.to_string());
}

fn sheet_size(size: SheetSize) -> String {
    if size == SheetSize::A4 {
        "A4".to_owned()
    } else if size == SheetSize::LETTER {
        "Letter".to_owned()
    } else {
        format!("{:.0} × {}", size.width * 1000.0, Unit::Millimetres.format(size.height * 1000.0))
    }
}

/// The unfolded sheet with the creases of the steps shown, in the line
/// conventions of origami diagrams (D18 "The three drawings").
fn crease_pattern(ui: &mut Ui, state: &FoldState, plane: &Plane) {
    let Canvas { rect, painter, .. } = widgets::graph_paper(ui, theme::DRAWING_HEIGHT);
    let paper: Paper = plane.program().paper;
    let inner = rect.shrink(theme::SPACE_3);
    let scale = (inner.width() / paper.size.width as f32).min(inner.height() / paper.size.height as f32);
    let origin = inner.center() - egui::vec2(paper.size.width as f32, -(paper.size.height as f32)) * scale / 2.0;
    // Paper y runs up, the screen's down.
    let at = |p: DVec2| origin + egui::vec2(p.x as f32, -(p.y as f32)) * scale;
    let corners = [
        DVec2::ZERO,
        DVec2::new(paper.size.width, 0.0),
        DVec2::new(paper.size.width, paper.size.height),
        DVec2::new(0.0, paper.size.height),
    ];
    let outline: Vec<egui::Pos2> = corners.iter().map(|&c| at(c)).collect();
    painter.add(egui::Shape::closed_line(outline, Pen::INK.stroke()));
    let packet = plane.packet_after(state.progress.steps(plane.folded_steps()));
    for crease in packet.creases() {
        Pen::crease(crease.kind).paint(&painter, &[at(crease.from), at(crease.to)]);
    }
}
