//! The Fold step: the flat packet on the bench, the tools that choose a
//! fold line on it, and the fold itself.
//!
//! This module holds the frame: `show`, `draw`, the question about later
//! steps, the fold that turns into place and the side panels. Its parts:
//! `input` reads the keys and the pointer, `scene` draws into the 3D view
//! and the lens, `aligning` does all three for the tool "Align" (D112),
//! `wording` says what the hint line and a refusal say,
//! `notes` notes the line for the journal, and `tool_row`, `measure_card`
//! and `reason_card` draw what their names say. The Shape step uses
//! `input` and `scene` too, through the re-exports below.

mod aligning;
mod input;
mod measure_card;
mod notes;
mod reason_card;
mod scene;
mod spines;
mod tool_row;
mod wording;

use std::sync::Arc;

use egui::{Pos2, Ui};
use paper_fold::{HingeAngle, Packet, Shape, Step, ViewFrom, shape};
use paper_geom::{Angle, DVec2};
use paper_render::Exaggeration;

pub use input::{Keys, pressed_anew, read_pointer};
use measure_card::measure_card;
use notes::note_line;
use reason_card::reason_card;
pub use scene::{Aim, Table, draw_grips, exaggeration, lens};
use scene::{draw_measure, draw_proposal};
pub use spines::spines_of;
use tool_row::{Row, tool_row};
pub use wording::fold_problem;
use wording::{at_rest, doing, lone_fold, reason};

use super::align::{Aligning, Hand};
use super::bench::{self, Bench};
use super::carry::{self, Carry, Landings, Lands};
use super::gesture::{Gesture, Grip, Reach};
use super::hint;
use super::panels::{Measured, Walk};
use super::pattern_view::{self, PatternView};
use super::pick::Ticks;
use super::propose::{Ask, Choice, Draft, FlapPick, Offered, Pick, Proposal, choices, moves, propose};
use super::sight::{Asked, Sight};
use super::tools;
use super::{Action, Command, FoldState, FoldTab, FoldTool, Menu, ROOM, Turn, Turning, Waiting, panels, text};
use crate::plane::Plane;
use crate::screen::{
    CameraRequest, Mark, MarkKind, PanelAreas, Placed, Pointer, SceneContent, ScreenFrame, ScreenOutput, WORK_SPOT,
};
use crate::ui::pen::{Dash, Ink, Pen, Weight};
use crate::ui::widgets::{self, Answer};
use crate::view::Orbit;

/// How long a fold takes to turn into place, in seconds (D18 "Motion").
pub const TURN_SECONDS: f64 = 0.4;

/// A fold is shown no nearer to fully open or fully shut than this, in
/// degrees: at the ends the engine lays the paper flat by other rules.
const NEVER_QUITE: f64 = 1.0;

/// The camera of the Fold step: from the near end, like a sheet on a desk.
const YAW: Angle = Angle::from_degrees(0.0);
const PITCH: Angle = Angle::from_degrees(58.0);

/// The mirror line on the paper: a centre line, as in a technical drawing.
pub(super) const MIRROR_PEN: Pen = Pen::new(Ink::Pencil, Weight::Regular, Dash::DashDot);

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
            let _ = Keys::read(ui, state.pattern);
            Keys::default()
        }
        None => Keys::read(ui, state.pattern),
    };
    if let Some(way) = keys.walk {
        state.apply(plane, Command::Walk(way));
    }
    if keys.cancel {
        match (state.pattern, &state.action) {
            (PatternView::Large { .. }, _) => state.pattern = PatternView::InPanel,
            (_, Action::Choosing(_)) => state.close_the_list(),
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
        Action::Bending(_) | Action::Aligning(_) => Gesture::Idle,
    }
}

