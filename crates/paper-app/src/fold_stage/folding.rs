//! The Fold step: the flat packet on the bench, the tools that choose a
//! fold line on it, and the fold itself.

use std::sync::Arc;

use egui::{Key, Modifiers, Pos2, Ui};
use paper_fold::{
    CreaseKind, FoldFailure, HingeAngle, Packet, PaperPoint, PlaneGeometry, Shape, Step, ViewFrom, shape,
};
use paper_geom::{Angle, ConvexPolygon, DVec2, Line2};
use paper_render::Pose;

use super::bench::{self, Bench};
use super::gesture::{Gesture, Grip, PointerInput, Reach};
use super::pick::{Picks, Ticks};
use super::propose::{Ask, FlapPick, Kind, Moved, Proposal, Refusal, propose};
use super::steps::entry_of;
use super::{Action, Command, FoldState, FoldTab, FoldTool, Menu, ROOM, Turning, Way, panels, text};
use crate::plane::{Plane, Source, Start};
use crate::screen::{
    CameraRequest, Ghost, GhostTone, Mark, MarkKind, PanelAreas, Placed, Pointer, SceneContent, ScreenFrame,
    ScreenOutput, ViewInput, WORK_SPOT,
};
use crate::ui::pen::Pen;
use crate::ui::registry::TestId;
use crate::ui::widgets::{self, Tone};
use crate::ui::{text as shell_text, theme};
use crate::view::Orbit;

/// How long a fold takes to turn into place, in seconds (D18 "Motion").
pub const TURN_SECONDS: f64 = 0.4;

/// A fold is shown no nearer to fully open or fully shut than this, in
/// degrees: at the ends the engine lays the paper flat by other rules.
const NEVER_QUITE: f64 = 1.0;

/// How far a fold line is drawn beyond the paper, in metres: far enough to
/// show its pen, since the outline of the ghost lies on the line itself.
const LINE_REACH: f64 = 0.02;

/// The width of the card that says why a line is refused, in points, the
/// height its longest reason needs, and its distance from the paper.
const REASON_WIDTH: f32 = 240.0;
const REASON_HEIGHT: f32 = 120.0;
const REASON_GAP: f32 = 20.0;

/// Half the length of the cross on the place a refusal names, in metres.
const CROSS: f64 = 0.006;

/// The camera of the Fold step: from the near end, like a sheet on a desk.
const YAW: Angle = Angle::from_degrees(0.0);
const PITCH: Angle = Angle::from_degrees(58.0);

/// How many times thicker than real the renderer draws this paper.
pub fn exaggeration(geometry: &Arc<PlaneGeometry>) -> f64 {
    Placed { geometry: Arc::clone(geometry), pose: Pose::at(WORK_SPOT) }.for_renderer().exaggeration.factor()
}

/// What the keys ask for in one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keys {
    pub walk: Option<Way>,
    pub cancel: bool,
    pub commit: bool,
}

/// True if `key` went down with `modifiers` in this frame. A key that is
/// held down repeats, and a repeat is no press: it would walk through all
/// steps or undo everything. The key is taken from the frame's input, so
/// that no widget acts on it as well.
pub fn pressed_anew(input: &mut egui::InputState, modifiers: Modifiers, key: Key) -> bool {
    let anew = input.events.iter().any(|event| {
        matches!(event, egui::Event::Key { key: this, pressed: true, repeat: false, modifiers: held, .. }
            if *this == key && held.matches_logically(modifiers))
    });
    input.consume_key(modifiers, key);
    anew
}

impl Keys {
    pub fn read(ui: &Ui) -> Keys {
        ui.input_mut(|input| {
            let mut pressed = |key: Key| pressed_anew(input, Modifiers::NONE, key);
            let back = pressed(Key::ArrowLeft) | pressed(Key::ArrowUp);
            let forward = pressed(Key::ArrowRight) | pressed(Key::ArrowDown);
            let walk = match (back, forward) {
                (true, false) => Some(Way::Back),
                (false, true) => Some(Way::Forward),
                _ => None,
            };
            Keys { walk, cancel: pressed(Key::Escape), commit: pressed(Key::Enter) }
        })
    }
}

/// What the pointer did on the 3D view in this frame.
pub fn read_pointer(ui: &Ui, view: &ViewInput) -> PointerInput {
    // Asked before `ui.input`: each of these reads egui's state itself.
    let on_view = view.response.is_pointer_button_down_on();
    let clicked = view.response.clicked();
    let fingers = ui.ctx().multi_touch().map_or(0, |touch| touch.num_touches);
    ui.input(|input| {
        let pointer = &input.pointer;
        // Two fingers move and zoom the view; they fold nothing.
        let one_pointer = fingers < 2;
        // A pointer that leaves the window while it is down, a touch the
        // system takes away and a window that loses the keyboard end the
        // drag without a line: the player did not let go on purpose.
        let lost = input.events.iter().any(|event| match event {
            egui::Event::PointerGone => pointer.primary_down(),
            egui::Event::WindowFocused(focused) => !focused,
            egui::Event::Touch { phase, .. } => *phase == egui::TouchPhase::Cancel,
            _ => false,
        });
        PointerInput {
            pressed: pointer
                .interact_pos()
                .filter(|_| one_pointer && pointer.primary_pressed() && (on_view || clicked)),
            held: pointer.interact_pos().filter(|_| one_pointer && on_view && pointer.primary_down()),
            released: pointer.primary_released(),
            cancelled: lost || !one_pointer,
        }
    })
}

