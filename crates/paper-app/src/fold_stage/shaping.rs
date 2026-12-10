//! The Shape step: opening folds into wings and a keel, and bending
//! corners (D18 "Shaping").
//!
//! A fold that can open has a slider for its angle: 180° is pressed flat,
//! as folded. The two folds of a mirrored pair share one slider until the
//! player takes them apart. A bend is a slight fold along a new line; the
//! player draws that line on the packet laid flat, between two points of
//! its edges.
//!
//! A change the engine refuses is not made: the control keeps its last
//! value that works, and says why it goes no further.

use std::sync::Arc;

use egui::{Key, Modifiers, Pos2, Ui};
use paper_fold::{
    Bend, Direction, FoldError, FoldProgram, HingeAngle, LineSpec, Location, MirrorLine, NoPartner, Orientation,
    Packet, PaperPoint, PlaneGeometry, Shape, ShapeError, Up, ViewFrom, flaps, fold_step, partner_bend, preview_step,
    resolve_line, shape,
};
use paper_geom::{Angle, ConvexPolygon, DVec2, DVec3, Line2};
use paper_render::Pose;

use super::bench::{self, Bench};
use super::folding::{self, Table, exaggeration, read_pointer};
use super::gesture::{Gesture, Reach};
use super::pick::{Picks, Ticks};
use super::propose::{Draft, FlapPick, Flaps, Kind, Moved, flap_choice, halves_lie_on_each_other, left_of};
use super::steps::{Drag, Opening, entry_of};
use super::{Action, Command, FoldState, FoldTab, FoldTool, ROOM, ShapeControl, ShapeRefusal, panels, text};
use crate::plane::{FlightReady, Plane};
use crate::screen::{
    CameraRequest, Ghost, GhostTone, PanelAreas, Placed, Pointer, SceneContent, ScreenFrame, ScreenOutput,
};
use crate::ui::pen::Pen;
use crate::ui::registry::TestId;
use crate::ui::text as shell_text;
use crate::ui::widgets::{self, Tone, Unit};
use crate::view::{Bounds, Orbit};

/// The shaped plane hangs at hip height, near where it was folded.
pub const SHAPE_SPOT: DVec3 = DVec3::new(1.2, 0.7, 0.0);
/// The size the camera assumes for paper that cannot be shown: a sheet.
const SHEET_RADIUS: f64 = 0.18;
/// The camera on the shaped plane: from the front left.
const YAW: Angle = Angle::from_degrees(-38.0);
const PITCH: Angle = Angle::from_degrees(22.0);
/// The camera on the packet laid flat for a bend line: from above the tail.
const FLAT_YAW: Angle = Angle::from_degrees(0.0);
const FLAT_PITCH: Angle = Angle::from_degrees(58.0);

/// A fold pressed flat, in degrees: no hinge.
const SHUT: f64 = 180.0;
/// How far a corner bends either way, in degrees.
const BEND_LIMIT: f64 = 45.0;
/// The angle of a bend when it is made.
const NEW_BEND: Angle = Angle::from_degrees(5.0);
/// Half the length of the cross on the place a refusal names, in metres.
const CROSS: f64 = 0.006;

/// The tool that draws a bend line: through two points.
const BEND_TOOL: FoldTool = FoldTool::TwoPoints;

/// The angle of the fold at `step`, in degrees: 180 if the shape leaves it shut.
pub fn angle_of(program: &FoldProgram, step: usize) -> f64 {
    program.shape.hinges.iter().find(|hinge| hinge.step == step).map_or(SHUT, |hinge| hinge.angle.degrees())
}

/// The program with the folds at `steps` opened to `degrees`. A fold at
/// 180° has no hinge. If the set of opened folds changes, the plane's nose
/// is found again.
pub fn with_hinges(program: &FoldProgram, steps: &[usize], degrees: f64) -> FoldProgram {
    let degrees = degrees.round().clamp(0.0, SHUT);
    let mut changed = program.clone();
    changed.shape.hinges.retain(|hinge| !steps.contains(&hinge.step));
    if degrees < SHUT {
        let angle = Angle::from_degrees(degrees);
        changed.shape.hinges.extend(steps.iter().map(|&step| HingeAngle { step, angle }));
    }
    changed.shape.hinges.sort_by_key(|hinge| hinge.step);
    let opened = |program: &FoldProgram| program.shape.hinges.iter().map(|hinge| hinge.step).collect::<Vec<_>>();
    if opened(&changed) == opened(program) { changed } else { with_its_nose_found(changed) }
}

