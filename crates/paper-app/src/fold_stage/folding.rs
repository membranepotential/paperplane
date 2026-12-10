//! The Fold step: the flat packet on the bench, the tools that choose a
//! fold line on it, and the fold itself.

use std::sync::Arc;

use egui::{Align2, Key, Modifiers, Pos2, Ui};
use paper_fold::{FoldFailure, HingeAngle, NoPartner, Packet, PlaneGeometry, Shape, Step, ViewFrom, shape};
use paper_geom::{Angle, ConvexPolygon, DVec2, Line2};
use paper_render::{Exaggeration, Pose};

use super::bench::{self, Bench};
use super::gesture::{Gesture, Grip, PointerInput, Reach};
use super::hint::{self, Said};
use super::move_list::{self, FlapsEntry};
use super::panels::{Measured, Walk};
use super::pick::{Anchor, Picks, Ticks};
use super::propose::{
    self, Ask, Choice, Draft, FlapPick, Kind, Move, Moved, Offered, Pick, Proposal, Refusal, Why, choices, moves,
    propose,
};
use super::sight::Asked;
use super::steps::entry_of;
use super::{Action, Command, FoldState, FoldTab, FoldTool, Menu, ROOM, Turn, Turning, Waiting, Way, panels, text};
use crate::plane::{Plane, Source, Start};
use crate::screen::{
    CameraRequest, Ghost, GhostTone, Mark, MarkKind, PanelAreas, Placed, Pointer, SceneContent, ScreenFrame,
    ScreenOutput, ViewInput, WORK_SPOT,
};
use crate::ui::number::{shown_number, typed_number};
use crate::ui::pen::{Dash, Ink, Pen, Weight};
use crate::ui::registry::{self, TestId};
use crate::ui::widgets::{self, Answer, Tone, Unit};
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

/// The width of the card with the measures of a line, in points.
const MEASURE_WIDTH: f32 = 200.0;

/// Half the length of the cross on the place a refusal names, in metres.
const CROSS: f64 = 0.006;

/// The length of the free line that stands for the nearest line the engine
/// offers, in metres. Only its direction matters.
const NEAREST_LINE: f64 = 0.1;

/// The camera of the Fold step: from the near end, like a sheet on a desk.
const YAW: Angle = Angle::from_degrees(0.0);
const PITCH: Angle = Angle::from_degrees(58.0);

/// The mirror line on the paper: a centre line, as in a technical drawing.
const MIRROR_PEN: Pen = Pen::new(Ink::Pencil, Weight::Regular, Dash::DashDot);

/// The outline of moved paper that a tuck or a reverse fold puts under
/// other paper: the ghost lies over everything, so it cannot show that part
/// covered, and this pen marks it as a drawing marks a hidden edge.
const HIDDEN_PEN: Pen = Pen::new(Ink::Pencil, Weight::Regular, Dash::Dashed);

/// How many times thicker than real the renderer draws this paper.
pub fn exaggeration(geometry: &Arc<PlaneGeometry>) -> Exaggeration {
    Placed { geometry: Arc::clone(geometry), pose: Pose::at(WORK_SPOT) }.for_renderer().exaggeration
}

/// What the keys ask for in one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
        // A control the player clicked or tabbed to keeps the keys: the
        // arrows move a slider or the cursor in a field, Enter ends the
        // field. Escape takes the focus away first (egui does), so the next
        // Escape cancels the line.
        if ui.memory(|memory| memory.focused().is_some()) {
            return Keys::default();
        }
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
    pub picks: &'a Picks,
}

impl Table<'_> {
    pub fn to_window(&self, view: &ViewInput, at: DVec2) -> Option<Pos2> {
        view.to_screen(self.bench.to_world(at))
    }
}

/// The question whether the later steps may go, while it is open: its
/// dialog, and the answer if the player gave one in this frame. `None`
/// while no question is open.
fn question(ui: &mut Ui, state: &FoldState, plane: &Plane) -> Option<Option<Answer>> {
    let Action::Confirming { keep, .. } = &state.action else { return None };
    let later = plane.program().steps.len().saturating_sub(*keep);
    Some(widgets::confirm_dialog(ui, "fold-discard", &text::discard(later), text::DISCARD, text::KEEP))
}

/// Draws the Fold step for one frame.
pub fn show(ui: &mut Ui, frame: &ScreenFrame<'_, FoldTab>, state: &mut FoldState, plane: &mut Plane) -> ScreenOutput {
    // The question first: its dialog takes Enter and Escape for itself, and
    // while it is open no other key or control of the step acts.
    let asked = question(ui, state, plane);
    let keys = match asked {
        Some(answer) => {
            if let Some(answer) = answer {
                crate::journal::note::answered(ui.ctx(), "fold-discard", answer);
                state.apply(plane, Command::Answer(answer));
            }
            // What the dialog left of the keys is not for the step behind it.
            let _ = Keys::read(ui);
            Keys::default()
        }
        None => Keys::read(ui),
    };
    if let Some(way) = keys.walk {
        state.apply(plane, Command::Walk(way));
    }
    if keys.cancel {
        match state.action {
            Action::Choosing(_) => state.close_the_list(),
            _ => state.action = Action::default(),
        }
    }
    if let Some(turning) = &mut state.turning {
        turning.elapsed += frame.dt;
        if turning.elapsed >= TURN_SECONDS {
            state.turning = None;
        }
    }
    let shown = state.progress.steps(plane.folded_steps());
    state.sight.refresh(plane, &state.insight, shown, Ticks::Off, state.side);
    let (mut output, command) = draw(ui, frame, state, plane, keys, shown);
    if let Some(command) = command {
        state.apply(plane, command);
        // The frame after a change shows its result.
        output.animating = true;
    }
    // A question asked in this frame shows in this frame. The shell learns
    // of a dialog from the frame before (`registry::record_dialog`), so
    // drawn a frame later it would let the top bar take a press in its
    // first frame.
    if asked.is_none()
        && let Some(Some(answer)) = question(ui, state, plane)
    {
        state.apply(plane, Command::Answer(answer));
    }
    output.animating |= state.turning.is_some();
    output
}