/// The packet in the view, and what the pointer can do with it.
pub struct Table<'a> {
    pub packet: &'a Packet,
    pub bench: Bench,
    pub picks: Picks,
}

impl Table<'_> {
    pub fn to_window(&self, view: &ViewInput, at: DVec2) -> Option<Pos2> {
        view.to_screen(self.bench.to_world(at))
    }
}

/// Draws the Fold step for one frame.
pub fn show(ui: &mut Ui, frame: &ScreenFrame<'_, FoldTab>, state: &mut FoldState, plane: &mut Plane) -> ScreenOutput {
    let keys = Keys::read(ui);
    if let Some(way) = keys.walk {
        state.apply(plane, Command::Walk(way));
    }
    if keys.cancel && !matches!(state.action, Action::Confirming { .. }) {
        state.action = Action::default();
    }
    if let Action::Turning(turning) = &mut state.action {
        turning.elapsed += frame.dt;
        if turning.elapsed >= TURN_SECONDS {
            state.action = Action::default();
        }
    }
    let (mut output, command) = draw(ui, frame, state, plane, keys);
    if let Some(command) = command {
        state.apply(plane, command);
        // The frame after a change shows its result.
        output.animating = true;
    }
    output.animating |= matches!(state.action, Action::Turning(_));
    output
}

fn draw(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &mut FoldState,
    plane: &Plane,
    keys: Keys,
) -> (ScreenOutput, Option<Command>) {
    let shown = state.progress.steps(plane.folded_steps());
    let packet = plane.packet_after(shown);
    let flat = plane.flat_after(shown);
    let (layers, thicker) = flat.map_or((1, 1.0), |flat| (bench::layers(flat), exaggeration(flat)));
    let table =
        Table { packet, bench: Bench::new(WORK_SPOT, packet, layers, thicker), picks: Picks::of(packet, Ticks::Off) };
    let metrics = widgets::metrics(ui);
    let to_window = |at: DVec2| table.to_window(frame.view, at);
    let on_packet = |at: Pos2| table.bench.pick(&frame.view.ray(at));
    let reach =
        Reach { picks: &table.picks, to_screen: &to_window, on_packet: &on_packet, within: metrics.snap_distance };

    let mut pointer = Pointer::Camera;
    if let Action::Line(gesture) = &mut state.action {
        *gesture = gesture.after(state.tool, &read_pointer(ui, frame.view), &reach);
        if gesture.holds_the_pointer() {
            pointer = Pointer::Screen;
        }
    }
    let state = &*state;
    let gesture = match state.action {
        Action::Line(gesture) => gesture,
        _ => Gesture::Idle,
    };
    let mirror = state.mirror.then_some(plane.program().mirror);
    let ask = |draft, flaps| Ask { packet, picks: &table.picks, draft, kind: state.kind, mirror, flaps };
    let chosen = gesture.draft(state.tool, &reach);
    let proposal = chosen.map(|(draft, flaps)| propose(&ask(draft, flaps)));
    let waits = matches!(gesture, Gesture::Proposed { .. });

    let mut command = side_panels(ui, frame, state, plane, shown);
    let (from_row, hovered_flaps) = tool_row(ui, frame, state, proposal.as_ref().filter(|_| waits), shown);
    command = command.or(from_row);
    if keys.commit
        && waits
        && let Some(Ok(offer)) = &proposal
    {
        command = Some(Command::Fold { steps: offer.steps.clone(), keep: shown });
    }
    if let Action::Confirming { keep, .. } = &state.action {
        let later = plane.program().steps.len().saturating_sub(*keep);
        let answer = widgets::confirm_dialog(ui, "fold-discard", &text::discard(later), text::DISCARD, text::KEEP);
        command = command.or(answer.map(Command::Answer));
    }

    // The ghost follows the choice of flaps under the pointer.
    let previewed = hovered_flaps.zip(chosen).map(|(count, (draft, _))| propose(&ask(draft, FlapPick::Count(count))));
    let proposal = previewed.or(proposal);
    let (hint, tone) = hint(state, plane, gesture, proposal.as_ref(), shown);
    widgets::hint_line(ui, frame.areas.hint, &hint, tone);
    if let Some(Err(refusal)) = &proposal {
        let font = egui::FontId::proportional(theme::TEXT_BODY);
        let in_hint = ui.painter().layout_no_wrap(hint.clone(), font, theme::INK).size().x <= frame.areas.hint.width();
        let room = if in_hint { Room::Needed } else { Room::Taken };
        reason_card(ui, frame.view, &table, state.tool, refusal, room);
    }

    // The mouse shows what a press would take; a finger has no hover.
    let hover = frame.view.response.hover_pos().filter(|_| !metrics.touch && !gesture.holds_the_pointer());
    let aimed = match gesture {
        Gesture::Dragging { grip, pointer } => reach.grip_at(state.tool, pointer, Some(&grip)),
        Gesture::Chosen(first) => hover.and_then(|at| reach.grip_at(state.tool, at, Some(&first))),
        Gesture::Idle | Gesture::Proposed { .. } => hover.and_then(|at| reach.grip_at(state.tool, at, None)),
    };
    let resting = matches!(state.action, Action::Line(_));
    let mut scene = SceneContent::default();
    if resting {
        draw_guides(&mut scene, &table);
        if !waits {
            draw_grips(&mut scene, &table, state.tool, gesture.first(), aimed);
        }
        if let Some(proposal) = &proposal {
            draw_proposal(&mut scene, &table, proposal, state.kind, frame.view.projection.camera.eye);
        }
    }
    if metrics.touch
        && let Gesture::Dragging { pointer, .. } = gesture
    {
        lens(ui, frame.view, &table, pointer, aimed, proposal.as_ref(), state.kind);
    }

    let lying = flat.map(|flat| Placed { geometry: Arc::clone(flat), pose: table.bench.pose() });
    let (paper, subject) = match state.action {
        Action::Turning(turning) => {
            let share = ease(turning.elapsed / TURN_SECONDS);
            let framed = |steps: usize| {
                let packet = plane.packet_after(steps);
                Bench::new(WORK_SPOT, packet, 1, 1.0).bounds(packet)
            };
            (turned(plane, &turning, share).or(lying), bench::between(framed(turning.from), framed(turning.to), share))
        }
        _ => (lying, table.bench.bounds(packet)),
    };
    scene.paper = paper;
    let camera = CameraRequest::Orbit(Orbit { subject, yaw: YAW, pitch: PITCH, room: ROOM });
    (ScreenOutput { scene, camera, pointer, animating: false, request: None }, command)
}