/// The angle of a bend with its direction as a sign: a valley bend, which
/// lifts the corner toward the viewer of the flat packet, is positive.
pub fn signed_angle(bend: &Bend) -> f64 {
    match bend.direction {
        Direction::Valley => bend.angle.degrees(),
        Direction::Mountain => -bend.angle.degrees(),
    }
}

fn other_way(direction: Direction) -> Direction {
    match direction {
        Direction::Valley => Direction::Mountain,
        Direction::Mountain => Direction::Valley,
    }
}

/// The program with the bends at `bends` bent to the signed angle
/// `degrees` of the first of them. A partner that bends the other way
/// keeps doing so.
pub fn with_bend_angle(program: &FoldProgram, bends: &[usize], degrees: f64) -> FoldProgram {
    let degrees = degrees.round().clamp(-BEND_LIMIT, BEND_LIMIT);
    let mut changed = program.clone();
    let Some(first) = bends.first().and_then(|&bend| changed.shape.bends.get(bend)) else { return changed };
    let wanted = if degrees < 0.0 { Direction::Mountain } else { Direction::Valley };
    let turns = first.direction != wanted;
    for &bend in bends {
        if let Some(bend) = changed.shape.bends.get_mut(bend) {
            bend.angle = Angle::from_degrees(degrees.abs());
            if turns {
                bend.direction = other_way(bend.direction);
            }
        }
    }
    changed
}

/// The program with its nose and its upper side found from its folds.
///
/// A program must say where the nose of the plane is. For a plane the
/// player folds, the screen says it:
///
/// - The plane has a keel if the first fold that opens was made while the
///   two halves of the sheet lay on each other. Its axis is the line of
///   that fold, the root of the wings. The nose is the half of the packet
///   along the axis where more layers lie on each other: paper planes are
///   folded thick in front. (The centre of mass does not tell: a dart's
///   lies behind the middle of its length.) Up is the side of the axis the
///   wing was folded from, away from the keel.
/// - Any other program keeps the axis it has.
pub fn with_its_nose_found(mut program: FoldProgram) -> FoldProgram {
    if let Some(orientation) = orientation_of(&program) {
        program.shape.orientation = orientation;
    }
    program
}

fn orientation_of(program: &FoldProgram) -> Option<Orientation> {
    let root = program.shape.hinges.iter().map(|hinge| hinge.step).min()?;
    let mut packet = Packet::unfolded(program.paper).ok()?;
    let mut before = None;
    for (at, step) in program.steps.iter().enumerate() {
        if at == root {
            before = Some(packet.clone());
        }
        packet = fold_step(&packet, step).ok()?;
    }
    let before = before.filter(|before| halves_lie_on_each_other(before, &program.mirror))?;
    let fold = preview_step(&before, program.steps.get(root)?).ok()?.line.line;
    // Two points of the paper on the fold line: the ends of its longest
    // stretch on one facet.
    let stretches = before.facets().iter().filter_map(|facet| {
        let (enter, exit) = facet.packet_outline().line_interval(&fold)?;
        Some((facet, enter, exit))
    });
    let (facet, enter, exit) = stretches.max_by(|a, b| (a.2 - a.1).total_cmp(&(b.2 - b.1)))?;
    let on_paper = |along: f64| PaperPoint(facet.placement.inverse().apply(fold.at(along)));
    let (a, b) = (on_paper(enter), on_paper(exit));

    // On the finished packet: the nose is the end where more layers lie.
    let axis = Line2::through(packet.locate(a)?, packet.locate(b)?)?;
    let (tail, nose) = if thicker_toward_the_end(&packet, &axis) { (a, b) } else { (b, a) };

    // The wing lay on the left of its fold line before it was folded.
    let toward_nose = before.locate(nose)? - before.locate(tail)?;
    let up = if toward_nose.perp().dot(fold.left_normal()) > 0.0 { Up::LeftOfAxis } else { Up::RightOfAxis };
    Some(Orientation { axis: LineSpec::Through(tail, nose), up })
}

/// How many places across and along a packet are asked for their layers.
const SAMPLES: usize = 32;

/// True if the half of the packet toward the end of `axis` holds more
/// layers on average than the half toward its start.
fn thicker_toward_the_end(packet: &Packet, axis: &Line2) -> bool {
    let (min, max) = bench::extent(packet);
    let places = (0..SAMPLES * SAMPLES).map(|at| {
        let share = DVec2::new((at % SAMPLES) as f64 + 0.5, (at / SAMPLES) as f64 + 0.5) / SAMPLES as f64;
        min + (max - min) * share
    });
    let covered: Vec<(f64, usize)> = places
        .map(|place| (axis.param(place), packet.layers_at(place, ViewFrom::Above).len()))
        .filter(|(_, layers)| *layers > 0)
        .collect();
    let along = || covered.iter().map(|(along, _)| *along);
    let middle = (along().fold(f64::INFINITY, f64::min) + along().fold(f64::NEG_INFINITY, f64::max)) / 2.0;
    let mean = |end: bool| {
        let (layers, places) = covered
            .iter()
            .filter(|(along, _)| (*along >= middle) == end)
            .fold((0usize, 0u32), |(layers, places), (_, here)| (layers + here, places + 1));
        layers as f64 / f64::from(places.max(1))
    };
    mean(true) >= mean(false)
}