/// The line the view shows as chosen: the one the gesture holds, or the one
/// that waits behind an open list or behind the question.
fn line_shown(action: &Action) -> Gesture<Pick> {
    let waiting = |Waiting { draft, pick }: Waiting| Gesture::Proposed { draft, pick };
    match action {
        Action::Line(gesture) => *gesture,
        Action::Choosing(menu) => menu.waiting().map_or(Gesture::Idle, waiting),
        Action::Confirming { draft, pick, .. } => Gesture::Proposed { draft: *draft, pick: *pick },
        Action::Bending(_) => Gesture::Idle,
    }
}

fn draw(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &mut FoldState,
    plane: &Plane,
    keys: Keys,
    shown: usize,
) -> (ScreenOutput, Option<Command>) {
    let packet = plane.packet_after(shown);
    let flat = plane.flat_after(shown);
    let thicker = flat.map_or(Exaggeration::NONE, exaggeration);
    let picks = Arc::clone(&state.sight.picks);
    let (tool, kind, side) = (state.tool, state.kind, state.side);
    let table = Table {
        packet,
        bench: Bench::new(WORK_SPOT, packet, flat.map(Arc::as_ref), thicker).seen_from(side),
        picks: &picks,
    };
    let metrics = widgets::metrics(ui);
    let narrow = matches!(frame.areas.panels, PanelAreas::Sheet { .. });
    let to_window = |at: DVec2| table.to_window(frame.view, at);
    let on_packet = |at: Pos2| table.bench.pick(&frame.view.ray(at));
    let free_hand = ui.input(|input| input.modifiers.alt);
    let reach =
        Reach { picks: &picks, to_screen: &to_window, on_packet: &on_packet, within: metrics.snap_distance, free_hand };

    // The lists of the narrow tool row belong to it: a window made wide
    // shows the tools side by side.
    if !narrow && matches!(state.action, Action::Choosing(Menu::Tool | Menu::Kind(_))) {
        state.close_the_list();
    }
    // Behind the question the view does not turn. egui's modal layer takes
    // the pointer only some frames after it opens (see `Core::covered`).
    let mut pointer = match state.action {
        Action::Confirming { .. } => Pointer::Screen,
        _ => Pointer::Camera,
    };
    if let Action::Line(gesture) = &mut state.action {
        let input = read_pointer(ui, frame.view);
        *gesture = gesture.after(tool, &input, &reach);
        if gesture.holds_the_pointer() {
            pointer = Pointer::Screen;
        }
        // A press on the paper is taken at once: the paper stops turning.
        if input.pressed.is_some() && gesture.holds_the_pointer() {
            state.turning = None;
        }
    }
    let gesture = line_shown(&state.action);
    let interactive = matches!(state.action, Action::Line(_));
    let mirror = state.mirror.then_some(plane.program().mirror);
    let ask = |draft: Draft, pick: Pick| Ask { packet, picks: &picks, draft, kind, mirror, pick, side };
    let chosen = gesture.draft(tool, &reach);
    let waiting = gesture.waiting().map(|(draft, pick)| Waiting { draft, pick });
    // The engine is asked once about a line: the answer is kept while the
    // line, the move, the flaps, the kind and "Mirror" stay as they are.
    let proposal: Option<Proposal> = chosen.map(|(draft, pick)| {
        state.sight.proposal.get(Asked { draft, pick, kind, mirror }, || propose(&ask(draft, pick))).clone()
    });
    let offered: Vec<Choice> = match (waiting, &proposal) {
        (Some(Waiting { draft, pick }), Some(Ok(offer))) if offer.flaps.total > 1 => {
            let pick = pick.with_flaps(FlapPick::Suggested);
            state.sight.choices.get(Asked { draft, pick, kind, mirror }, || choices(&ask(draft, pick))).clone()
        }
        _ => Vec::new(),
    };
    // Which moves the line that waits can make; a crease makes none.
    let offered_moves: Vec<Offered> = match waiting {
        Some(Waiting { draft, .. }) => {
            let pick = Pick::default();
            state.sight.moves.get(Asked { draft, pick, kind, mirror }, || moves(&ask(draft, pick))).clone()
        }
        None => Vec::new(),
    };

    let asked = waiting.map(|Waiting { draft, pick }| Asked { draft, pick, kind, mirror });
    note_line(ui.ctx(), state, plane, asked, proposal.as_ref(), &offered_moves, shown, narrow);

    let lone = lone_fold(state, plane, proposal.as_ref());
    let mut command = side_panels(ui, frame, state, plane, shown, lone);
    let row = tool_row(ui, frame, state, waiting.zip(proposal.as_ref()), &offered, &offered_moves, shown);
    command = command.or(row.command);
    if keys.commit
        && interactive
        && waiting.is_some()
        && let Some(Ok(offer)) = &proposal
    {
        command = Some(Command::Fold { steps: offer.steps.clone(), keep: shown });
    }
    if let (true, Some(Waiting { draft, .. })) = (interactive, waiting) {
        command = command.or(measure_card(ui, frame.view, &picks, draft, &to_window).map(Command::Line));
    }

    // The ghost follows the choice of flaps or the move under the pointer.
    let previewed = row.hovered.zip(waiting).map(|(pick, Waiting { draft, .. })| {
        state.sight.hovered.get(Asked { draft, pick, kind, mirror }, || propose(&ask(draft, pick))).clone()
    });
    let how = row.hovered.or(chosen.map(|(_, pick)| pick)).unwrap_or_default().how;
    let proposal = previewed.or(proposal);
    let lone = lone_fold(state, plane, proposal.as_ref()).map(|step| state.row_of_step(step));
    let state = &*state;

    // The mouse shows what a press would take; a finger has no hover.
    let hover = frame.view.response.hover_pos().filter(|_| !metrics.touch && !gesture.holds_the_pointer());
    let aimed = match gesture {
        Gesture::Dragging { grip, pointer } => reach.grip_at(tool, pointer, Some(&grip)),
        Gesture::Chosen(first) => hover.and_then(|at| reach.grip_at(tool, at, Some(&first))),
        Gesture::Idle | Gesture::Proposed { .. } => hover.and_then(|at| reach.grip_at(tool, at, None)),
        Gesture::Lost | Gesture::Touched { .. } => None,
    };
    let reason = match &proposal {
        Some(Err(refusal)) => Some(reason(state, refusal, how, &offered_moves, lone, narrow)),
        _ => None,
    };
    let line = hint::line(
        fold_problem(state, plane),
        doing(state, &picks, gesture, aimed, proposal.as_ref(), reason.as_deref(), how, metrics.touch),
        || at_rest(state, plane, aimed, shown, metrics.touch),
        |text| widgets::hint_fits(ui, frame.areas.hint, text),
    );
    widgets::hint_line(ui, frame.areas.hint, &line.text, line.tone);
    if let Some(Err(refusal)) = &proposal {
        // The hint line says the reason. Where it is too short for it, or
        // where the plane's own problem takes it, a card beside the paper
        // says it whole.
        let in_hint = line.doing_whole;
        if !(narrow && in_hint) {
            let room = if in_hint { Room::Needed } else { Room::Taken };
            reason_card(ui, frame.view, &table, reason.as_deref().unwrap_or_default(), refusal, room);
        }
    }

    let mut scene = SceneContent::default();
    if state.turning.is_none() {
        for &(from, to) in &state.sight.guides {
            scene.polyline(&[table.bench.to_world(from), table.bench.to_world(to)], Pen::PENCIL);
        }
        if state.mirror {
            for &(from, to) in &state.sight.mirror {
                scene.polyline(&[table.bench.to_world(from), table.bench.to_world(to)], MIRROR_PEN);
            }
        }
        if interactive && waiting.is_none() {
            draw_grips(&mut scene, &table, tool, gesture.first(), aimed);
        }
        if let Some(proposal) = &proposal {
            draw_proposal(&mut scene, &table, proposal, kind, frame.view.projection.camera.eye);
        }
        if let Some(Waiting { draft, .. }) = waiting {
            for anchor in draft.points() {
                draw_measure(&mut scene, &table, &anchor);
            }
        }
    }
    if metrics.touch
        && let Gesture::Dragging { pointer, .. } = gesture
    {
        lens(ui, frame.view, &table, pointer, aimed, proposal.as_ref(), kind);
    }

    let lying = flat.map(|flat| Placed { geometry: Arc::clone(flat), pose: table.bench.pose() });
    let (paper, subject) = match state.turning {
        Some(Turning { turn: Turn::Fold { from, to }, elapsed }) => {
            let share = ease(elapsed / TURN_SECONDS);
            let framed = |steps: usize| {
                let packet = plane.packet_after(steps);
                Bench::new(WORK_SPOT, packet, None, Exaggeration::NONE).seen_from(side).bounds(packet)
            };
            (turned(plane, from, to, share, side).or(lying), bench::between(framed(from), framed(to), share))
        }
        Some(Turning { turn: Turn::Over, elapsed }) => {
            let (min, max) = bench::extent(packet);
            let pose = table.bench.pose_turning_over(ease(elapsed / TURN_SECONDS), (max.x - min.x) / 2.0);
            (flat.map(|flat| Placed { geometry: Arc::clone(flat), pose }), table.bench.bounds(packet))
        }
        None => (lying, table.bench.bounds(packet)),
    };
    scene.paper = paper;
    let camera = CameraRequest::Orbit(Orbit { subject, yaw: YAW, pitch: PITCH, room: ROOM });
    (ScreenOutput { scene, camera, pointer, animating: false, request: None }, command)
}