/// Slow at both ends, as a hand folds.
fn ease(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The paper while it turns: the packet after the later of the two steps,
/// with the folds between them opened by the angle they have reached.
/// `None` if nothing turns, as for a crease, or if the engine cannot show
/// the fold half open; the view then shows the paper as it will lie.
fn turned(plane: &Plane, turning: &Turning, share: f64) -> Option<Placed> {
    let (low, high) = (turning.from.min(turning.to), turning.from.max(turning.to));
    let shut = if turning.to > turning.from { share } else { 1.0 - share };
    let angle = Angle::from_degrees((shut * 180.0).clamp(NEVER_QUITE, 180.0 - NEVER_QUITE));
    let folds = (low..high).filter(|&step| matches!(plane.program().steps.get(step), Some(Step::Fold { .. })));
    let hinges: Vec<HingeAngle> = folds.map(|step| HingeAngle { step, angle }).collect();
    if hinges.is_empty() {
        return None;
    }
    let (packet, flat) = (plane.packet_after(high), plane.flat_after(high)?);
    // The middle of the paper goes from where it was to where it will be.
    let middle = |steps: usize| bench::middle(plane.packet_after(steps));
    let bench = Bench::new(WORK_SPOT, packet, bench::layers(flat), exaggeration(flat))
        .centred_on(middle(turning.from).lerp(middle(turning.to), share));
    let geometry = shape(packet, &Shape { hinges, bends: Vec::new(), orientation: bench.orientation() }).ok()?;
    // A flap that swings under the paper lifts the paper off the bench.
    let corners = geometry.panels().iter().flat_map(|panel| panel.outline());
    let lowest = corners.map(|corner| corner.y).fold(0.0, f64::min);
    Some(Placed { geometry: Arc::new(geometry), pose: bench.pose_lifted_by(-lowest) })
}

/// The panels beside the view, or the open tab of the sheet on a phone.
fn side_panels(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &FoldState,
    plane: &Plane,
    shown: usize,
) -> Option<Command> {
    match frame.areas.panels {
        PanelAreas::Sides { left, right } => {
            // The list first: it grows with every fold, and its rows are
            // what the player presses. The drawing scrolls out below it.
            let from_left = widgets::panel(ui, "fold-left", left, |ui| {
                widgets::panel_title(ui, text::STEPS);
                let command = panels::steps(ui, state, plane, Some(shown));
                widgets::separator(ui);
                widgets::panel_title(ui, text::CREASE_PATTERN);
                panels::crease_pattern(ui, state, plane, shown);
                command
            });
            let from_right = widgets::panel(ui, "fold-right", right, |ui| {
                widgets::panel_title(ui, text::SHEET);
                let command = panels::sheet(ui, state, plane, shown);
                widgets::separator(ui);
                widgets::panel_title(ui, text::BALANCE);
                panels::balance(ui, plane);
                command
            });
            from_left.or(from_right)
        }
        PanelAreas::Sheet { tab, body: Some(body) } => widgets::panel_body(ui, "fold-sheet", body, |ui| match tab {
            FoldTab::Steps => panels::steps(ui, state, plane, Some(shown)),
            FoldTab::Pattern => {
                panels::crease_pattern(ui, state, plane, shown);
                None
            }
            FoldTab::Balance => {
                let command = panels::sheet(ui, state, plane, shown);
                widgets::separator(ui);
                panels::balance(ui, plane);
                command
            }
        }),
        PanelAreas::Sheet { body: None, .. } => None,
    }
}

/// The tool row: the tools while the player chooses a line, and what to do
/// with the line once it waits. Also returns the choice of flaps under the
/// pointer.
fn tool_row(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &FoldState,
    waiting: Option<&Proposal>,
    shown: usize,
) -> (Option<Command>, Option<usize>) {
    let narrow = matches!(frame.areas.panels, PanelAreas::Sheet { .. });
    let mut hovered = None;
    let mut buttons = Vec::new();
    let command = widgets::tool_row(ui, "fold-tools", frame.areas.tool_row, |ui| {
        let mut command = None;
        let mut button = |ui: &mut Ui, id: TestId, label: &str, selected: bool| {
            let response = widgets::tool_button(ui, id, label, selected, true);
            buttons.push(response.rect);
            response
        };
        match waiting {
            Some(Ok(offer)) => {
                let commit = text::commit(state.kind, offer.steps.len());
                if button(ui, TestId::new("fold-commit"), commit, true).on_hover_text(text::COMMIT_TIP).clicked() {
                    command = Some(Command::Fold { steps: offer.steps.clone(), keep: shown });
                }
                if button(ui, TestId::new("fold-cancel"), text::CANCEL, false).clicked() {
                    command = Some(Command::Cancel);
                }
                if state.kind != Kind::Crease
                    && button(ui, TestId::new("fold-flip"), text::OTHER_SIDE, false)
                        .on_hover_text(text::OTHER_SIDE_TIP)
                        .clicked()
                {
                    command = Some(Command::Flip);
                }
                if offer.flaps.legal.len() > 1 {
                    widgets::tool_gap(ui);
                    for &count in &offer.flaps.legal {
                        let label = text::flaps(state.kind, count, offer.flaps.total);
                        let id = TestId::indexed("fold-flaps", count);
                        let response = button(ui, id, &label, count == offer.flaps.chosen);
                        if response.hovered() {
                            hovered = Some(count);
                        }
                        if response.clicked() {
                            command = Some(Command::Flaps(count));
                        }
                    }
                }
            }
            Some(Err(refusal)) => {
                if let Some(line) = refusal.instead
                    && button(ui, TestId::new("fold-nearest"), text::NEAREST, true)
                        .on_hover_text(text::NEAREST_TIP)
                        .clicked()
                {
                    command = Some(Command::Nearest(line));
                }
                if button(ui, TestId::new("fold-cancel"), text::CANCEL, false).clicked() {
                    command = Some(Command::Cancel);
                }
                if button(ui, TestId::new("fold-flip"), text::OTHER_SIDE, false).clicked() {
                    command = Some(Command::Flip);
                }
            }
            None if narrow => {
                let tool = button(ui, TestId::new("tool-menu"), text::tool(state.tool), false);
                if tool.clicked() {
                    let open = state.action == Action::Choosing(Menu::Tool);
                    command = Some(Command::Menu((!open).then_some(Menu::Tool)));
                }
            }
            None => {
                for tool in FoldTool::ALL {
                    let response = button(ui, tool.test_id(), text::tool(tool), state.tool == tool);
                    if response.on_hover_text(text::tool_hint(tool)).clicked() {
                        command = Some(Command::Tool(tool));
                    }
                }
            }
        }
        widgets::tool_gap(ui);
        if narrow {
            let kind = button(ui, TestId::new("kind-menu"), text::kind(state.kind), false);
            if kind.clicked() {
                let open = state.action == Action::Choosing(Menu::Kind);
                command = Some(Command::Menu((!open).then_some(Menu::Kind)));
            }
        } else {
            for kind in Kind::ALL {
                let response = button(ui, kind_id(kind), text::kind(kind), state.kind == kind);
                if response.on_hover_text(text::kind_tip(kind)).clicked() {
                    command = Some(Command::Kind(kind));
                }
            }
            widgets::tool_gap(ui);
        }
        let mut mirror = state.mirror;
        if widgets::toggle(ui, TestId::new("fold-mirror"), text::MIRROR, &mut mirror)
            .on_hover_text(text::MIRROR_TIP)
            .changed()
        {
            command = Some(Command::Mirror(mirror));
        }
        command
    });
    let from_menu = match state.action {
        Action::Choosing(menu) => menu_list(ui, frame, menu, &buttons),
        _ => None,
    };
    (command.or(from_menu), hovered)
}

fn kind_id(kind: Kind) -> TestId {
    TestId::new(match kind {
        Kind::Valley => "direction-valley",
        Kind::Mountain => "direction-mountain",
        Kind::Crease => "direction-crease",
    })
}

/// The list a button of the narrow tool row opens, above the row.
fn menu_list(ui: &mut Ui, frame: &ScreenFrame<'_, FoldTab>, menu: Menu, buttons: &[egui::Rect]) -> Option<Command> {
    let (name, title, labels): (&'static str, &str, Vec<&str>) = match menu {
        Menu::Tool => ("tool-choice", text::TOOL, FoldTool::ALL.iter().map(|&tool| text::tool(tool)).collect()),
        Menu::Kind => ("kind-choice", text::KIND, Kind::ALL.iter().map(|&kind| text::kind(kind)).collect()),
    };
    // The list stands on the hint line, over the button that opened it.
    let height = labels.len() as f32 * widgets::metrics(ui).control_height + theme::TEXT_SMALL + 4.0 * theme::SPACE_1;
    let button = buttons.get(menu as usize).copied().unwrap_or(frame.areas.tool_row);
    let at = Pos2::new(button.left().max(frame.areas.tool_row.left()), frame.areas.hint.top() - height);
    let list = egui::Rect::from_min_size(at, egui::vec2(theme::MENU_WIDTH + 2.0 * theme::SPACE_1, height));
    let choice = widgets::choice_list(ui, name, at, title, &labels);
    let beside = ui.input(|input| {
        input.pointer.any_pressed()
            && input.pointer.press_origin().is_some_and(|at| !list.contains(at) && !button.contains(at))
    });
    match (choice.chosen, menu) {
        (Some(index), Menu::Tool) => FoldTool::ALL.get(index).map(|&tool| Command::Tool(tool)),
        (Some(index), Menu::Kind) => Kind::ALL.get(index).map(|&kind| Command::Kind(kind)),
        (None, _) => beside.then_some(Command::Menu(None)),
    }
}

/// The one line of guidance: what stops the fold, or what to do next.
fn hint(
    state: &FoldState,
    plane: &Plane,
    gesture: Gesture,
    proposal: Option<&Proposal>,
    shown: usize,
) -> (String, Tone) {
    let total = plane.program().steps.len();
    match (gesture, proposal) {
        (_, Some(Err(refusal))) => (text::refusal(&refusal.why, state.tool, refusal.instead.is_some()), Tone::Problem),
        (Gesture::Proposed { .. }, Some(Ok(offer))) => {
            (text::waiting(state.kind, offer.steps.len()).to_owned(), Tone::Guide)
        }
        (Gesture::Dragging { .. }, Some(Ok(_))) => (text::LET_GO.to_owned(), Tone::Guide),
        (Gesture::Dragging { .. }, None) => (text::drag_on(state.tool).to_owned(), Tone::Guide),
        (Gesture::Chosen(_), _) => (text::second(state.tool).to_owned(), Tone::Guide),
        _ => {
            let entries = &state.insight.entries;
            let last = shown.checked_sub(1).and_then(|step| entry_of(entries, step));
            let one_side = last.is_some_and(|at| entries[at].steps.end != shown);
            match fold_problem(state, plane) {
                Some(problem) => (problem, Tone::Problem),
                None if shown < total => {
                    (text::progress(last.map_or(0, |at| at + 1), entries.len(), one_side), Tone::Guide)
                }
                None if total == 0 => (text::first_fold(state.tool).to_owned(), Tone::Guide),
                None => (text::tool_hint(state.tool).to_owned(), Tone::Guide),
            }
        }
    }
}

/// Why the plane does not fold, in the words of the step list: a file that
/// cannot be read, a sheet that is no sheet, or a step that no longer
/// folds, named by its row, where a mirrored pair is one.
pub fn fold_problem(state: &FoldState, plane: &Plane) -> Option<String> {
    let unreadable = matches!(plane.source(), Source { start: Start::Unreadable { .. }, changed: false });
    match plane.fold_failure() {
        Some(FoldFailure::Step { step, error }) if !unreadable => {
            let row = entry_of(&state.insight.entries, *step).map_or(*step, |at| at) + 1;
            Some(text::cannot_fold(row, error))
        }
        Some(_) => shell_text::plane_problem(plane),
        None => shell_text::plane_problem(plane).filter(|_| unreadable),
    }
}

/// Why a line is refused, in a card beside the paper, near the place the
/// engine names: the hint line holds one line, and a phone shows only the
/// start of it.
fn reason_card(ui: &mut Ui, view: &ViewInput, table: &Table<'_>, tool: FoldTool, refusal: &Refusal, room: Room) {
    let middle = |from: DVec2, to: DVec2| (from + to) / 2.0;
    let on_line = refusal.line.as_ref().and_then(|line| across(table, line)).map(|(from, to)| middle(from, to));
    let place = match refusal.at {
        Some(paper_fold::Mark::Point(at)) => Some(at),
        Some(paper_fold::Mark::Segment(from, to)) => Some(middle(from, to)),
        None => on_line,
    };
    let place = place.and_then(|place| table.to_window(view, place)).unwrap_or(view.rect.center());
    let (min, max) = bench::extent(table.packet);
    let corners = [min, DVec2::new(max.x, min.y), max, DVec2::new(min.x, max.y)];
    let corners: Vec<Pos2> = corners.into_iter().filter_map(|corner| table.to_window(view, corner)).collect();
    let paper = if corners.is_empty() {
        egui::Rect::from_center_size(place, egui::Vec2::ZERO)
    } else {
        egui::Rect::from_points(&corners)
    };
    if let Some((within, anchor)) = reason_place(view.rect, paper, place, room) {
        widgets::overlay(ui, "fold-refusal", within, anchor, |ui| {
            widgets::verdict(ui, &text::refusal(&refusal.why, tool, refusal.instead.is_some()), Tone::Problem);
        });
    }
}

/// A side of the paper, as seen in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Above,
    Below,
    Left,
    Right,
}