/// A bend that can be made.
#[derive(Debug, Clone, PartialEq)]
pub struct BendOffer {
    /// The bend, and after it its partner if "Mirror" gives it one.
    pub bends: Vec<Bend>,
    /// The bend line on the packet.
    pub line: Line2,
    /// The paper beyond the line, which bends.
    pub corner: Vec<Moved>,
    pub flaps: Flaps,
}

/// Why a bend cannot be made.
#[derive(Debug, Clone, PartialEq)]
pub enum BendWhy {
    /// The line is refused as a fold line would be.
    Line(FoldError),
    NoPartner(NoPartner),
    /// The plane cannot take the bend.
    Shape(ShapeError),
}

#[derive(Debug, Clone, PartialEq)]
pub struct BendRefusal {
    pub why: BendWhy,
    pub line: Option<Line2>,
}

/// The bends that the line `draft` would add to `shape`, or why not. The
/// flaps are chosen as for a fold: see `propose`.
pub fn propose_bend(
    packet: &Packet,
    picks: &Picks,
    now: &Shape,
    draft: Draft,
    mirror: Option<MirrorLine>,
    pick: FlapPick,
) -> Result<BendOffer, Box<BendRefusal>> {
    let spec = draft.spec();
    let line = resolve_line(packet, &spec)
        .map(|line| line.line)
        .map_err(|error| Box::new(BendRefusal { why: BendWhy::Line(error), line: None }))?;
    let refused = |why: BendWhy| Box::new(BendRefusal { why, line: Some(line) });
    let total = flaps(packet, &spec).map_err(|error| refused(BendWhy::Line(error)))?.len().max(1);
    let attempt = |count: usize| -> Result<Vec<Bend>, BendWhy> {
        let flaps = flap_choice(Direction::Valley, count, total);
        let bend = Bend { line: spec, direction: Direction::Valley, angle: NEW_BEND, flaps };
        let mut bends = vec![bend.clone()];
        if let Some(mirror) = mirror {
            match partner_bend(packet, &mirror, &now.bends, &bend) {
                Ok(partner) => bends.push(partner),
                Err(alone) if alone.needs_none() => {}
                Err(NoPartner::Refused(error)) => return Err(BendWhy::Line(error)),
                Err(none) => return Err(BendWhy::NoPartner(none)),
            }
        }
        let mut tried = now.clone();
        tried.bends.extend(bends.iter().cloned());
        match shape(packet, &tried) {
            Ok(_) => Ok(bends),
            Err(ShapeError::Bend { error, .. }) => Err(BendWhy::Line(error)),
            Err(error) => Err(BendWhy::Shape(error)),
        }
    };
    let mut tried: Vec<(usize, Result<Vec<Bend>, BendWhy>)> =
        (1..=total).map(|count| (count, attempt(count))).collect();
    let legal: Vec<usize> = tried.iter().filter(|(_, bends)| bends.is_ok()).map(|(count, _)| *count).collect();
    let in_half = mirror.is_some_and(|mirror| halves_lie_on_each_other(packet, &mirror));
    let paired = || {
        tried.iter().filter(|(_, bends)| bends.as_ref().is_ok_and(|bends| bends.len() == 2)).map(|(count, _)| *count)
    };
    let suggested = paired().max().filter(|_| in_half).or(legal.iter().copied().max());
    let chosen = match pick {
        FlapPick::Count(count) if legal.contains(&count) => count,
        _ => suggested.unwrap_or(total),
    };
    let (_, bends) = tried.swap_remove(chosen - 1);
    let bends = bends.map_err(refused)?;
    Ok(BendOffer { bends, line, corner: left_of(picks, &line), flaps: Flaps { chosen, total, legal } })
}