/// Notes for the journal what the line that waits comes to: the moves of
/// the list once per line, the move the player chose, and a refusal with
/// the steps the engine was asked for (see `journal::note`). A line that
/// changes under a held pointer, such as by the measure card, is noted
/// when the pointer lets go.
#[allow(clippy::too_many_arguments)]
fn note_line(
    ctx: &egui::Context,
    state: &mut FoldState,
    plane: &Plane,
    asked: Option<Asked>,
    proposal: Option<&Proposal>,
    moves: &[Offered],
    shown: usize,
    narrow: bool,
) {
    use crate::journal::event::{MoveAnswer, RefusedPart};
    use crate::journal::{Noted, Refused, note};
    let Some(asked) = asked else {
        state.journaled = None;
        return;
    };
    if state.journaled == Some(asked) || ctx.input(|input| input.pointer.any_down()) {
        return;
    }
    let before = state.journaled.replace(asked);
    let new_line = before
        .is_none_or(|before| (before.draft, before.kind, before.mirror) != (asked.draft, asked.kind, asked.mirror));
    if new_line {
        let steps = match proposal {
            Some(Ok(offer)) => offer.steps.clone(),
            _ => Vec::new(),
        };
        let moves = moves
            .iter()
            .map(|(how, offered)| MoveAnswer {
                how: move_name(*how),
                grey: offered.as_ref().err().map(|not| text::not_here(not, *how, asked.kind).to_owned()),
                error: offered.as_ref().err().map(|not| format!("{not:?}")),
            })
            .collect();
        note::note(ctx, Noted::LineOffered { at_step: shown, steps, moves });
    } else if before.is_some_and(|before| before.pick.how != asked.pick.how) {
        note::note(ctx, Noted::MoveChosen { how: move_name(asked.pick.how) });
    }
    if let Some(Err(refusal)) = proposal {
        let lone = lone_fold(state, plane, proposal).map(|step| state.row_of_step(step));
        let reason = reason(state, refusal, asked.pick.how, moves, lone, narrow);
        let at = refusal.at.map(|mark| match mark {
            paper_fold::Mark::Point(at) => [at.x, at.y],
            paper_fold::Mark::Segment(from, to) => [(from.x + to.x) / 2.0, (from.y + to.y) / 2.0],
        });
        let part = match refusal.why {
            Why::Fold(_) => RefusedPart::Fold,
            Why::Partner(_) => RefusedPart::MirrorImage,
            Why::NoPartner(_) => RefusedPart::NoMirrorImage,
        };
        let (steps, error) = (refusal.asked.clone(), format!("{:?}", refusal.why));
        let refused = Refused { at_step: shown, part, steps, reason, error, at };
        note::note(ctx, Noted::FoldRefused(refused));
    }
}