/// What the card with a reason does in a view with no room beside the
/// paper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Room {
    /// It stays away: the hint line says the whole reason.
    Needed,
    /// It lies on the paper, at the edge of the view: the hint line is too
    /// short for the reason, and it must be readable somewhere.
    Taken,
}

/// Where the card with the reason of a refusal goes: the frame and the
/// anchor `widgets::overlay` asks for. The card lies beside the `paper`,
/// against the side that has room for it and is nearest to the `place` the
/// reason speaks of. Where no side has room, `room` decides: no card, or a
/// card at the edge of the view on the side that lacks the least.
fn reason_place(view: egui::Rect, paper: egui::Rect, place: Pos2, room: Room) -> Option<(egui::Rect, egui::Align2)> {
    use egui::{Align2, Rangef, Rect};
    let width = (REASON_WIDTH + 2.0 * theme::SPACE_4).min(view.width());
    // The overlay keeps `SPACE_4` free inside its frame.
    let gap = REASON_GAP - theme::SPACE_4;
    // How much a side has beyond what the card needs.
    let spare = |side: Side| match side {
        Side::Above => paper.top() - view.top() - REASON_HEIGHT - REASON_GAP,
        Side::Below => view.bottom() - paper.bottom() - REASON_HEIGHT - REASON_GAP,
        Side::Left => paper.left() - view.left() - REASON_WIDTH - REASON_GAP,
        Side::Right => view.right() - paper.right() - REASON_WIDTH - REASON_GAP,
    };
    let away = |side: Side| match side {
        Side::Above => place.y - paper.top(),
        Side::Below => paper.bottom() - place.y,
        Side::Left => place.x - paper.left(),
        Side::Right => paper.right() - place.x,
    };
    let sides = [Side::Above, Side::Below, Side::Left, Side::Right];
    let left = (place.x - width / 2.0).clamp(view.left(), view.right() - width);
    let columns = Rangef::new(left, left + width);
    let beside = sides.into_iter().filter(|&side| spare(side) >= 0.0).min_by(|&a, &b| away(a).total_cmp(&away(b)));
    if let Some(side) = beside {
        return Some(match side {
            Side::Above => (Rect::from_x_y_ranges(columns, view.top()..=paper.top() - gap), Align2::CENTER_BOTTOM),
            Side::Below => (Rect::from_x_y_ranges(columns, paper.bottom() + gap..=view.bottom()), Align2::CENTER_TOP),
            Side::Left => {
                let columns = paper.left() - gap - width..=paper.left() - gap;
                (Rect::from_x_y_ranges(columns, view.y_range()), Align2::RIGHT_CENTER)
            }
            Side::Right => {
                let columns = paper.right() + gap..=paper.right() + gap + width;
                (Rect::from_x_y_ranges(columns, view.y_range()), Align2::LEFT_CENTER)
            }
        });
    }
    if room == Room::Needed {
        return None;
    }
    let nearly = sides.into_iter().max_by(|&a, &b| spare(a).total_cmp(&spare(b)))?;
    Some(match nearly {
        Side::Above => (Rect::from_x_y_ranges(columns, view.y_range()), Align2::CENTER_TOP),
        Side::Below => (Rect::from_x_y_ranges(columns, view.y_range()), Align2::CENTER_BOTTOM),
        Side::Left => (Rect::from_x_y_ranges(view.left()..=view.left() + width, view.y_range()), Align2::LEFT_CENTER),
        Side::Right => {
            (Rect::from_x_y_ranges(view.right() - width..=view.right(), view.y_range()), Align2::RIGHT_CENTER)
        }
    })
}