/// Where a point of the paper is on a shaped plane, in the plane's frame.
fn on_plane(geometry: &PlaneGeometry, point: DVec2) -> Option<DVec3> {
    geometry.panels().iter().find_map(|panel| {
        let (paper, space) = (panel.paper_points(), panel.outline());
        if !ConvexPolygon::new(paper.to_vec()).ok()?.contains(point) {
            return None;
        }
        // A panel is flat and rigid: the point keeps its place between
        // three corners that do not lie on one line.
        let (origin, first) = (paper[0], paper[1] - paper[0]);
        let third = (2..paper.len()).find(|&corner| first.perp_dot(paper[corner] - origin).abs() > 1e-12)?;
        let second = paper[third] - origin;
        let at = point - origin;
        let cross = first.perp_dot(second);
        let (u, v) = (at.perp_dot(second) / cross, first.perp_dot(at) / cross);
        Some(space[0] + (space[1] - space[0]) * u + (space[third] - space[0]) * v)
    })
}

/// The place a refused shape names, on the paper.
fn place_of(error: &ShapeError) -> Option<Location> {
    match error {
        ShapeError::Collides { at, .. } | ShapeError::BendCollides { at, .. } => Some(*at),
        _ => None,
    }
}

impl FoldState {
    /// Changes the shape of the plane, if the engine takes the new shape.
    /// A plane that is already broken takes every change: one of them may
    /// mend it.
    fn reshape(&mut self, plane: &mut Plane, program: FoldProgram, control: ShapeControl, drag: Option<Drag>) {
        if program == *plane.program() {
            return;
        }
        match shape(plane.packet(), &program.shape) {
            Err(error) if plane.flight_ready().is_ok() => self.refused = Some(ShapeRefusal { control, error }),
            _ => {
                match drag {
                    Some(drag) => self.history.record_drag(drag, plane.program()),
                    None => self.history.record(plane.program()),
                }
                plane.set_program(program);
                self.refused = None;
            }
        }
    }

    /// The commands of the Shape step.
    pub(super) fn apply_to_shape(&mut self, plane: &mut Plane, command: Command) {
        let program = plane.program();
        match command {
            Command::Hinge { steps, degrees } => {
                let Some(&first) = steps.first() else { return };
                let changed = with_hinges(program, &steps, degrees);
                self.reshape(plane, changed, ShapeControl::Hinge(first), Some(Drag::Hinge(first)));
            }
            Command::Apart { steps, apart } => {
                let Some(&first) = steps.first() else { return };
                if apart {
                    self.apart.insert(first);
                } else {
                    self.apart.remove(&first);
                    let together = with_hinges(program, &steps, angle_of(program, first));
                    self.reshape(plane, together, ShapeControl::Hinge(first), None);
                }
            }
            Command::BendAngle { bends, degrees } => {
                let Some(&first) = bends.first() else { return };
                let changed = with_bend_angle(program, &bends, degrees);
                self.reshape(plane, changed, ShapeControl::Bend(first), Some(Drag::Bend(first)));
            }
            Command::BendRemove(bends) => {
                let mut changed = program.clone();
                let mut at = 0;
                changed.shape.bends.retain(|_| {
                    at += 1;
                    !bends.contains(&(at - 1))
                });
                self.history.record(program);
                plane.set_program(changed);
                self.refused = None;
            }
            Command::BendStart => self.action = Action::Bending(Gesture::Idle),
            Command::Bend(bends) => {
                let mut changed = program.clone();
                changed.shape.bends.extend(bends);
                self.history.record(program);
                plane.set_program(changed);
                self.action = Action::default();
                self.refused = None;
            }
            _ => {}
        }
    }
}

/// Draws the Shape step for one frame.
pub fn show(ui: &mut Ui, frame: &ScreenFrame<'_, FoldTab>, state: &mut FoldState, plane: &mut Plane) -> ScreenOutput {
    let (cancel, commit) = ui.input_mut(|input| {
        let mut pressed = |key: Key| folding::pressed_anew(input, Modifiers::NONE, key);
        (pressed(Key::Escape), pressed(Key::Enter))
    });
    if cancel {
        state.action = Action::default();
    }
    let (mut output, command) = match state.action {
        Action::Bending(_) => bending(ui, frame, state, plane, commit),
        _ => shaped(ui, frame, state, plane),
    };
    if let Some(command) = command {
        state.apply(plane, command);
        output.animating = true;
    }
    output
}