fn draw(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &mut FoldState,
    plane: &Plane,
    mut keys: Keys,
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
    let reach = Reach {
        picks: &picks,
        to_screen: &to_window,
        on_packet: &on_packet,
        within: metrics.snap_distance,
        free_hand,
        layer: None,
    };

    // Behind the question the view does not turn. egui's modal layer takes
    // the pointer only some frames after it opens (see `Core::covered`).
    let mut pointer = match state.action {
        Action::Confirming { .. } => Pointer::Screen,
        _ => Pointer::Camera,
    };
    // A mouse that moved over the view in this frame: the strong line of
    // "Align" follows it, and stays where a key put it while it rests.
    let moved = ui.input(|input| input.pointer.is_moving());
    let hover_moved = frame.view.response.hover_pos().filter(|_| moved && !metrics.touch);
    let mirror = state.mirror.then_some(plane.program().mirror);
    let ask = |draft: Draft, pick: Pick| Ask { packet, picks: &picks, draft, kind, mirror, pick, side };
    // The spines a reverse fold or a squash of the line that waits can open
    // at, where the engine names several (D113). A press on one is the
    // spine's, not a new line's.
    let spines = match &state.action {
        Action::Line(Gesture::Proposed { draft, pick }) if pick.how.opens_at_a_spine() => {
            let (draft, open) = (*draft, Pick::of(pick.how).with_flaps(pick.flaps));
            let asked = Asked { draft, pick: open, kind, mirror };
            state.sight.spines.get(asked, || spines_of(&propose(&ask(draft, open)), packet)).clone()
        }
        _ => Vec::new(),
    };
    let dot_at = |at: Pos2| spines::at(&spines, &to_window, metrics.snap_distance, at);
    let mut input = read_pointer(ui, frame.view);
    if input.pressed.is_some_and(|at| dot_at(at).is_some()) {
        input.pressed = None;
    }
    let mut align_command = None;
    let holds = match &mut state.action {
        Action::Line(gesture) if tool != FoldTool::Align => {
            let before = *gesture;
            *gesture = gesture.after(tool, &input, &reach);
            let draft = match before {
                Gesture::Dragging { grip, pointer } if input.released && !input.cancelled => {
                    let carry = reach.carried(tool, &grip, pointer);
                    carry.and_then(|carry| {
                        Some(landed(&mut state.sight, &reach, packet, carry, pointer)?.1.draft(carry.moving))
                    })
                }
                _ => None,
            };
            // A point carried onto a line and let go there leaves its line
            // waiting for "Fold", as every line does (D121).
            if let Some(draft) = draft {
                *gesture = Gesture::Proposed { draft, pick: Pick::default() };
            }
            gesture.holds_the_pointer().then_some(input)
        }
        Action::Line(_) | Action::Aligning(_) if tool == FoldTool::Align => {
            let before = std::mem::take(&mut state.action);
            // Enter takes the strong line of a pair; it folds nothing yet.
            let choosing = matches!(before, Action::Aligning(Aligning::Choosing(_)));
            let (after, command) =
                aligning::after(before, &input, &reach, packet, hover_moved, keys.commit, metrics.touch);
            keys.commit &= !choosing;
            state.action = after;
            align_command = command;
            match &state.action {
                Action::Aligning(aligning) if aligning.holds_the_pointer() => Some(input),
                _ => None,
            }
        }
        // A line of "Align" under way ends with its tool.
        Action::Aligning(_) => {
            state.action = Action::default();
            None
        }
        _ => None,
    };
    if let Some(input) = holds {
        pointer = Pointer::Screen;
        // A press on the paper is taken at once: the paper stops turning.
        if input.pressed.is_some() {
            state.turning = None;
        }
    }
    let gesture = line_shown(&state.action);
    let interactive = matches!(state.action, Action::Line(_));
    // The point a drag carries onto a line, where it lands, and the line.
    let carrying = match gesture {
        Gesture::Dragging { grip, pointer } => reach.carried(tool, &grip, pointer).and_then(|carry| {
            let (landings, lands) = landed(&mut state.sight, &reach, packet, carry, pointer)?;
            Some((carry, lands, landings))
        }),
        _ => None,
    };
    let snaps = snaps_of(carrying.as_ref());
    let chosen = carrying
        .as_ref()
        .map(|(carry, lands, _)| (lands.draft(carry.moving), Pick::default()))
        .or_else(|| gesture.draft(tool, &reach))
        .or_else(|| aligning::strong(&state.action));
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
    note_line(ui.ctx(), state, plane, asked, proposal.as_ref(), &offered_moves, shown);

    let lone = lone_fold(state, plane, proposal.as_ref());
    let mut command = side_panels(ui, frame, state, plane, shown, lone).or(align_command);
    // The large crease pattern lies over the view and its rows (row 100).
    let row = match state.pattern {
        PatternView::Large { .. } => {
            let command = pattern_view::show(ui, frame.view.rect, state, plane);
            Row { command, hovered: None, detail: None, told: None, free: egui::Rect::NOTHING }
        }
        PatternView::InPanel => {
            tool_row(ui, frame, state, waiting.zip(proposal.as_ref()), &offered, &offered_moves, shown, keys)
        }
    };
    let large = row.free == egui::Rect::NOTHING;
    command = command.or(row.command);
    if keys.commit
        && interactive
        && waiting.is_some()
        && let Some(Ok(offer)) = &proposal
    {
        command = Some(Command::Fold { steps: offer.steps.clone(), keep: shown });
    }
    if let (true, false, Some(Waiting { draft, .. })) = (interactive, large, waiting) {
        command = command.or(measure_card(ui, row.free, &picks, draft, &to_window).map(Command::Line));
    }

    // The ghost follows the choice of flaps or the move under the pointer.
    let hovered = row.hovered;
    let previewed = hovered.zip(waiting).map(|(pick, Waiting { draft, .. })| {
        state.sight.hovered.get(Asked { draft, pick, kind, mirror }, || propose(&ask(draft, pick))).clone()
    });
    if interactive && let Some(Waiting { pick, .. }) = waiting {
        // The spine selected is the one the line opens at; the view
        // previews it, and the dots and arrow keys change it (D113).
        let folds = match &proposal {
            Some(Ok(offer)) => Some(offer.steps.as_slice()),
            _ => None,
        };
        let pressed = input.clicked.and_then(dot_at);
        let hovered = hover_moved.and_then(dot_at);
        // While the list of moves is open, the arrow keys go through it.
        let walk = keys.walk.filter(|_| !matches!(state.action, Action::Choosing(Menu::Moves(_))));
        let selecting =
            spines::command(&spines, pick.spine(), pressed.as_deref(), walk, hovered.as_deref(), folds, shown);
        command = command.or(selecting);
    }
    let how = hovered.or(chosen.map(|(_, pick)| pick)).unwrap_or_default().how;
    let proposal = previewed.or(proposal);
    let lone = lone_fold(state, plane, proposal.as_ref()).map(|step| state.row_of_step(step));
    let state = &*state;

    // The mouse shows what a press would take; a finger has no hover.
    let hover = frame.view.response.hover_pos().filter(|_| !metrics.touch && !gesture.holds_the_pointer());
    let under_way = match &state.action {
        Action::Aligning(aligning) => Some(aligning),
        _ => None,
    };
    let aimed = match (under_way, gesture) {
        (Some(aligning), _) => aligning::aimed(aligning, &reach, hover),
        // The line a point is carried onto is marked, not a point on it.
        (None, Gesture::Dragging { .. }) if carrying.is_some() => {
            carrying.as_ref().map(|(carry, ..)| Grip::Edge(carry.onto))
        }
        (None, Gesture::Dragging { grip, pointer }) => reach.grip_at(tool, pointer, Some(&grip)),
        (None, Gesture::Chosen(first)) => hover.and_then(|at| reach.grip_at(tool, at, Some(&first))),
        (None, Gesture::Idle | Gesture::Proposed { .. }) => hover.and_then(|at| reach.grip_at(tool, at, None)),
        (None, Gesture::Lost | Gesture::Touched { .. }) => None,
    };
    let reason = match &proposal {
        Some(Err(refusal)) => Some(reason(state, refusal, how, &offered_moves, lone)),
        _ => None,
    };
    // The tools stand over the view (D88): the hint line has the bottom
    // bar to itself.
    let hint_place = hint_place(frame);
    // The list of moves with one line per entry puts the second line of
    // one here (D113).
    let doing = row
        .detail
        .map(|detail| (detail.to_owned(), widgets::Tone::Guide))
        .or_else(|| match under_way {
            Some(aligning) => aligning::doing(aligning, proposal.as_ref(), metrics.touch),
            None => None,
        })
        .or_else(|| match (&carrying, &proposal) {
            (Some((carry, lands, landings)), Some(Ok(offer))) => {
                let (ends, paper) = (carry.onto.ends, packet.paper());
                let crease = !paper.on_sheet_edge(ends.0.0, ends.1.0);
                let through = match lands {
                    Lands::Snapped(landing) => Some(landing.kind),
                    Lands::Slid(_) => None,
                };
                let button = text::commit(kind, offer.both_sides);
                Some((text::carry_lands(landings.corner, crease, through, kind, button), widgets::Tone::Guide))
            }
            _ => None,
        })
        .or_else(|| doing(state, &picks, gesture, aimed, proposal.as_ref(), reason.as_deref(), how, metrics.touch));
    // Why an off button that was pressed is off (row 115).
    let doing = tools::with_told(doing, row.told.clone());
    // While its line is chosen again, the step's problem is what the player
    // is mending: the hint line says how, not the problem again.
    let mending = matches!(under_way, Some(Aligning::Choosing(choice)) if choice.again.is_some());
    let line = hint::line(
        fold_problem(state, plane).filter(|_| !mending),
        doing,
        || at_rest(state, plane, aimed, shown, metrics.touch),
        |text| widgets::hint_fits(ui, hint_place, text),
    );
    widgets::hint_line(ui, hint_place, &line.text, line.tone);
    if let Some(Err(refusal)) = &proposal {
        // The hint line says the reason. A card near its place says it too,
        // on a phone only where the hint line is too short for it or the
        // plane's own problem takes it.
        let in_hint = line.doing_whole;
        if !(large || narrow && in_hint) {
            reason_card(ui, frame.view, row.free, &table, reason.as_deref().unwrap_or_default(), refusal);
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
        if let Some(aligning) = under_way {
            aligning::draw(&mut scene, &table, aligning, aimed);
        }
        spines::draw(&mut scene, &table, &spines);
        let marks = snaps.iter().map(|at| Mark { at: table.bench.to_world(*at), kind: MarkKind::SnapTarget });
        scene.marks.extend(marks);
        spines::label(ui, frame.view.rect, &to_window, &spines);
        if let Some(proposal) = &proposal {
            let draft = chosen.map(|(draft, _)| draft);
            draw_proposal(&mut scene, &table, proposal, draft, kind, frame.view.projection.camera.eye);
        }
        if let Some(Waiting { draft, .. }) = waiting {
            for anchor in draft.points() {
                draw_measure(&mut scene, &table, &anchor);
            }
        }
    }
    let finger = match (gesture, under_way.and_then(Aligning::hand)) {
        (Gesture::Dragging { pointer, .. }, _) | (_, Some(Hand::Down { pointer, .. })) => Some(pointer),
        _ => None,
    };
    if metrics.touch
        && let Some(finger) = finger
    {
        lens(ui, frame.view, &table, finger, Aim { grip: aimed, snaps: &snaps }, proposal.as_ref(), kind);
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
    let rows_height = if large { 0.0 } else { row.free.top() - frame.view.rect.top() };
    let orbit = Orbit { subject, yaw: YAW, pitch: PITCH, room: ROOM };
    let camera =
        CameraRequest::Orbit(tools::framed_between(orbit, frame.view.rect, rows_height, tools::grip_reach(ui, frame)));
    (ScreenOutput { scene, camera, pointer, animating: false, request: None }, command)
}

/// The landings of `carry`, kept while it stays the same, and where the
/// point lands with the pointer at `pointer` (D121).
fn landed(
    sight: &mut Sight,
    reach: &Reach<'_>,
    packet: &Packet,
    carry: Carry,
    pointer: Pos2,
) -> Option<(Landings, Lands)> {
    let landings = sight.landings.get(carry, || carry::landings(packet, reach.picks, carry));
    let on_packet = (reach.on_packet)(pointer)?;
    let lands = carry::lands(&landings.all, reach.picks, carry, reach.to_screen, pointer, on_packet, reach.within)?;
    Some((landings.clone(), lands))
}

/// The places a carried point snaps to, each a `marker` dot: every
/// landing, where the point lands, and, once it snapped, the corner or
/// crease end the fold runs through (D121). Empty without a carry.
fn snaps_of(carrying: Option<&(Carry, Lands, Landings)>) -> Vec<DVec2> {
    let Some((_, lands, landings)) = carrying else { return Vec::new() };
    let through = match lands {
        Lands::Snapped(landing) => Some(landing.through),
        Lands::Slid(_) => None,
    };
    landings.all.iter().map(|landing| landing.at).chain([lands.at()]).chain(through).collect()
}

/// Where the hint line stands: the whole bottom bar, the tool row's part
/// of it too, which the free rows over the view leave empty (D88).
pub fn hint_place(frame: &ScreenFrame<'_, FoldTab>) -> egui::Rect {
    frame.areas.hint.union(frame.areas.tool_row)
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
                command.or(panels::crease_pattern(ui, state, plane))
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
            FoldTab::Pattern => panels::crease_pattern(ui, state, plane),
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