/// The stretch of `line` over the packet, a little beyond its paper.
fn across(table: &Table<'_>, line: &Line2) -> Option<(DVec2, DVec2)> {
    let (min, max) = bench::extent(table.packet);
    let reach = DVec2::splat(LINE_REACH);
    let (min, max) = (min - reach, max + reach);
    let frame = ConvexPolygon::new(vec![min, DVec2::new(max.x, min.y), max, DVec2::new(min.x, max.y)]).ok()?;
    let (enter, exit) = frame.line_interval(line)?;
    Some((line.at(enter), line.at(exit)))
}

pub fn draw_line(scene: &mut SceneContent, table: &Table<'_>, line: &Line2, pen: Pen) {
    if let Some((from, to)) = across(table, line) {
        scene.polyline(&[table.bench.to_world(from), table.bench.to_world(to)], pen);
    }
}

/// The guide lines that show on top of the packet, in pencil: the renderer
/// draws the paper, not what is marked on it.
fn draw_guides(scene: &mut SceneContent, table: &Table<'_>) {
    for crease in table.packet.creases().iter().filter(|crease| crease.kind == CreaseKind::Guide) {
        let middle = (crease.from + crease.to) / 2.0;
        let Some(place) = table.packet.locate(PaperPoint(middle)) else { continue };
        let on_top = table
            .packet
            .layers_at(place, ViewFrom::Above)
            .first()
            .is_some_and(|top| top.point.0.distance(middle) < 1e-6);
        let ends = table.packet.locate(PaperPoint(crease.from)).zip(table.packet.locate(PaperPoint(crease.to)));
        if let (true, Some((from, to))) = (on_top, ends) {
            scene.polyline(&[table.bench.to_world(from), table.bench.to_world(to)], Pen::PENCIL);
        }
    }
}