/// The Shape step at rest: the shaped plane and its sliders.
fn shaped(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &FoldState,
    plane: &Plane,
) -> (ScreenOutput, Option<Command>) {
    let mut command = side_panels(ui, frame, state, plane);
    let from_row = widgets::tool_row(ui, "fold-tools", frame.areas.tool_row, |ui| {
        let folds = plane.fold_failure().is_none();
        widgets::tool_button(ui, TestId::new("bend-add"), text::ADD_BEND, false, folds)
            .on_hover_text(text::ADD_BEND_TIP)
            .clicked()
            .then_some(Command::BendStart)
    });
    command = command.or(from_row);
    let problem = folding::fold_problem(state, plane).or_else(|| shell_text::plane_problem(plane));
    let (hint, tone) = match (&state.refused, problem) {
        (Some(refusal), _) => (text::shape_refusal(&refusal.error, row_of(state)), Tone::Problem),
        (None, Some(problem)) => (problem, Tone::Problem),
        (None, None) if state.insight.openings.is_empty() => (text::NOTHING_OPENS.to_owned(), Tone::Guide),
        (None, None) => (text::SHAPE_HINT.to_owned(), Tone::Guide),
    };
    widgets::hint_line(ui, frame.areas.hint, &hint, tone);

    let geometry = plane.flight_ready().ok().map(FlightReady::geometry).or(plane.flat());
    let pose = Pose::at(SHAPE_SPOT);
    let mut scene = SceneContent::default();
    // A cross on the paper that is in the way of the refused change.
    let place = state.refused.as_ref().and_then(|refusal| place_of(&refusal.error));
    if let Some((geometry, place)) = geometry.zip(place)
        && let Some(at) = on_plane(geometry, place.on_sheet.middle())
    {
        let at = pose.transform_point(at);
        for arm in [DVec3::new(CROSS, 0.0, CROSS), DVec3::new(CROSS, 0.0, -CROSS), DVec3::new(0.0, CROSS, 0.0)] {
            scene.polyline(&[at - arm, at + arm], Pen::PROBLEM);
        }
    }
    let subject = geometry
        .and_then(|geometry| Bounds::of(geometry, pose))
        .unwrap_or(Bounds { centre: SHAPE_SPOT, radius: SHEET_RADIUS });
    scene.paper = geometry.map(|geometry| Placed { geometry: Arc::clone(geometry), pose });
    let camera = CameraRequest::Orbit(Orbit { subject, yaw: YAW, pitch: PITCH, room: ROOM });
    (ScreenOutput::new(scene, camera), command)
}