/// A move as the journal names it.
fn move_name(how: Move) -> crate::journal::event::MoveName {
    use crate::journal::event::MoveName;
    match how {
        Move::Fold => MoveName::Fold,
        Move::Tuck => MoveName::Tuck,
        Move::Reverse(paper_fold::ReverseWay::Inside) => MoveName::InsideReverse,
        Move::Reverse(paper_fold::ReverseWay::Outside) => MoveName::OutsideReverse,
    }
}

/// Slow at both ends, as a hand folds.
fn ease(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The paper while it turns from the packet after `from` steps to the one
/// after `to`: the packet after the later of the two, with the folds
/// between them opened by the angle they have reached. `None` if nothing
/// turns, as for a crease, or if the engine cannot show the fold half open;
/// the view then shows the paper as it will lie.
fn turned(plane: &Plane, from: usize, to: usize, share: f64, side: ViewFrom) -> Option<Placed> {
    let (low, high) = (from.min(to), from.max(to));
    let shut = if to > from { share } else { 1.0 - share };
    let angle = Angle::from_degrees((shut * 180.0).clamp(NEVER_QUITE, 180.0 - NEVER_QUITE));
    // A tuck opens like a fold (D45); a reverse fold never does.
    let opens = |step: usize| matches!(plane.program().steps.get(step), Some(Step::Fold { .. } | Step::Tuck { .. }));
    let folds = (low..high).filter(|&step| opens(step));
    let hinges: Vec<HingeAngle> = folds.map(|step| HingeAngle { step, angle }).collect();
    if hinges.is_empty() {
        return None;
    }
    let (packet, flat) = (plane.packet_after(high), plane.flat_after(high)?);
    // The middle of the paper goes from where it was to where it will be.
    let middle = |steps: usize| bench::middle(plane.packet_after(steps));
    let bench = Bench::new(WORK_SPOT, packet, Some(flat), exaggeration(flat))
        .seen_from(side)
        .centred_on(middle(from).lerp(middle(to), share));
    let geometry = shape(packet, &Shape { hinges, bends: Vec::new(), orientation: bench.orientation() }).ok()?;
    // A flap that swings under the paper lifts the paper off the bench.
    let lying = bench.pose();
    let corners = geometry.panels().iter().flat_map(|panel| panel.outline());
    let lowest = corners.map(|corner| bench.height_of(lying.transform_point(*corner))).fold(0.0, f64::min);
    Some(Placed { geometry: Arc::new(geometry), pose: bench.pose_lifted_by(-lowest) })
}

/// The step of the fold that keeps "Mirror" from finding the mirror image
/// of the line asked about, if that is why the line is refused.
fn lone_fold(state: &mut FoldState, plane: &Plane, proposal: Option<&Proposal>) -> Option<usize> {
    let not_symmetric = |refusal: &Refusal| matches!(refusal.why, Why::NoPartner(NoPartner::PacketNotSymmetric { .. }));
    match proposal {
        Some(Err(refusal)) if not_symmetric(refusal) => state.sight.lone_fold(plane),
        _ => None,
    }
}

/// The panels beside the view, or the open tab of the sheet on a phone.
/// `lone` is the step of the fold the step list marks as having no mirror
/// image.
fn side_panels(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &FoldState,
    plane: &Plane,
    shown: usize,
    lone: Option<usize>,
) -> Option<Command> {
    match frame.areas.panels {
        PanelAreas::Sides { left, right } => {
            // The list first: it grows with every fold, and its rows are
            // what the player presses. The drawing scrolls out below it.
            let from_left = widgets::panel(ui, "fold-left", left, |ui| {
                widgets::panel_title(ui, text::STEPS);
                let command = panels::steps(ui, state, plane, Some(Walk { shown, lone }));
                widgets::separator(ui);
                widgets::panel_title(ui, text::CREASE_PATTERN);
                panels::crease_pattern(ui, state, plane);
                command
            });
            let from_right = widgets::panel(ui, "fold-right", right, |ui| {
                widgets::panel_title(ui, text::SHEET);
                let command = panels::sheet(ui, state, plane, Measured::Packet(shown));
                widgets::separator(ui);
                widgets::panel_title(ui, text::BALANCE);
                panels::balance(ui, state, plane);
                command
            });
            from_left.or(from_right)
        }
        PanelAreas::Sheet { tab, body: Some(body) } => widgets::panel_body(ui, "fold-sheet", body, |ui| match tab {
            FoldTab::Steps => panels::steps(ui, state, plane, Some(Walk { shown, lone })),
            FoldTab::Pattern => {
                panels::crease_pattern(ui, state, plane);
                None
            }
            FoldTab::Balance => {
                let command = panels::sheet(ui, state, plane, Measured::Packet(shown));
                widgets::separator(ui);
                panels::balance(ui, state, plane);
                command
            }
        }),
        PanelAreas::Sheet { body: None, .. } => None,
    }
}

/// What the tool row asks for, and the choice of flaps or the move under
/// the pointer.
struct Row {
    command: Option<Command>,
    hovered: Option<Pick>,
}

/// The tool row: the tools while the player chooses a line, and what to do
/// with the line once it waits.
///
/// While a fold turns into place the tools take no press and show it: the
/// button "Fold" has just made way for them, and a second click on its
/// place is not meant for the tool that now lies there.
fn tool_row(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &FoldState,
    waiting: Option<(Waiting, &Proposal)>,
    offered: &[Choice],
    moves: &[Offered],
    shown: usize,
) -> Row {
    let narrow = matches!(frame.areas.panels, PanelAreas::Sheet { .. });
    let settled = !matches!(state.turning, Some(Turning { turn: Turn::Fold { .. }, .. }));
    let open = match state.action {
        Action::Choosing(menu) => Some(menu),
        _ => None,
    };
    // The button that opened the list, which stands over it.
    let mut opener = None;
    let command = widgets::tool_row(ui, "fold-tools", frame.areas.tool_row, |ui| {
        let mut command = None;
        let button =
            |ui: &mut Ui, id: TestId, label: &str, selected: bool| widgets::tool_button(ui, id, label, selected, true);
        // The button of the list of moves (D56). On a phone it is "More":
        // the list holds the flaps too, which have no room for a button.
        // Returns the press and, while its list is open, where it stands.
        let moves_button = |ui: &mut Ui, line: Waiting| {
            if moves.is_empty() {
                return (None, None);
            }
            let label = if narrow { text::MORE } else { text::move_name(line.pick.how) };
            let is_open = matches!((open, narrow), (Some(Menu::Moves(_)), _) | (Some(Menu::Flaps(_)), true));
            let response = button(ui, TestId::new("fold-move"), label, is_open).on_hover_text(text::MOVES_TIP);
            let pressed = response.clicked().then_some(Command::Menu((!is_open).then_some(Menu::Moves(line))));
            (pressed, is_open.then_some(response.rect))
        };
        match waiting {
            Some((line, Ok(offer))) => {
                let commit =
                    if narrow { text::commit(state.kind, 1) } else { text::commit(state.kind, offer.steps.len()) };
                if button(ui, TestId::new("fold-commit"), commit, true).on_hover_text(text::COMMIT_TIP).clicked() {
                    command = Some(Command::Fold { steps: offer.steps.clone(), keep: shown });
                }
                if button(ui, TestId::new("fold-cancel"), text::CANCEL, false).clicked() {
                    command = Some(Command::Cancel);
                }
                let other_side = if narrow { text::OTHER_SIDE_SHORT } else { text::OTHER_SIDE };
                if state.kind != Kind::Crease
                    && button(ui, TestId::new("fold-flip"), other_side, false)
                        .on_hover_text(text::OTHER_SIDE_TIP)
                        .clicked()
                {
                    command = Some(Command::Flip);
                }
                if offered.len() > 1 && !narrow {
                    let chosen = text::flaps(offer.flaps.chosen, offer.flaps.total, state.side);
                    let is_open = matches!(open, Some(Menu::Flaps(_)));
                    let flaps = button(ui, TestId::new("fold-flaps"), &chosen, is_open).on_hover_text(text::FLAPS_TIP);
                    if flaps.clicked() {
                        command = Some(Command::Menu((!is_open).then_some(Menu::Flaps(line))));
                    }
                    if is_open {
                        opener = Some(flaps.rect);
                    }
                }
                let (pressed, open_at) = moves_button(ui, line);
                (command, opener) = (pressed.or(command), open_at.or(opener));
            }
            Some((line, Err(refusal))) => {
                let nearest = if narrow { text::NEAREST_SHORT } else { text::NEAREST };
                if let Some(line) = refusal.instead
                    && button(ui, TestId::new("fold-nearest"), nearest, true).on_hover_text(text::NEAREST_TIP).clicked()
                {
                    command = Some(Command::Line(Draft::Free { from: line.point(), to: line.at(NEAREST_LINE) }));
                }
                if button(ui, TestId::new("fold-cancel"), text::CANCEL, false).clicked() {
                    command = Some(Command::Cancel);
                }
                let other_side = if narrow { text::OTHER_SIDE_SHORT } else { text::OTHER_SIDE };
                if button(ui, TestId::new("fold-flip"), other_side, false).clicked() {
                    command = Some(Command::Flip);
                }
                let (pressed, open_at) = moves_button(ui, line);
                (command, opener) = (pressed.or(command), open_at.or(opener));
            }
            None if narrow => {
                let is_open = matches!(open, Some(Menu::Tool));
                let tool = widgets::tool_button(ui, TestId::new("tool-menu"), text::tool(state.tool), is_open, settled);
                if tool.clicked() {
                    command = Some(Command::Menu((!is_open).then_some(Menu::Tool)));
                }
                if is_open {
                    opener = Some(tool.rect);
                }
            }
            None => {
                for tool in FoldTool::ALL {
                    let response =
                        widgets::tool_button(ui, tool.test_id(), text::tool(tool), state.tool == tool, settled);
                    if response.on_hover_text(text::tool_tip(tool)).clicked() {
                        command = Some(Command::Tool(tool));
                    }
                }
            }
        }
        // On a phone a line that waits has the row to itself: its buttons
        // fill it. The kind and "Mirror" are set before the line is chosen.
        if narrow && waiting.is_some() {
            return command;
        }
        widgets::tool_gap(ui);
        if narrow {
            let is_open = matches!(open, Some(Menu::Kind(_)));
            let kind = button(ui, TestId::new("kind-menu"), text::kind(state.kind), is_open);
            if kind.clicked() {
                let line = waiting.map(|(line, _)| line);
                command = Some(Command::Menu((!is_open).then_some(Menu::Kind(line))));
            }
            if is_open {
                opener = Some(kind.rect);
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
    let from_list = open.map(|menu| match (menu, waiting) {
        (Menu::Moves(line), Some((_, proposal))) => {
            let chosen = match proposal {
                Ok(offer) if narrow && offered.len() > 1 => {
                    Some(text::flaps(offer.flaps.chosen, offer.flaps.total, state.side))
                }
                _ => None,
            };
            let flaps = chosen.as_deref().map(|chosen| FlapsEntry { chosen });
            let picked = move_list::show(ui, frame, state, line, opener, moves, flaps);
            Row { command: picked.command, hovered: picked.hovered }
        }
        _ => menu_list(ui, frame, state, menu, opener, offered),
    });
    let (chosen, hovered) = from_list.map_or((None, None), |list| (list.command, list.hovered));
    Row { command: command.or(chosen), hovered }
}

fn kind_id(kind: Kind) -> TestId {
    TestId::new(match kind {
        Kind::Valley => "direction-valley",
        Kind::Mountain => "direction-mountain",
        Kind::Crease => "direction-crease",
    })
}

/// The list a button of the tool row opens, above the row. Test names:
/// `tool-choice-N`, `kind-choice-N`, `flap-choice-N`.
fn menu_list(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &FoldState,
    menu: Menu,
    opener: Option<egui::Rect>,
    offered: &[Choice],
) -> Row {
    let total = offered.iter().map(|choice| choice.run.first + choice.run.count).max().unwrap_or(0);
    let flap_labels: Vec<String> =
        offered.iter().map(|choice| text::flap_choice(choice.run, total, state.side, choice.area)).collect();
    let chosen_flaps = match menu {
        Menu::Flaps(Waiting { pick: Pick { flaps: FlapPick::Run(run), .. }, .. }) => {
            offered.iter().position(|choice| choice.run == run)
        }
        _ => None,
    };
    let (name, title, labels, selected): (&'static str, &str, Vec<&str>, Option<usize>) = match menu {
        Menu::Tool => (
            "tool-choice",
            text::TOOL,
            FoldTool::ALL.iter().map(|&tool| text::tool(tool)).collect(),
            FoldTool::ALL.iter().position(|&tool| tool == state.tool),
        ),
        Menu::Kind(_) => (
            "kind-choice",
            text::KIND,
            Kind::ALL.iter().map(|&kind| text::kind(kind)).collect(),
            Kind::ALL.iter().position(|&kind| kind == state.kind),
        ),
        Menu::Flaps(_) => {
            ("flap-choice", text::FLAPS_TITLE, flap_labels.iter().map(String::as_str).collect(), chosen_flaps)
        }
        // The list of moves is drawn by `move_list`.
        Menu::Moves(_) => return Row { command: None, hovered: None },
    };
    // The list stands on the hint line, over the button that opened it,
    // and inside the window.
    let height = labels.len() as f32 * widgets::metrics(ui).control_height + theme::TEXT_SMALL + 4.0 * theme::SPACE_1;
    let width = theme::MENU_WIDTH + 2.0 * theme::SPACE_1;
    let row = frame.areas.tool_row;
    let button = opener.unwrap_or(row);
    let left = button.left().min(row.right() - width).max(row.left());
    let at = Pos2::new(left, (frame.areas.hint.top() - height).max(frame.view.rect.top()));
    let list = egui::Rect::from_min_size(at, egui::vec2(width, height));
    let choice = widgets::choice_list_with(ui, name, at, title, &labels, selected);
    let beside = ui.input(|input| {
        input.pointer.any_pressed()
            && input.pointer.press_origin().is_some_and(|at| !list.contains(at) && !button.contains(at))
    });
    let command = match (choice.chosen, menu) {
        (Some(index), Menu::Tool) => FoldTool::ALL.get(index).map(|&tool| Command::Tool(tool)),
        (Some(index), Menu::Kind(_)) => Kind::ALL.get(index).map(|&kind| Command::Kind(kind)),
        (Some(index), Menu::Flaps(_)) => offered.get(index).map(|choice| Command::Flaps(choice.run)),
        (Some(_), Menu::Moves(_)) => None,
        (None, _) => beside.then_some(Command::Menu(None)),
    };
    let hovered = match menu {
        Menu::Flaps(line) => {
            let run = choice.hovered.and_then(|index| offered.get(index)).map(|choice| choice.run);
            run.map(|run| line.pick.with_flaps(FlapPick::Run(run)))
        }
        Menu::Tool | Menu::Kind(_) | Menu::Moves(_) => None,
    };
    Row { command, hovered }
}

/// The points of a line that lie at a measure, with their names.
fn measured_points(draft: &Draft) -> Vec<(usize, &'static str, Anchor)> {
    let names = match draft {
        Draft::PointOnto { .. } => [text::MEASURE_MOVING, text::MEASURE_TARGET],
        _ => [text::MEASURE_FIRST, text::MEASURE_SECOND],
    };
    let points = draft.points().into_iter().enumerate();
    points.filter(|(_, anchor)| anchor.measure.is_some()).map(|(end, anchor)| (end, names[end], anchor)).collect()
}

/// The card with the measures of the line that waits: for each of its
/// points that lies at a measure along an edge, a slider along the edge
/// and a field to type the distance in. Returns the line with a measure
/// changed. Test names: `measure-0` and `measure-1` for the sliders,
/// `measure-0-number` and `measure-1-number` for the fields.
fn measure_card(
    ui: &mut Ui,
    view: &ViewInput,
    picks: &Picks,
    draft: Draft,
    to_window: &dyn Fn(DVec2) -> Option<Pos2>,
) -> Option<Draft> {
    let measured = measured_points(&draft);
    if measured.is_empty() {
        return None;
    }
    // The card hides none of the points it sets, where a corner of the
    // view allows it: the points of the line and the ends they are
    // measured from.
    let ends = measured.iter().filter_map(|(_, _, anchor)| anchor.measure.map(|measure| measure.from()));
    let points = draft.points().into_iter().map(|anchor| anchor.on_packet);
    let keep_clear: Vec<Pos2> = points.chain(ends).filter_map(to_window).collect();
    let height = widgets::metrics(ui).control_height;
    let rows = measured.len() as f32;
    let frame = egui::Vec2::splat(2.0 * theme::SPACE_3);
    let with_sliders = egui::vec2(MEASURE_WIDTH, rows * 2.0 * (height + theme::SPACE_2)) + frame;
    // A view less than twice as high as the card has no room for the
    // sliders: the fields alone stay.
    let compact = view.rect.height() < 2.0 * with_sliders.y;
    let size = if compact { egui::vec2(MEASURE_WIDTH, rows * (height + theme::SPACE_2)) + frame } else { with_sliders };
    let corner = card_corner(view.rect.shrink(theme::SPACE_4), size, &keep_clear);
    widgets::overlay_of_width(ui, "fold-measure", view.rect, corner, MEASURE_WIDTH, |ui| {
        let mut changed = None;
        for (end, name, anchor) in measured {
            let Some(measure) = anchor.measure else { continue };
            let mut millimetres = measure.length * 1000.0;
            let range = 0.0..=measure.edge.length() * 1000.0;
            let id = TestId::indexed("measure", end);
            let mut moved = number_field(ui, id.part("number"), name, &mut millimetres, range.clone());
            if !compact {
                moved |= measure_slider(ui, id, &mut millimetres, range);
            }
            if moved {
                let moved = picks.measured(measure.with_length(millimetres / 1000.0));
                changed = Some(draft.with_point(end, moved));
            }
        }
        changed
    })
}

/// A label with a field for a number of millimetres, as in the kit's
/// `number_slider`. It reads what the player types by [`typed_number`],
/// and says so under the field when that is no number; the distance then
/// stays. True if the player changed the number.
fn number_field(
    ui: &mut Ui,
    id: TestId,
    label: &str,
    millimetres: &mut f64,
    range: std::ops::RangeInclusive<f64>,
) -> bool {
    let height = widgets::metrics(ui).control_height;
    let span = (range.end() - range.start()).abs();
    // What the player typed, if the field could not read it.
    let refused: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    let field = ui
        .horizontal(|ui| {
            ui.label(egui::RichText::new(label).color(theme::PENCIL));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().interact_size = egui::vec2(theme::NUMBER_FIELD_WIDTH, height);
                let unit = Unit::Millimetres;
                let field = egui::DragValue::new(millimetres)
                    .range(range)
                    .speed(span / 200.0)
                    .fixed_decimals(unit.decimals())
                    .custom_formatter(|value, _| shown_number(value, unit.decimals()))
                    .suffix(unit.suffix())
                    // A long typed text scrolls inside the field.
                    .clip_text(true)
                    // Read once, when the player is done typing.
                    .update_while_editing(false)
                    .custom_parser(|typed| {
                        let number = typed_number(typed);
                        if number.is_none() {
                            *refused.borrow_mut() = Some(typed.trim().to_owned());
                        }
                        number
                    });
                ui.add(field)
            })
            .inner
        })
        .inner;
    registry::record(ui, id, &field, true);
    // The note stays until the player changes the number or types again.
    let note = field.id.with("refused number");
    if let Some(typed) = refused.into_inner() {
        ui.data_mut(|data| data.insert_temp(note, typed));
    } else if field.changed() || field.gained_focus() {
        ui.data_mut(|data| data.remove_temp::<String>(note));
    }
    if let Some(typed) = ui.data(|data| data.get_temp::<String>(note)) {
        widgets::verdict(ui, &text::not_a_number(&typed), Tone::Problem);
    }
    field.changed()
}

/// The slider under a measure's field, along the whole width of the card.
/// A press on it gives it the keys, so that the arrows move the point
/// along its edge instead of walking through the steps. True if the player
/// moved it.
fn measure_slider(ui: &mut Ui, id: TestId, millimetres: &mut f64, range: std::ops::RangeInclusive<f64>) -> bool {
    let height = widgets::metrics(ui).control_height;
    let slider = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.spacing_mut().interact_size.y = height;
            ui.add(egui::Slider::new(millimetres, range).show_value(false).text(""))
        })
        .inner
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(text::MEASURE_NOTE);
    if slider.clicked() || slider.drag_started() {
        slider.request_focus();
    }
    registry::record(ui, id, &slider, true);
    slider.changed()
}

/// The corner of `room` for a card of `size` points that hides the fewest
/// of the places `keep_clear`: the first of top left, top right, bottom
/// left and bottom right that hides none, else the one that hides fewest.
fn card_corner(room: egui::Rect, size: egui::Vec2, keep_clear: &[Pos2]) -> Align2 {
    let corners = [Align2::LEFT_TOP, Align2::RIGHT_TOP, Align2::LEFT_BOTTOM, Align2::RIGHT_BOTTOM];
    let hidden = |corner: &Align2| {
        let card = corner.align_size_within_rect(size, room).expand(theme::SPACE_2);
        keep_clear.iter().filter(|at| card.contains(**at)).count()
    };
    corners.into_iter().min_by_key(hidden).unwrap_or(Align2::LEFT_TOP)
}

/// The text of a point at a measure along an edge, if `grip` is one.
fn measured(grip: Option<Grip>) -> Option<String> {
    match grip {
        Some(Grip::Point(Anchor { measure: Some(measure), .. })) => Some(text::measured(measure.length)),
        _ => None,
    }
}

/// Why the line shown is refused, and another move that works for it, if
/// one does: a tuck for a fold, the other way for a reverse fold. `how` is
/// the move of the line shown.
fn reason(
    state: &FoldState,
    refusal: &Refusal,
    how: Move,
    moves: &[Offered],
    lone: Option<usize>,
    narrow: bool,
) -> String {
    let why =
        text::refusal(&refusal.why, state.tool, how, refusal.instead.is_some(), lone, |step| state.row_of_step(step));
    let other = match how {
        Move::Fold => Some(Move::Tuck),
        Move::Reverse(way) => Some(Move::Reverse(propose::other_way(way))),
        Move::Tuck => None,
    };
    let works = other.filter(|other| moves.iter().any(|(this, fits)| this == other && fits.is_ok()));
    match works {
        Some(works) => {
            let button = if narrow { text::MORE } else { text::move_name(how) };
            format!("{why} {}", text::instead(works, button))
        }
        None => why,
    }
}

/// What the hint line says about the fold line in the player's hand: a
/// line that waits or is refused, a drag, a first point chosen. `None` at
/// rest. `reason` is why the line shown is refused, and `how` its move.
#[allow(clippy::too_many_arguments)]
fn doing(
    state: &FoldState,
    picks: &Picks,
    gesture: Gesture<Pick>,
    aimed: Option<Grip>,
    proposal: Option<&Proposal>,
    reason: Option<&str>,
    how: Move,
    touch: bool,
) -> Option<Said> {
    let said = match (gesture, proposal) {
        (_, Some(Err(_))) => (reason.unwrap_or_default().to_owned(), Tone::Problem),
        (Gesture::Proposed { .. }, Some(Ok(offer))) => {
            let waits = text::waiting(state.kind, how, offer.steps.len());
            match offer.hidden.is_empty() {
                true => (waits.to_owned(), Tone::Guide),
                false => (format!("{waits} {}", text::DASHED_UNDER), Tone::Guide),
            }
        }
        (Gesture::Dragging { grip: Grip::Spot(from), .. }, Some(Ok(_))) if matches!(aimed, Some(Grip::Spot(to)) if picks.is_square(from, to)) => {
            (text::LET_GO_SQUARE.to_owned(), Tone::Guide)
        }
        (Gesture::Dragging { .. }, Some(Ok(_))) => match measured(aimed) {
            Some(measured) => (format!("{measured} {}", text::LET_GO), Tone::Guide),
            None => (text::LET_GO.to_owned(), Tone::Guide),
        },
        (Gesture::Dragging { grip, .. }, None) => match measured(Some(grip)) {
            Some(measured) => (format!("{measured} {}", text::drag_on(state.tool)), Tone::Guide),
            None => (text::drag_on(state.tool).to_owned(), Tone::Guide),
        },
        (Gesture::Chosen(first), _) => match measured(Some(first)) {
            Some(measured) => (format!("{measured} {}", text::second(state.tool, touch)), Tone::Guide),
            None => (text::second(state.tool, touch), Tone::Guide),
        },
        _ => return None,
    };
    Some(said)
}

/// What the hint line says at rest, on a plane that folds: what the last
/// edit took from the shape, where the walk through the steps stands, or
/// what to do next.
fn at_rest(state: &FoldState, plane: &Plane, aimed: Option<Grip>, shown: usize, touch: bool) -> Said {
    let total = plane.program().steps.len();
    let entries = &state.insight.entries;
    let last = shown.checked_sub(1).and_then(|step| entry_of(entries, step));
    let one_side = last.is_some_and(|at| entries[at].steps.end != shown);
    match state.dropped {
        // What the last edit took from the shape, until the next.
        Some(dropped) => (text::dropped(dropped), Tone::Guide),
        None if shown < total => (text::progress(last.map_or(0, |at| at + 1), entries.len(), one_side), Tone::Guide),
        None if state.side == ViewFrom::Below => (text::TURNED_OVER.to_owned(), Tone::Guide),
        None if total == 0 => (text::first_fold(state.tool, touch), Tone::Guide),
        None => match measured(aimed) {
            Some(measured) => (measured, Tone::Guide),
            None => (text::tool_hint(state.tool, touch), Tone::Guide),
        },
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
        Some(_) => shell_text::plane_problem(plane, |step| state.row_of_step(step)),
        None => shell_text::plane_problem(plane, |step| state.row_of_step(step)).filter(|_| unreadable),
    }
}

/// Why a line is refused, in a card beside the paper, near the place the
/// engine names: the hint line holds one line, and a phone shows only the
/// start of it.
fn reason_card(ui: &mut Ui, view: &ViewInput, table: &Table<'_>, reason: &str, refusal: &Refusal, room: Room) {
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
        widgets::overlay_of_width(ui, "fold-refusal", within, anchor, REASON_WIDTH, |ui| {
            widgets::verdict(ui, reason, Tone::Problem);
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
    // No side has room: the card lies at the edge of the view where it
    // hides the least of the paper.
    let at_edge = |side: Side| match side {
        Side::Above => (Rect::from_x_y_ranges(columns, view.y_range()), Align2::CENTER_TOP),
        Side::Below => (Rect::from_x_y_ranges(columns, view.y_range()), Align2::CENTER_BOTTOM),
        Side::Left => (Rect::from_x_y_ranges(view.left()..=view.left() + width, view.y_range()), Align2::LEFT_CENTER),
        Side::Right => {
            (Rect::from_x_y_ranges(view.right() - width..=view.right(), view.y_range()), Align2::RIGHT_CENTER)
        }
    };
    let hidden = |side: Side| {
        let (within, anchor) = at_edge(side);
        let size = egui::vec2(width - 2.0 * theme::SPACE_4, REASON_HEIGHT);
        let card = anchor.align_size_within_rect(size, within.shrink(theme::SPACE_4)).intersect(paper);
        if card.is_positive() { card.area() } else { 0.0 }
    };
    let least = sides.into_iter().min_by(|&a, &b| hidden(a).total_cmp(&hidden(b)))?;
    Some(at_edge(least))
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
                draw_measure(scene, table, &anchor);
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

/// The measure of a point that lies at one: a stroke of marker along its
/// edge, from the end it is measured from, and a dot on that end.
fn draw_measure(scene: &mut SceneContent, table: &Table<'_>, anchor: &Anchor) {
    if let Some(measure) = anchor.measure {
        let (from, to) = (table.bench.to_world(measure.from()), table.bench.to_world(anchor.on_packet));
        scene.polyline(&[from, to], Pen::MARKER);
        scene.marks.push(Mark { at: from, kind: MarkKind::Landmark });
        scene.marks.push(Mark { at: to, kind: MarkKind::SnapTarget });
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

fn ghost<'a>(table: &Table<'_>, pieces: impl Iterator<Item = &'a Vec<DVec2>>, tone: GhostTone) -> Option<Ghost> {
    let polygons: Vec<Vec<paper_geom::DVec3>> =
        pieces.map(|piece| piece.iter().map(|&corner| table.bench.to_world(corner)).collect()).collect();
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
            // The ghost lies over all paper, so it fills only the moved
            // paper in sight. Where a tuck or a reverse fold puts the flap
            // under other paper, a dashed outline says so.
            scene.ghost = ghost(table, offer.in_sight.iter(), GhostTone::Allowed);
            for outline in &offer.hidden {
                let corners: Vec<paper_geom::DVec3> = outline.iter().map(|&at| table.bench.to_world(at)).collect();
                if let Some(&first) = corners.first() {
                    scene.polyline(&[corners.as_slice(), &[first]].concat(), HIDDEN_PEN);
                }
            }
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
            scene.ghost = ghost(table, refusal.would_move.iter().map(|piece| &piece.to), GhostTone::Refused);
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