/// What the tool can take hold of: dots on the points, a stroke of marker
/// on the edge or point the pointer holds or aims at.
pub fn draw_grips(
    scene: &mut SceneContent,
    table: &Table<'_>,
    tool: FoldTool,
    first: Option<Grip>,
    aimed: Option<Grip>,
) {
    if tool != FoldTool::EdgeToEdge {
        let dots = table.picks.landmarks().iter();
        scene
            .marks
            .extend(dots.map(|anchor| Mark { at: table.bench.to_world(anchor.on_packet), kind: MarkKind::Landmark }));
    }
    for grip in first.into_iter().chain(aimed) {
        match grip {
            Grip::Point(anchor) => {
                scene.marks.push(Mark { at: table.bench.to_world(anchor.on_packet), kind: MarkKind::SnapTarget });
            }
            Grip::Spot(spot) => scene.marks.push(Mark { at: table.bench.to_world(spot), kind: MarkKind::SnapTarget }),
            Grip::Edge(edge) => {
                let ends = [table.bench.to_world(edge.on_packet.0), table.bench.to_world(edge.on_packet.1)];
                scene.polyline(&ends, Pen::MARKER);
                scene.polyline(&ends, Pen::INK);
            }
        }
    }
}

fn pen_of(kind: Kind) -> Pen {
    match kind {
        Kind::Valley => Pen::VALLEY,
        Kind::Mountain => Pen::MOUNTAIN,
        Kind::Crease => Pen::PENCIL,
    }
}