/// The Shape step while the player draws a bend line: the packet laid
/// flat, with a point every five millimetres along its edges.
fn bending(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &mut FoldState,
    plane: &Plane,
    commit: bool,
) -> (ScreenOutput, Option<Command>) {
    let packet = plane.packet();
    let flat = plane.flat();
    let (layers, thicker) = flat.map_or((1, 1.0), |flat| (bench::layers(flat), exaggeration(flat)));
    let table =
        Table { packet, bench: Bench::new(SHAPE_SPOT, packet, layers, thicker), picks: Picks::of(packet, Ticks::On) };
    let metrics = widgets::metrics(ui);
    let to_window = |at: DVec2| table.to_window(frame.view, at);
    let on_packet = |at: Pos2| table.bench.pick(&frame.view.ray(at));
    let reach =
        Reach { picks: &table.picks, to_screen: &to_window, on_packet: &on_packet, within: metrics.snap_distance };

    let mut pointer = Pointer::Camera;
    if let Action::Bending(gesture) = &mut state.action {
        *gesture = gesture.after(BEND_TOOL, &read_pointer(ui, frame.view), &reach);
        if gesture.holds_the_pointer() {
            pointer = Pointer::Screen;
        }
    }
    let state = &*state;
    let gesture = match state.action {
        Action::Bending(gesture) => gesture,
        _ => Gesture::Idle,
    };
    let mirror = state.mirror.then_some(plane.program().mirror);
    let offer = |draft, flaps| propose_bend(packet, &table.picks, &plane.program().shape, draft, mirror, flaps);
    let chosen = gesture.draft(BEND_TOOL, &reach);
    let proposal = chosen.map(|(draft, flaps)| offer(draft, flaps));
    let waits = matches!(gesture, Gesture::Proposed { .. });

    let mut command = side_panels(ui, frame, state, plane);
    let from_row = widgets::tool_row(ui, "fold-tools", frame.areas.tool_row, |ui| {
        let mut command = None;
        if let (true, Some(Ok(offer))) = (waits, &proposal) {
            if widgets::tool_button(ui, TestId::new("bend-commit"), text::BEND_IT, true, true).clicked() {
                command = Some(Command::Bend(offer.bends.clone()));
            }
            if widgets::tool_button(ui, TestId::new("fold-flip"), text::OTHER_SIDE, false, true).clicked() {
                command = Some(Command::Flip);
            }
            if offer.flaps.legal.len() > 1 {
                for &count in &offer.flaps.legal {
                    let label = text::flaps(Kind::Valley, count, offer.flaps.total);
                    let id = TestId::indexed("fold-flaps", count);
                    if widgets::tool_button(ui, id, &label, count == offer.flaps.chosen, true).clicked() {
                        command = Some(Command::Flaps(count));
                    }
                }
            }
        }
        if widgets::tool_button(ui, TestId::new("fold-cancel"), text::CANCEL, false, true).clicked() {
            command = Some(Command::Cancel);
        }
        widgets::tool_gap(ui);
        let mut mirrored = state.mirror;
        if widgets::toggle(ui, TestId::new("fold-mirror"), text::MIRROR, &mut mirrored).changed() {
            command = Some(Command::Mirror(mirrored));
        }
        command
    });
    command = command.or(from_row);
    if let (true, true, Some(Ok(offer))) = (commit, waits, &proposal) {
        command = Some(Command::Bend(offer.bends.clone()));
    }
    let (hint, tone) = match (&proposal, gesture) {
        (Some(Err(refusal)), _) => (text::bend_refusal(&refusal.why, row_of(state)), Tone::Problem),
        (Some(Ok(offer)), _) => (text::bend_waiting(offer.bends.len()).to_owned(), Tone::Guide),
        (None, Gesture::Chosen(_) | Gesture::Dragging { .. }) => (text::BEND_SECOND.to_owned(), Tone::Guide),
        (None, _) => (text::BEND_FIRST.to_owned(), Tone::Guide),
    };
    widgets::hint_line(ui, frame.areas.hint, &hint, tone);

    let hover = frame.view.response.hover_pos().filter(|_| !metrics.touch && !gesture.holds_the_pointer());
    let aimed = match gesture {
        Gesture::Dragging { grip, pointer } => reach.grip_at(BEND_TOOL, pointer, Some(&grip)),
        Gesture::Chosen(first) => hover.and_then(|at| reach.grip_at(BEND_TOOL, at, Some(&first))),
        Gesture::Idle | Gesture::Proposed { .. } => hover.and_then(|at| reach.grip_at(BEND_TOOL, at, None)),
    };
    let mut scene = SceneContent::default();
    if !waits {
        folding::draw_grips(&mut scene, &table, BEND_TOOL, gesture.first(), aimed);
    }
    match &proposal {
        Some(Ok(offer)) => {
            folding::draw_line(&mut scene, &table, &offer.line, Pen::VALLEY);
            let polygons = offer
                .corner
                .iter()
                .map(|piece| piece.from.iter().map(|&at| table.bench.to_world(at)).collect())
                .collect();
            scene.ghost = Some(Ghost { polygons, tone: GhostTone::Allowed });
        }
        Some(Err(refusal)) => {
            if let Some(line) = &refusal.line {
                folding::draw_line(&mut scene, &table, line, Pen::PROBLEM);
            }
        }
        None => {}
    }
    if metrics.touch
        && let Gesture::Dragging { pointer, .. } = gesture
    {
        folding::lens(ui, frame.view, &table, pointer, aimed, None, Kind::Valley);
    }
    scene.paper = flat.map(|flat| Placed { geometry: Arc::clone(flat), pose: table.bench.pose() });
    let orbit = Orbit { subject: table.bench.bounds(packet), yaw: FLAT_YAW, pitch: FLAT_PITCH, room: ROOM };
    (ScreenOutput { scene, camera: CameraRequest::Orbit(orbit), pointer, animating: false, request: None }, command)
}