fn middle_of(corners: &[DVec2]) -> DVec2 {
    corners.iter().sum::<DVec2>() / corners.len().max(1) as f64
}

fn ghost(table: &Table<'_>, moving: &[Moved], tone: GhostTone) -> Option<Ghost> {
    let polygons: Vec<Vec<paper_geom::DVec3>> =
        moving.iter().map(|piece| piece.to.iter().map(|&corner| table.bench.to_world(corner)).collect()).collect();
    (!polygons.is_empty()).then_some(Ghost { polygons, tone })
}

/// A fold line with the paper it moves, or a refused one with its reason's
/// place (D18 "Preview before commit").
fn draw_proposal(scene: &mut SceneContent, table: &Table<'_>, proposal: &Proposal, kind: Kind, eye: paper_geom::DVec3) {
    match proposal {
        Ok(offer) => {
            for line in &offer.lines {
                draw_line(scene, table, line, pen_of(kind));
            }
            // An arrow from the largest piece of each fold to where it lands.
            for pieces in &offer.moving {
                let area = |piece: &Moved| ConvexPolygon::new(piece.from.clone()).map_or(0.0, |outline| outline.area());
                if let Some(largest) = pieces.iter().max_by(|a, b| area(a).total_cmp(&area(b))) {
                    let (from, to) = (middle_of(&largest.from), middle_of(&largest.to));
                    scene.arrow(table.bench.to_world(from), table.bench.to_world(to), Pen::INK, eye);
                }
            }
            let moving: Vec<Moved> = offer.moving.iter().flatten().cloned().collect();
            scene.ghost = ghost(table, &moving, GhostTone::Allowed);
        }
        Err(refusal) => {
            if let Some(line) = &refusal.line {
                draw_line(scene, table, line, Pen::PROBLEM);
            }
            if let Some(line) = &refusal.instead {
                draw_line(scene, table, line, Pen::PENCIL);
            }
            match refusal.at {
                Some(paper_fold::Mark::Segment(from, to)) => {
                    scene.polyline(&[table.bench.to_world(from), table.bench.to_world(to)], Pen::PROBLEM);
                }
                Some(paper_fold::Mark::Point(at)) => {
                    for arm in [DVec2::new(CROSS, CROSS), DVec2::new(CROSS, -CROSS)] {
                        scene.polyline(&[table.bench.to_world(at - arm), table.bench.to_world(at + arm)], Pen::PROBLEM);
                    }
                }
                None => {}
            }
            scene.ghost = ghost(table, &refusal.would_move, GhostTone::Refused);
        }
    }
}

/// The magnified view above a finger that drags (D18 "Touch"): the paper
/// around the finger, its points, and the fold line so far.
pub fn lens(
    ui: &Ui,
    view: &ViewInput,
    table: &Table<'_>,
    finger: Pos2,
    aimed: Option<Grip>,
    proposal: Option<&Proposal>,
    kind: Kind,
) {
    let lens = widgets::magnifier(ui, "fold-lens", finger, view.rect);
    let shown = |at: DVec2| table.to_window(view, at);
    let stroke = |from: DVec2, to: DVec2, pen: Pen| {
        if let Some((from, to)) = shown(from).zip(shown(to)) {
            lens.line(from, to, pen);
        }
    };
    for outline in table.picks.outlines() {
        for (from, to) in outline.edges() {
            stroke(from, to, Pen::INK);
        }
    }
    let lines: Vec<(Line2, Pen)> = match proposal {
        Some(Ok(offer)) => offer.lines.iter().map(|line| (*line, pen_of(kind))).collect(),
        Some(Err(refusal)) => refusal.line.iter().map(|line| (*line, Pen::PROBLEM)).collect(),
        None => Vec::new(),
    };
    for (line, pen) in lines {
        if let Some((from, to)) = across(table, &line) {
            stroke(from, to, pen);
        }
    }
    for anchor in table.picks.landmarks() {
        if let Some(at) = shown(anchor.on_packet) {
            lens.mark(at, MarkKind::Landmark);
        }
    }
    match aimed {
        Some(Grip::Point(anchor)) => {
            if let Some(at) = shown(anchor.on_packet) {
                lens.mark(at, MarkKind::SnapTarget);
            }
        }
        Some(Grip::Spot(spot)) => {
            if let Some(at) = shown(spot) {
                lens.mark(at, MarkKind::SnapTarget);
            }
        }
        Some(Grip::Edge(edge)) => stroke(edge.on_packet.0, edge.on_packet.1, Pen::MARKER),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2};

    use super::*;

    /// The card goes to the side of the paper nearest to the place where
    /// it has room. A view with no room has a card only if the reason must
    /// show there, and then at the edge of the view.
    #[test]
    fn the_reason_lies_beside_the_paper_where_the_view_has_room() {
        let view = Rect::from_min_max(pos2(0.0, 0.0), pos2(600.0, 700.0));
        let paper = Rect::from_min_max(pos2(200.0, 200.0), pos2(400.0, 500.0));
        let (above, anchor) = reason_place(view, paper, pos2(300.0, 210.0), Room::Needed).expect("room above");
        assert_eq!(anchor, egui::Align2::CENTER_BOTTOM);
        assert!(above.bottom() < paper.top() && above.center().x == 300.0, "{above:?}");
        let (below, anchor) = reason_place(view, paper, pos2(390.0, 490.0), Room::Needed).expect("room below");
        assert_eq!(anchor, egui::Align2::CENTER_TOP);
        assert!(below.top() > paper.bottom() && view.contains_rect(below), "{below:?}");

        let tall = Rect::from_min_max(pos2(200.0, 20.0), pos2(400.0, 680.0));
        let wide = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 700.0));
        let (right, anchor) = reason_place(wide, tall, pos2(390.0, 300.0), Room::Needed).expect("room on the right");
        assert_eq!(anchor, egui::Align2::LEFT_CENTER);
        assert!(right.left() > tall.right(), "{right:?}");

        assert_eq!(reason_place(view, tall, pos2(300.0, 300.0), Room::Needed), None, "no side has room");
        let (taken, _) = reason_place(view, tall, pos2(300.0, 300.0), Room::Taken).expect("it must show");
        assert!(view.contains_rect(taken), "{taken:?}");
    }
}