/// The panels beside the view, or the open tab of the sheet on a phone.
fn side_panels(ui: &mut Ui, frame: &ScreenFrame<'_, FoldTab>, state: &FoldState, plane: &Plane) -> Option<Command> {
    let shown = plane.folded_steps();
    match frame.areas.panels {
        PanelAreas::Sides { left, right } => {
            let from_left = widgets::panel(ui, "fold-left", left, |ui| {
                widgets::panel_title(ui, text::SHAPE);
                let command = controls(ui, state, plane);
                widgets::separator(ui);
                widgets::panel_title(ui, text::STEPS);
                panels::steps(ui, state, plane, None);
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
            FoldTab::Steps => {
                let command = controls(ui, state, plane);
                widgets::separator(ui);
                panels::steps(ui, state, plane, None);
                command
            }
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

/// The row of the step list that holds a step, counted from 1.
fn row_of(state: &FoldState) -> impl Fn(usize) -> usize + '_ {
    |step| entry_of(&state.insight.entries, step).map_or(step, |at| at) + 1
}

/// What a control shows of a refused change.
fn refusal_under(ui: &mut Ui, state: &FoldState, control: impl Fn(ShapeControl) -> bool) {
    if let Some(refusal) = state.refused.as_ref().filter(|refusal| control(refusal.control)) {
        widgets::verdict(ui, &text::shape_refusal(&refusal.error, row_of(state)), Tone::Problem);
    }
}

/// The sliders of the folds that open and of the bends.
fn controls(ui: &mut Ui, state: &FoldState, plane: &Plane) -> Option<Command> {
    let program = plane.program();
    let mut command = None;
    if state.insight.openings.is_empty() {
        widgets::note(ui, text::NOTHING_OPENS);
    }
    for Opening { steps, role } in &state.insight.openings {
        let first = steps[0];
        let name = text::opening(*role, row_of(state)(first));
        let angles: Vec<f64> = steps.iter().map(|&step| angle_of(program, step)).collect();
        let pair = steps.len() == 2;
        let apart = pair && (state.apart.contains(&first) || (angles[0] - angles[1]).abs() > 0.5);
        let mut slider = |ui: &mut Ui, label: &str, steps: &[usize]| {
            let mut degrees = angle_of(program, steps[0]);
            let id = TestId::indexed("hinge", steps[0]);
            if widgets::labelled_slider(ui, id, label, &mut degrees, 0.0..=SHUT, Unit::Degrees).changed() {
                command = Some(Command::Hinge { steps: steps.to_vec(), degrees });
            }
        };
        if apart {
            for (side, &step) in steps.iter().enumerate() {
                slider(ui, &text::side(&name, side), &[step]);
            }
        } else {
            slider(ui, &name, steps);
        }
        if pair {
            let mut together = !apart;
            if widgets::toggle(ui, TestId::indexed("link", first), text::BOTH_SIDES, &mut together)
                .on_hover_text(text::BOTH_SIDES_TIP)
                .changed()
            {
                command = Some(Command::Apart { steps: steps.clone(), apart: !together });
            }
        }
        refusal_under(ui, state, |control| matches!(control, ShapeControl::Hinge(step) if steps.contains(&step)));
    }
    if !state.insight.openings.is_empty() {
        widgets::note(ui, text::ANGLE_NOTE);
    }

    let mut number = 0;
    for (at, bend) in program.shape.bends.iter().enumerate() {
        let pair = state.insight.bend_pair(at);
        if pair.is_some_and(|(_, later)| later == at) {
            // Shown with its partner.
            continue;
        }
        number += 1;
        let bends = pair.map_or_else(|| vec![at], |(a, b)| vec![a, b]);
        let mut degrees = signed_angle(bend);
        let label = text::bend(number, bends.len());
        let range = -BEND_LIMIT..=BEND_LIMIT;
        if widgets::labelled_slider(ui, TestId::indexed("bend", at), &label, &mut degrees, range, Unit::Degrees)
            .changed()
        {
            command = Some(Command::BendAngle { bends: bends.clone(), degrees });
        }
        if widgets::tool_button(ui, TestId::indexed("bend-remove", at), text::REMOVE_BEND, false, true).clicked() {
            command = Some(Command::BendRemove(bends.clone()));
        }
        refusal_under(ui, state, |control| matches!(control, ShapeControl::Bend(bend) if bends.contains(&bend)));
    }
    command
}

#[cfg(test)]
mod tests {
    use paper_fold::{Preset, build, fold};

    use super::*;

    fn dart() -> FoldProgram {
        Preset::ClassicDart.program()
    }

    #[test]
    fn a_fold_at_180_degrees_has_no_hinge_and_whole_degrees_are_kept() {
        let dart = dart();
        assert_eq!(angle_of(&dart, 6), 90.0);
        assert_eq!(angle_of(&dart, 5), SHUT);
        let wider = with_hinges(&dart, &[6, 7], 100.4);
        assert_eq!((angle_of(&wider, 6), angle_of(&wider, 7)), (100.0, 100.0));
        assert_eq!(wider.shape.orientation, dart.shape.orientation, "the same folds open: the nose stays");
        let shut = with_hinges(&dart, &[6, 7], 180.0);
        assert!(shut.shape.hinges.is_empty());
        let one = with_hinges(&dart, &[7], 30.0);
        assert_eq!(angle_of(&one, 6), 90.0);
        assert!((angle_of(&one, 7) - 30.0).abs() < 1e-9);
    }

    /// The screen finds the nose of a dart the player folded where the
    /// preset's author put it: at the pointed end, wings up.
    #[test]
    fn the_nose_of_a_dart_without_an_axis_is_found_at_its_point() {
        let preset = dart();
        let mut bare = preset.clone();
        bare.shape = Shape::default();
        let found = with_hinges(&bare, &[6, 7], 90.0);
        let Orientation { axis: LineSpec::Through(tail, nose), up } = found.shape.orientation else {
            panic!("a keel plane gets an axis through two points: {:?}", found.shape.orientation)
        };
        assert_eq!(up, preset.shape.orientation.up);
        assert!(nose.0.distance(DVec2::new(0.105, 0.297)) < 1e-6, "the nose is the point of the dart: {nose:?}");
        let LineSpec::Through(_, preset_nose) = preset.shape.orientation.axis else { panic!("the preset's axis") };
        assert!(nose.0.distance(preset_nose.0) < 1e-6);
        // The tail end of the axis lies on the wing fold, as the preset's does.
        let packet = fold(&preset).expect("the dart folds");
        let wing_fold = preview_step(
            &paper_fold::fold(&FoldProgram { steps: preset.steps[..6].to_vec(), ..preset.clone() }).expect("folds"),
            &preset.steps[6],
        )
        .expect("the wing folds")
        .line
        .line;
        assert!(wing_fold.signed_distance(packet.locate(tail).expect("on the sheet")).abs() < 1e-6);
        assert!(build(&found).is_ok(), "the dart shapes with the axis found");
    }

    #[test]
    fn a_pair_of_bends_keeps_its_two_directions_when_the_angle_changes_sign() {
        let dart = dart();
        let angles = |program: &FoldProgram| {
            let bends = &program.shape.bends;
            (signed_angle(&bends[0]).round(), signed_angle(&bends[1]).round())
        };
        assert_eq!(angles(&dart), (4.0, -4.0));
        assert_eq!(angles(&with_bend_angle(&dart, &[0, 1], 9.6)), (10.0, -10.0));
        assert_eq!(angles(&with_bend_angle(&dart, &[0, 1], -6.0)), (-6.0, 6.0));
        assert_eq!(angles(&with_bend_angle(&dart, &[0], 80.0)), (BEND_LIMIT, -4.0));
    }

    /// The corner a player cuts off the wing of the dart with two points on
    /// its edges bends both wings, each its own way, as the preset has it.
    #[test]
    fn a_bend_line_on_the_folded_dart_bends_both_wings_with_mirror_on() {
        let preset = dart();
        let packet = fold(&preset).expect("the dart folds");
        let picks = Picks::of(&packet, Ticks::On);
        let anchor = |on_sheet: DVec2| {
            let place = packet.locate(PaperPoint(on_sheet)).expect("on the sheet");
            *picks.anchors().iter().find(|anchor| anchor.on_packet.distance(place) < 1e-9).expect("a point lies there")
        };
        let drawn = Draft::Through { from: anchor(DVec2::new(0.04, 0.0)), to: anchor(DVec2::new(0.0, 0.015)) };
        let draft = drawn.with_the_smaller_side_moving(&picks);
        let mut unbent = preset.shape.clone();
        unbent.bends.clear();
        let mirror = Some(MirrorLine::LongCentreLine);
        let offer =
            propose_bend(&packet, &picks, &unbent, draft, mirror, FlapPick::Suggested).expect("the corner bends");
        assert_eq!(offer.bends.len(), 2, "one bend per wing");
        assert_eq!((offer.flaps.chosen, offer.flaps.total), (1, 2), "the wing on top, of two");
        assert!(!offer.corner.is_empty());

        // The same plane as the preset's, once the angle is the preset's.
        let mut mine = preset.clone();
        mine.shape.bends = offer.bends;
        let mine = with_bend_angle(&mine, &[0, 1], 4.0);
        let (mine, theirs) = (build(&mine).expect("shapes"), build(&preset).expect("shapes"));
        assert_eq!(mine.panels().len(), theirs.panels().len());
        for (mine, theirs) in mine.panels().iter().zip(theirs.panels()) {
            for (mine, theirs) in mine.outline().iter().zip(theirs.outline()) {
                assert!(mine.distance(*theirs) < 1e-6, "{mine} against {theirs}");
            }
        }

        let alone = propose_bend(&packet, &picks, &unbent, draft, None, FlapPick::Suggested).expect("bends");
        assert_eq!(alone.bends.len(), 1, "without Mirror: one bend");
    }

    #[test]
    fn a_point_of_the_paper_is_found_on_the_shaped_plane() {
        let geometry = build(&dart()).expect("the dart shapes");
        let panel = &geometry.panels()[0];
        let middle = panel.paper_points().iter().sum::<DVec2>() / panel.paper_points().len() as f64;
        let found = on_plane(&geometry, middle).expect("the middle of a panel lies on it");
        let wanted = panel.outline().iter().sum::<DVec3>() / panel.outline().len() as f64;
        assert!(found.distance(wanted) < 1e-9, "{found} against {wanted}");
        assert!(on_plane(&geometry, DVec2::new(5.0, 5.0)).is_none());
    }
}
