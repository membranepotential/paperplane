//! The Shape step: opening folds into wings and a keel, and bending
//! corners (D18 "Shaping").
//!
//! A fold that can open has a slider for its angle: 180° is pressed flat,
//! as folded. The two folds of a mirrored pair share one slider until the
//! player takes them apart. A bend is a slight fold along a new line; the
//! player marks that line on the shaped plane, between two points of its
//! edges (D114). The line is stored on the finished packet, as the engine
//! cuts a bend there.
//!
//! A change the engine refuses is not made: the control keeps its last
//! value that works, and says why it goes no further.

use std::sync::Arc;

use egui::{Pos2, Ui};
use paper_fold::{
    Bend, BuildError, Direction, Flap, FoldError, FoldProgram, HingeAngle, LineSpec, Location, MirrorLine, NoPartner,
    Orientation, Packet, PaperPoint, PlaneGeometry, Shape, ShapeError, Up, ViewFrom, flaps, partner_bend, resolve_line,
    shape,
};
use paper_geom::{Angle, ConvexPolygon, DVec2, DVec3, Line2};
use paper_render::Pose;

use super::aim::{self, Aim};
use super::folding::{self, MIRROR_PEN, read_pointer};
use super::gesture::{Gesture, Grip, Reach};
use super::handles::{self, Handle, Holding, Sets};
use super::orient::{Folded, SAME_ANGLE, on_plane, orientation_of};
use super::panels::Measured;
use super::pattern_view::{self, PatternView};
use super::pick::Ticks;
use super::propose::{Draft, FlapPick, FlapRun, Flaps, every_run, halves_lie_on_each_other};
use super::sight::{self, AskedBend};
use super::steps::{Drag, Held, Opening, other_way};
use super::text::StepsListed;
use super::tools::{self, Glyph, Pressed, Rows, Tool};
use super::{
    Action, Bending, Command, FoldState, FoldTab, FoldTool, Menu, ROOM, Record, ShapeControl, ShapeRefusal, panels,
    text,
};
use crate::plane::{FlightReady, Plane};
use crate::screen::{
    CameraRequest, Ghost, GhostTone, Mark, MarkKind, PanelAreas, Placed, Pointer, SceneContent, ScreenFrame,
    ScreenOutput,
};
use crate::ui::pen::Pen;
use crate::ui::registry::TestId;
use crate::ui::text as shell_text;
use crate::ui::widgets::{self, FreeLook, Tone, Unit};
use crate::view::{Bounds, Orbit};

/// The shaped plane hangs at hip height, near where it was folded.
pub const SHAPE_SPOT: DVec3 = DVec3::new(1.2, 0.7, 0.0);
/// The size the camera assumes for paper that cannot be shown: a sheet.
const SHEET_RADIUS: f64 = 0.18;
/// The camera on the shaped plane: from the front left.
const YAW: Angle = Angle::from_degrees(-38.0);
const PITCH: Angle = Angle::from_degrees(22.0);

/// A fold pressed flat, in degrees: no hinge.
const SHUT: f64 = 180.0;
/// How far a corner bends either way, in degrees.
const BEND_LIMIT: f64 = 45.0;
/// The angle of a bend when it is made.
const NEW_BEND: Angle = Angle::from_degrees(5.0);
/// Half the length of the cross on the place a refusal names, in metres.
const CROSS: f64 = 0.006;
/// A panel of the plane with a bend that waits counts as bending where a
/// corner lies farther than this from where it lies now, in metres: more
/// than a paper's thickness, by which a facet the bend cuts may change its
/// height, and less than 5° moves a corner 3 mm from the line.
const BENDS: f64 = 2e-4;

/// How far beside a bend line the paper is probed for whether it bends,
/// in metres: at the bend's first angle of 5°, 3 mm from the line move
/// by 0.26 mm, more than `BENDS`.
const BESIDE: f64 = 3e-3;

/// The tool that draws a bend line: through two points.
const BEND_TOOL: FoldTool = FoldTool::TwoPoints;

/// The angle of the fold at `step`, in degrees: 180 if the shape leaves it shut.
pub fn angle_of(program: &FoldProgram, step: usize) -> f64 {
    program.shape.hinges.iter().find(|hinge| hinge.step == step).map_or(SHUT, |hinge| hinge.angle.degrees())
}

/// The program with the folds at `steps` opened to `degrees`. A fold at
/// 180° has no hinge, unless the program lists it there and it keeps that
/// angle: whether a hinge at 180° is listed changes nothing in the shape.
/// The nose and the upper side are found again: they follow from the
/// angles, whatever the order in which they were set. A slider set to the
/// angle it has, or moved away and back, gives the program it started from.
/// `folded` is the program's finished packet; `written` is the orientation
/// the plane started with, see [`with_its_nose_found`].
pub fn with_hinges(
    program: &FoldProgram,
    folded: Folded<'_>,
    written: &Orientation,
    steps: &[usize],
    degrees: f64,
) -> FoldProgram {
    let changed = FoldProgram { shape: opened(&program.shape, steps, degrees), ..program.clone() };
    if changed.shape.hinges == program.shape.hinges {
        return changed;
    }
    with_its_nose_found(changed, folded, written)
}

/// `shape` with the folds at `steps` opened to `degrees`, in whole degrees,
/// and its nose as it is written: see [`with_hinges`].
fn opened(shape: &Shape, steps: &[usize], degrees: f64) -> Shape {
    let degrees = degrees.round().clamp(0.0, SHUT);
    let angle = Angle::from_degrees(degrees);
    let mut changed = shape.clone();
    let hinges = &mut changed.hinges;
    for &step in steps {
        match hinges.iter().position(|hinge| hinge.step == step) {
            Some(at) if hinges[at].angle == angle => {}
            Some(at) if degrees == SHUT => _ = hinges.remove(at),
            Some(at) => hinges[at].angle = angle,
            None if degrees < SHUT => {
                hinges.insert(hinges.partition_point(|hinge| hinge.step < step), HingeAngle { step, angle })
            }
            None => {}
        }
    }
    changed
}

/// The angle of a bend with its direction as a sign: a valley bend, which
/// lifts the corner toward the viewer of the flat packet, is positive.
pub fn signed_angle(bend: &Bend) -> f64 {
    match bend.direction {
        Direction::Valley => bend.angle.degrees(),
        Direction::Mountain => -bend.angle.degrees(),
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

/// The program with its nose and its upper side found from the plane, see
/// `orient`. A plane that does not shape keeps the ones it has. A part that
/// is found as the program has it stays as it is written: the axis while it
/// points where the found nose points on the packet, the upper side while
/// it is the same. Else a part that is found as `written` has it is written
/// as there: `written` is the orientation the plane started with, so a keel
/// opened and set back, whose found nose turned by more than 0.1° on the
/// way, gives the program the plane started with (weakness row 25). So a
/// preset or a saved plane keeps the axis it was written with, and its
/// program does not change when its orientation does not. `folded` is the
/// program's finished packet.
pub fn with_its_nose_found(mut program: FoldProgram, folded: Folded<'_>, written: &Orientation) -> FoldProgram {
    if let Some(found) = orientation_of(folded, program.mirror, &program.shape.hinges) {
        let orientation = &mut program.shape.orientation;
        let nose = |axis: &LineSpec| same_nose(folded.packet, axis, &found.axis);
        if !nose(&orientation.axis) {
            orientation.axis = if nose(&written.axis) { written.axis } else { found.axis };
        }
        if !same_up(orientation.up, found.up) {
            orientation.up = if same_up(written.up, found.up) { written.up } else { found.up };
        }
    }
    program
}

/// True if the two axes point the same way on `packet`. Where they start
/// may differ: that moves the plane, it does not turn it.
fn same_nose(packet: &Packet, a: &LineSpec, b: &LineSpec) -> bool {
    let direction = |axis: &LineSpec| resolve_line(packet, axis).ok().map(|line| line.constructed.dir());
    direction(a).zip(direction(b)).is_some_and(|(a, b)| a.angle_to(b).abs() < SAME_ANGLE.radians())
}

/// True if the two say the same about which way is up, measured from one axis.
fn same_up(a: Up, b: Up) -> bool {
    let near = |a: Angle, b: Angle| {
        let apart = (a.radians() - b.radians()).rem_euclid(std::f64::consts::TAU);
        apart.min(std::f64::consts::TAU - apart) < SAME_ANGLE.radians()
    };
    match (a, b) {
        (Up::Turned { pitch, roll }, Up::Turned { pitch: other_pitch, roll: other_roll }) => {
            near(pitch, other_pitch) && near(roll, other_roll)
        }
        (a, b) => a == b,
    }
}

/// A bend that can be made.
#[derive(Debug, Clone, PartialEq)]
pub struct BendOffer {
    /// The bend, and after it its partner if "Mirror" gives it one.
    pub bends: Vec<Bend>,
    /// The bend line on the packet.
    pub line: Line2,
    /// The plane with the bends made at their first angle: the preview.
    pub shaped: Arc<PlaneGeometry>,
    pub flaps: Flaps,
    /// The choices of flaps the engine accepts: so many from the top.
    pub legal: Vec<FlapRun>,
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

/// What a bend line the player has chosen comes to.
pub type BendProposal = Result<BendOffer, Box<BendRefusal>>;

/// The bends one choice of flaps adds and the plane they make, or why
/// that choice does not bend.
type Attempt = Result<(Vec<Bend>, PlaneGeometry), BendWhy>;

/// The bends that the line `draft` would add to `shape`, or why not. The
/// flaps are chosen as for a fold: see `propose`.
pub fn propose_bend(
    packet: &Packet,
    now: &Shape,
    draft: Draft,
    mirror: Option<MirrorLine>,
    pick: FlapPick,
) -> BendProposal {
    let spec = draft.spec();
    let line = resolve_line(packet, &spec)
        .map(|line| line.line)
        .map_err(|error| Box::new(BendRefusal { why: BendWhy::Line(error), line: None }))?;
    let refused = |why: BendWhy| Box::new(BendRefusal { why, line: Some(line) });
    let all = flaps(packet, &spec).map_err(|error| refused(BendWhy::Line(error)))?;
    let total = all.len().max(1);
    let attempt = |run: FlapRun| -> Attempt {
        let flaps = run.choice(total);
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
            Ok(shaped) => Ok((bends, shaped)),
            Err(ShapeError::Bend { error, .. }) => Err(BendWhy::Line(error)),
            Err(error) => Err(BendWhy::Shape(error)),
        }
    };
    // With "Mirror" on a bend takes flaps from the top, as a valley fold
    // does, and its mirror image the same on the other side. With it off
    // every run is tried, and the first offer is the fewest flaps that
    // hold the layer the player marked the line on (D114).
    let (runs, pointed) = match (mirror, draft) {
        (None, Draft::Through { from, to }) => (every_run(total), pointed_flaps(packet, &all, [from.point, to.point])),
        _ => ((1..=total).map(FlapRun::top).collect(), Vec::new()),
    };
    let mut tried: Vec<(FlapRun, Attempt)> = runs.into_iter().map(|run| (run, attempt(run))).collect();
    let legal: Vec<FlapRun> = tried.iter().filter(|(_, bends)| bends.is_ok()).map(|(run, _)| *run).collect();
    let in_half = mirror.is_some_and(|mirror| halves_lie_on_each_other(packet, &mirror));
    let paired =
        || tried.iter().filter(|(_, made)| made.as_ref().is_ok_and(|(bends, _)| bends.len() == 2)).map(|(run, _)| *run);
    let holds = |run: &FlapRun| {
        !pointed.is_empty() && pointed.iter().all(|flap| (run.first..run.first + run.count).contains(flap))
    };
    let at_the_pointer = legal.iter().copied().filter(holds).min_by_key(|run| run.count);
    let from_the_top = legal.iter().copied().filter(|run| run.first == 0).max();
    let suggested = paired().max().filter(|_| in_half).or(at_the_pointer).or(from_the_top).or(legal.first().copied());
    let chosen = match pick {
        FlapPick::Run(run) if legal.contains(&run) => run,
        _ => suggested.unwrap_or(FlapRun::top(total)),
    };
    let at = tried.iter().position(|(run, _)| *run == chosen).unwrap_or(tried.len() - 1);
    let (_, made) = tried.swap_remove(at);
    let (bends, shaped) = made.map_err(refused)?;
    Ok(BendOffer { bends, line, shaped: Arc::new(shaped), flaps: Flaps { chosen, total }, legal })
}

/// The positions in `flaps` of the flaps that hold the points of the
/// sheet `ends`: each is in the region of one facet, which the facet's
/// placing maps into its outline on the packet.
fn pointed_flaps(packet: &Packet, flaps: &[Flap], ends: [PaperPoint; 2]) -> Vec<usize> {
    let facets = packet.facets();
    let holds = |facet: usize, end: PaperPoint| {
        let facet = &facets[facet];
        facet.packet_outline().contains(facet.placement.apply(end.0))
    };
    let mut pointed: Vec<usize> = ends
        .into_iter()
        .filter_map(|end| flaps.iter().position(|flap| flap.facets.iter().any(|&facet| holds(facet, end))))
        .collect();
    pointed.sort_unstable();
    pointed.dedup();
    pointed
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
    /// mend it. The plane is shaped once: the shape is tried on the plane
    /// itself, and taken back if the engine refuses it.
    fn reshape(&mut self, plane: &mut Plane, program: FoldProgram, control: ShapeControl, drag: Option<Drag>) {
        if program == *plane.program() {
            return;
        }
        let before = self.snapshot(plane);
        let was_ready = plane.flight_ready().is_ok();
        plane.set_program(program);
        if was_ready && let Err(BuildError::Shape(error)) = plane.flight_ready() {
            self.refused = Some(ShapeRefusal { control, error: error.clone() });
            plane.set_program(before.program);
            return;
        }
        self.changed(before, drag.map_or(Record::Edit, Record::Drag));
    }

    /// Escape during a hold on a handle (D128): the shape goes back to how
    /// it was at the press, on both sides of a pair, and leaves no step in
    /// the history. The rest of the drag does nothing.
    fn let_go(&mut self, plane: &mut Plane) {
        if let Some(before) = self.history.take_back_drag() {
            self.change(plane, before, Record::Kept);
        }
        self.action = Action::HoldEnded;
    }

    /// The commands of the Shape step.
    pub(super) fn apply_to_shape(&mut self, plane: &mut Plane, command: Command) {
        let program = plane.program();
        let folded = self.insight.folded(plane);
        let written = &plane.start_program().shape.orientation;
        match command {
            Command::Hinge { steps, degrees } => {
                let Some(&first) = steps.first() else { return };
                let changed = with_hinges(program, folded, written, &steps, degrees);
                self.reshape(plane, changed, ShapeControl::Hinge(first), Some(Drag::Hinge(first)));
            }
            Command::Apart { steps, apart } => {
                let Some(&first) = steps.first() else { return };
                if !apart {
                    let together = with_hinges(program, folded, written, &steps, angle_of(program, first));
                    self.reshape(plane, together, ShapeControl::Hinge(first), None);
                }
                self.apart = self.apart.with(&steps, apart);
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
                self.edit_program(plane, changed);
            }
            Command::BendStart => self.action = Action::Bending(Bending::default()),
            Command::Bend(bends) => {
                let mut changed = program.clone();
                changed.shape.bends.extend(bends);
                self.edit_program(plane, changed);
                self.action = Action::default();
            }
            _ => {}
        }
    }
}

/// Draws the Shape step for one frame.
pub fn show(ui: &mut Ui, frame: &ScreenFrame<'_, FoldTab>, state: &mut FoldState, plane: &mut Plane) -> ScreenOutput {
    // As in the Fold step, the keys are the screen's only while no control
    // has the focus: Enter in an angle's field ends the field (row 96).
    let folding::Keys { cancel, commit, bend, .. } = folding::Keys::read(ui, state.pattern);
    if cancel {
        match (state.pattern, &state.action) {
            (_, Action::Holding(_)) => state.let_go(plane),
            // A hold that undo ended: the rest of the drag stays nobody's
            // (D128; review of the screens fix rounds, finding 5).
            (_, Action::HoldEnded) => {}
            (PatternView::Large { .. }, _) => state.pattern = PatternView::InPanel,
            (_, Action::Choosing(_)) => state.close_the_list(),
            _ => state.action = Action::default(),
        }
    }
    state.sight.refresh(plane, &state.insight, plane.folded_steps(), Ticks::On, ViewFrom::Above);
    let (mut output, command) = match state.action {
        Action::Bending(_) | Action::Choosing(Menu::BendFlaps { .. }) => bending(ui, frame, state, plane, commit, bend),
        _ => shaped(ui, frame, state, plane, bend),
    };
    if let Some(command) = command {
        let before = state.refused.as_ref().map(|refusal| refusal.control);
        state.apply(plane, command);
        output.animating = true;
        // A slider held past what works is refused in every frame: the
        // journal hears of it once per control.
        if let Some(refusal) = state.refused.as_ref().filter(|refusal| Some(refusal.control) != before) {
            let control = match refusal.control {
                ShapeControl::Hinge(step) => format!("hinge of step {}", state.row_of_step(step)),
                ShapeControl::Bend(bend) => format!("bend {}", bend + 1),
            };
            let reason = text::shape_refusal(&refusal.error, row_of(state));
            crate::journal::note::note(ui.ctx(), crate::journal::Noted::ShapeRefused { control, reason });
        }
    }
    output
}

/// The creases a slider of `steps` opens, on the sheet.
fn pointed_creases(plane: &Plane, steps: &[usize]) -> Vec<paper_fold::Crease> {
    let (Some(&first), Some(&last)) = (steps.iter().min(), steps.iter().max()) else { return Vec::new() };
    sight::creases_made(plane, first, last + 1)
}

/// Draws the line of the sheet from `from` to `to` on the shaped plane at
/// `pose`, in the pieces that lie on a panel.
fn draw_on_plane(scene: &mut SceneContent, geometry: &PlaneGeometry, pose: Pose, from: DVec2, to: DVec2, pen: Pen) {
    let place = |point| on_plane(geometry.panels(), point).map(|at| pose.transform_point(at));
    for piece in aim::pieces(place, from, to) {
        scene.polyline(&piece, pen);
    }
}

/// The paper the Shape step shows: the shaped plane, or the flat packet of
/// a plane the engine refuses to shape.
fn shown_paper(plane: &Plane) -> Option<&Arc<PlaneGeometry>> {
    plane.flight_ready().ok().map(FlightReady::geometry).or(plane.flat())
}

/// What the camera of the Shape step frames of the paper `shown`.
fn subject_of(shown: Option<&PlaneGeometry>) -> Bounds {
    shown
        .and_then(|geometry| Bounds::of(geometry, Pose::at(SHAPE_SPOT)))
        .unwrap_or(Bounds { centre: SHAPE_SPOT, radius: SHEET_RADIUS })
}

/// The camera of the Shape step on `subject`, with the top rows
/// `rows_height` high over the view. The same at rest and while a bend line
/// is marked, so that nothing moves when one starts (D92, D114).
fn camera(ui: &Ui, frame: &ScreenFrame<'_, FoldTab>, subject: Bounds, rows_height: f32) -> CameraRequest {
    let orbit = Orbit { subject, yaw: YAW, pitch: PITCH, room: ROOM };
    CameraRequest::Orbit(tools::framed_between(
        orbit,
        frame.view.rect,
        rows_height,
        crate::ui::layout::grip_reach(widgets::metrics(ui), frame),
    ))
}

/// "Bend a corner" in the top row: off while the plane does not fold, on
/// while a bend line is drawn, when it stops drawing it.
fn bend_button(folds: bool, bending: bool) -> Tool<'static> {
    let look = match (folds, bending) {
        (false, _) => FreeLook::Off,
        (true, true) => FreeLook::Chosen,
        (true, false) => FreeLook::Plain,
    };
    Tool {
        id: TestId::new("bend-add"),
        label: text::ADD_BEND,
        other_labels: &[],
        key: Some(tools::BEND_KEY_NAME),
        glyph: Glyph::Bend,
        look,
        opens: false,
        tip: if folds { text::ADD_BEND_TIP } else { text::BEND_NEEDS_A_PLANE },
        group: 0,
    }
}

/// "Mirror" in the top row of the Shape step: on, a bend line bends both
/// wings, as a fold line folds both sides in the Fold step. It stands
/// there also while no bend line is drawn, so that nothing in the row
/// moves when one is (D88).
fn mirror_button(state: &FoldState) -> Tool<'static> {
    Tool {
        id: TestId::new("fold-mirror"),
        label: text::MIRROR,
        other_labels: &[],
        key: None,
        glyph: Glyph::Mirror,
        look: if state.mirror { FreeLook::Chosen } else { FreeLook::Plain },
        opens: false,
        tip: text::MIRROR_TIP,
        group: 1,
    }
}

/// The line's row of the Shape step: what to do with the bend line that
/// waits, whose offer is `offer`. The same four buttons in the same places
/// for every line, as in the Fold step; "Flaps" opens the list of the
/// flaps the bend can move, which is open while `list_open`. While no line
/// waits the row does not show, and its buttons, all off, only keep their
/// places. A line that is `refused` turns them off with a tip that says
/// so.
fn bend_line_row(offer: Option<&BendOffer>, refused: bool, list_open: bool) -> Vec<Tool<'static>> {
    let look = |on: bool, chosen: bool| match (on, chosen) {
        (false, _) => FreeLook::Off,
        (true, true) => FreeLook::Chosen,
        (true, false) => FreeLook::Plain,
    };
    let off = if refused { text::NO_BEND } else { text::BEND_NEEDS_A_LINE };
    let tip = |on: bool, tip: &'static str| if on { tip } else { off };
    let several = offer.is_some_and(|offer| offer.legal.len() > 1);
    let button = |id: &'static str, label: &'static str, glyph, look, tip, opens| Tool {
        id: TestId::new(id),
        label,
        other_labels: &[],
        key: None,
        glyph,
        look,
        opens,
        tip,
        group: 0,
    };
    vec![
        button(
            "bend-commit",
            text::BEND_IT,
            Glyph::Commit,
            look(offer.is_some(), true),
            tip(offer.is_some(), text::BEND_TIP),
            false,
        ),
        button("fold-cancel", text::CANCEL, Glyph::Cancel, FreeLook::Plain, text::CANCEL_TIP, false),
        button(
            "fold-flip",
            text::OTHER_SIDE,
            Glyph::OtherSide,
            look(offer.is_some(), false),
            tip(offer.is_some(), text::OTHER_SIDE_TIP),
            false,
        ),
        button(
            "fold-flaps",
            text::FLAPS,
            Glyph::Flaps,
            look(several, list_open),
            if several { text::BEND_FLAPS_TIP } else { tip(offer.is_some(), text::ONE_FLAP) },
            true,
        ),
    ]
}

/// The Shape step at rest: the shaped plane, its sliders and the handles on
/// it (D128). `bend_key`: the key of "Bend a corner" went down.
fn shaped(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &mut FoldState,
    plane: &Plane,
    bend_key: bool,
) -> (ScreenOutput, Option<Command>) {
    let FromPanels { mut command, pointed } = side_panels(ui, frame, state, plane);
    let folds = plane.fold_failure().is_none();
    let metrics = widgets::metrics(ui);
    let action = text::shape_action(metrics.touch);
    let notes = [action.as_str(), &text::bend_action(metrics.touch)];
    let mut told = None;
    let (rows_height, note) = if state.pattern == PatternView::InPanel {
        let rows = Rows {
            top: vec![bend_button(folds, false), mirror_button(state)],
            note: &action,
            notes: &notes,
            line: bend_line_row(None, false, false),
            waits: false,
            open: None,
            below: 0.0,
        };
        let drawn = tools::draw(ui, frame, &rows);
        let pressed = match drawn.pressed {
            Some(Pressed::Top(0)) => Some(Command::BendStart),
            Some(Pressed::Top(_)) => Some(Command::Mirror(!state.mirror)),
            Some(Pressed::Line(_)) | None => None,
        };
        // The key does what a press on the button does, while it is on.
        let keyed = (bend_key && folds).then_some(Command::BendStart);
        command = command.or(pressed).or(keyed);
        told = drawn.told;
        (drawn.places.free.top() - frame.view.rect.top(), Some(drawn.places.note))
    } else {
        command = command.or(pattern_view::show(ui, frame.view.rect, state, plane));
        (0.0, None)
    };

    let geometry = shown_paper(plane).cloned();
    let subject = subject_of(geometry.as_deref());
    let to_window = |at: DVec3| frame.view.to_screen(SHAPE_SPOT + at);
    // The handles: a press on one takes it, a press beside it turns the
    // view (request 162).
    let input = read_pointer(ui, frame.view);
    let hover = frame.view.response.hover_pos().filter(|_| !metrics.touch);
    let grab = metrics.control_height / 2.0;
    let down = ui.input(|input| input.pointer.any_down());
    let rest = matches!(state.action, Action::Line(_)) && state.pattern == PatternView::InPanel;
    let wanted = metrics.touch || hover.is_some() || pointed.is_some() || input.pressed.is_some();
    let found =
        if rest && wanted && plane.flight_ready().is_ok() { handles(state, plane, down) } else { Arc::default() };
    // The handles stand on the paper as drawn in this frame, also where
    // they were found before a slider moved it (review of the screens fix
    // rounds, finding 4).
    let found: Vec<Handle> = match geometry.as_deref() {
        Some(drawn) => found
            .iter()
            .map(|handle| handle.moved(drawn, value_of(plane.program(), &handle.sets).unwrap_or(handle.swing.value())))
            .collect(),
        None => found.to_vec(),
    };
    // Neighbouring dots stand a target's size apart where their lines allow.
    let handles = handles::spread(&found, to_window, metrics.control_height);
    let mut pointer = Pointer::Camera;
    let over = input.released || input.cancelled || !down;
    match &state.action {
        Action::Holding(_) | Action::HoldEnded if over => state.action = Action::default(),
        // The rest of a drag whose hold Escape or undo ended is nobody's:
        // the camera does not take it (D128).
        Action::HoldEnded => pointer = Pointer::Screen,
        Action::Holding(holding) => {
            pointer = Pointer::Screen;
            let held = &holding.handle;
            let now = value_of(plane.program(), &held.sets);
            let at = ui.input(|input| input.pointer.interact_pos());
            let wanted = at.and_then(|at| handles::value_at(&held.swing, range_of(&held.sets), to_window, at));
            if let Some(degrees) = wanted.filter(|&wanted| Some(wanted) != now) {
                command = command.or(Some(set(&held.sets, degrees)));
            }
        }
        _ if rest => {
            let taken = input.pressed.and_then(|at| handles::taken_at(&handles, to_window, at, grab));
            if let Some(handle) = taken {
                state.action = Action::Holding(Holding { handle: handle.clone(), framed: subject });
                pointer = Pointer::Screen;
            }
        }
        _ => {}
    }
    let state = &*state;

    let problem = folding::fold_problem(state, plane, StepsListed::InTheFoldStep)
        .or_else(|| shell_text::plane_problem(plane, |step| state.row_of_step(step)));
    let refused =
        state.refused.as_ref().map(|refusal| (text::shape_refusal(&refusal.error, row_of(state)), Tone::Problem));
    let refused = tools::with_told(refused, told);
    // Where folds open, the note says what to do with the sliders.
    let rest = || state.insight.openings.is_empty().then(|| (text::NOTHING_OPENS.to_owned(), Tone::Guide));
    tools::hint(ui, frame, note, problem, refused, rest, &action);

    let pose = Pose::at(SHAPE_SPOT);
    let mut scene = SceneContent::default();
    // A cross on the paper that is in the way of the refused change.
    let place = state.refused.as_ref().and_then(|refusal| place_of(&refusal.error));
    if let Some((geometry, place)) = geometry.as_ref().zip(place)
        && let Some(at) = on_plane(geometry.panels(), place.on_sheet.middle())
    {
        let at = pose.transform_point(at);
        for arm in [DVec3::new(CROSS, 0.0, CROSS), DVec3::new(CROSS, 0.0, -CROSS), DVec3::new(0.0, CROSS, 0.0)] {
            scene.polyline(&[at - arm, at + arm], Pen::PROBLEM);
        }
    }
    // The fold of the slider under the pointer, in yellow on the plane.
    if let Some((geometry, Sets::Hinge(steps))) = geometry.as_ref().zip(pointed.as_ref()) {
        for crease in pointed_creases(plane, steps) {
            draw_on_plane(&mut scene, geometry, pose, crease.from, crease.to, Pen::MARKER);
        }
    }
    let held = match &state.action {
        Action::Holding(holding) => Some(&holding.handle),
        _ => None,
    };
    // With a mouse the handle nearest to the pointer shows; with a finger,
    // which cannot point without pressing, the dots show all the time.
    // The same functions say which handle shows and which a press takes.
    let near = hover.and_then(|at| handles::shown_at(&handles, to_window, at, grab));
    let under = hover.and_then(|at| handles::taken_at(&handles, to_window, at, grab));
    let painter = ui.painter().with_clip_rect(frame.view.rect);
    for handle in held.into_iter().chain(handles.iter()) {
        let whole = held.is_some() || near == Some(handle) || pointed.as_ref() == Some(&handle.sets);
        if !whole && !metrics.touch {
            continue;
        }
        let value = value_of(plane.program(), &handle.sets).unwrap_or(handle.swing.value());
        let dot = handle.swing.at(value);
        let lit = held.is_some() || under == Some(handle);
        let kind = if lit { MarkKind::SnapTarget } else { MarkKind::Landmark };
        scene.marks.push(Mark { at: SHAPE_SPOT + dot, kind });
        if whole {
            draw_handle(&mut scene, &painter, &to_window, handle, value);
        }
    }
    scene.paper = geometry.map(|geometry| Placed { geometry, pose });
    let subject = match &state.action {
        Action::Holding(holding) => holding.framed,
        _ => subject,
    };
    let camera = camera(ui, frame, subject, rows_height);
    (ScreenOutput { scene, camera, pointer, animating: pointer == Pointer::Screen, request: None }, command)
}

/// The handles of the plane in work: one per fold of each slider and per
/// bend (D128). A slider of a pair shaped alike has a handle on each side,
/// and both drive the pair. Found once per shape of the plane. While a
/// button is `down`, as while a slider is dragged, the handles found before
/// stay, and [`Handle::moved`] places them on the paper as drawn: finding
/// them in every frame would shape the plane once more per slider.
fn handles(state: &mut FoldState, plane: &Plane, down: bool) -> Arc<Vec<Handle>> {
    if down && let Some(kept) = state.sight.handles.value() {
        return Arc::clone(kept);
    }
    let key = (plane.program().shape.clone(), state.apart.clone());
    let mut kept = std::mem::take(&mut state.sight.handles);
    let handles = Arc::clone(kept.get(key, || Arc::new(handles_of(state, plane))));
    state.sight.handles = kept;
    handles
}

/// See [`handles`]. For each slider the plane is shaped once more with its
/// value [`handles::PROBE`] degrees away, inside its range: the paper
/// that moves between the two shapes carries the handle.
fn handles_of(state: &FoldState, plane: &Plane) -> Vec<Handle> {
    let Ok(ready) = plane.flight_ready() else { return Vec::new() };
    let (now, program, packet) = (ready.geometry(), plane.program(), plane.packet());
    let sliders = state.insight.openings.iter().flat_map(|opening| opening_sliders(state, program, opening).1);
    let hinges = sliders.map(|(_, steps)| Sets::Hinge(steps));
    let bends = bend_sliders(state, program).into_iter().map(|(_, bends)| Sets::Bend(bends));
    let mut handles = Vec::new();
    for sets in hinges.chain(bends) {
        let Some(value) = value_of(program, &sets) else { continue };
        let range = range_of(&sets);
        let tries = [value - handles::PROBE, value + handles::PROBE].map(f64::round);
        let tried = tries.into_iter().filter(|probe| range.contains(probe)).find_map(|probe| {
            let changed = match &sets {
                Sets::Hinge(steps) => opened(&program.shape, steps, probe),
                Sets::Bend(bends) => with_bend_angle(program, bends, probe).shape,
            };
            Some((probe, shape(packet, &changed).ok()?))
        });
        let Some((probe, tried)) = tried else { continue };
        let lines: Vec<Vec<(DVec2, DVec2)>> = match &sets {
            Sets::Hinge(steps) => steps
                .iter()
                .map(|&step| sight::creases_made(plane, step, step + 1).iter().map(|c| (c.from, c.to)).collect())
                .collect(),
            Sets::Bend(bends) => bends
                .iter()
                .filter_map(|&bend| resolve_line(packet, &program.shape.bends.get(bend)?.line).ok())
                .map(|line| aim::on_sheet(packet, &line.line))
                .collect(),
        };
        // The two bends of a mirrored pair lie on one line of the packet,
        // whose segments cross both wings: each handle stands on a segment
        // that no handle of the pair stands on yet, so one on each wing.
        // Two lines resolved apart may differ by rounding.
        let mut taken: Vec<(DVec2, DVec2)> = Vec::new();
        let same = |a: &(DVec2, DVec2), b: &(DVec2, DVec2)| {
            let near = |a: DVec2, b: DVec2| a.distance(b) < handles::ON_LINE;
            (near(a.0, b.0) && near(a.1, b.1)) || (near(a.0, b.1) && near(a.1, b.0))
        };
        for segments in lines {
            let free: Vec<(DVec2, DVec2)> =
                segments.into_iter().filter(|segment| !taken.iter().any(|done| same(done, segment))).collect();
            if let Some((swing, line, places, fastened, segment)) = handles::swing(now, &tried, &free, value, probe) {
                taken.push(segment);
                handles.push(Handle { sets: sets.clone(), line, swing, places, fastened });
            }
        }
    }
    handles
}

/// The value the slider of `sets` shows, in degrees.
fn value_of(program: &FoldProgram, sets: &Sets) -> Option<f64> {
    match sets {
        Sets::Hinge(steps) => steps.first().map(|&step| angle_of(program, step)),
        Sets::Bend(bends) => bends.first().and_then(|&bend| program.shape.bends.get(bend)).map(signed_angle),
    }
}

/// The range of the slider of `sets`, in degrees.
fn range_of(sets: &Sets) -> std::ops::RangeInclusive<f64> {
    match sets {
        Sets::Hinge(_) => 0.0..=SHUT,
        Sets::Bend(_) => -BEND_LIMIT..=BEND_LIMIT,
    }
}

/// The command of the slider of `sets` set to `degrees`.
fn set(sets: &Sets, degrees: f64) -> Command {
    match sets {
        Sets::Hinge(steps) => Command::Hinge { steps: steps.clone(), degrees },
        Sets::Bend(bends) => Command::BendAngle { bends: bends.clone(), degrees },
    }
}

/// A handle in full, its value at `value` (D128): its line in yellow, the
/// arc from where the paper lies flat, at 0°, to the dot, two spokes from
/// the line to their ends, and the value beside the dot.
fn draw_handle(
    scene: &mut SceneContent,
    painter: &egui::Painter,
    to_window: &impl Fn(DVec3) -> Option<Pos2>,
    handle: &Handle,
    value: f64,
) {
    let world = |points: Vec<DVec3>| points.into_iter().map(|at| SHAPE_SPOT + at).collect::<Vec<_>>();
    let swing = &handle.swing;
    scene.polyline(&world(handle.line.to_vec()), Pen::MARKER);
    scene.polyline(&world(vec![swing.centre(), swing.at(0.0)]), Pen::PENCIL);
    scene.polyline(&world(swing.arc(0.0, value)), Pen::INK);
    scene.polyline(&world(vec![swing.centre(), swing.at(value)]), Pen::INK);
    if let Some(dot) = to_window(swing.at(value)) {
        widgets::paint_tag(painter, dot + egui::vec2(LABEL_GAP, -LABEL_GAP), &Unit::Degrees.format(value));
    }
}

/// How far the value stands from its dot, right and up, in points.
const LABEL_GAP: f32 = 10.0;

/// The Shape step while the player marks a bend line: on the shaped plane,
/// with a point every five millimetres along its edges (D114). `bend_key`:
/// the key of "Bend a corner" went down, which stops marking the line.
fn bending(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &mut FoldState,
    plane: &Plane,
    commit: bool,
    bend_key: bool,
) -> (ScreenOutput, Option<Command>) {
    let packet = plane.packet();
    let paper = shown_paper(plane);
    let pose = Pose::at(SHAPE_SPOT);
    let picks = Arc::clone(&state.sight.picks);
    let metrics = widgets::metrics(ui);
    // Where the pointer is, also in the frame in which a finger lifts.
    let at = ui.input(|input| input.pointer.interact_pos());
    let aim = Aim::new(paper.map_or(&[][..], |paper| paper.panels()), SHAPE_SPOT, packet, frame.view, at);
    let to_window = |at: DVec2| aim.to_window(at);
    let on_packet = |at: Pos2| aim.on_packet(at);
    let layer = |at: DVec2, pointer: Pos2| aim.layer(at, pointer);
    let reach = Reach {
        picks: &picks,
        to_screen: &to_window,
        on_packet: &on_packet,
        within: metrics.snap_distance,
        free_hand: false,
        layer: Some(&layer),
    };

    let mut pointer = Pointer::Camera;
    if let Action::Bending(bending) = &mut state.action {
        let input = read_pointer(ui, frame.view);
        let gesture = bending.gesture.after(BEND_TOOL, &input, &reach);
        // A click that meets no paper and no point says so until the next
        // press (D114). A point on the plane's edge may lie a hair beside it.
        let beside = match (input.clicked, input.pressed) {
            (Some(at), _) => aim.paper_at(at).is_none() && reach.grip_at(BEND_TOOL, at, None).is_none(),
            (None, Some(_)) => false,
            (None, None) => bending.beside,
        };
        *bending = Bending { gesture, beside };
        if gesture.holds_the_pointer() {
            pointer = Pointer::Screen;
        }
    }
    // Behind the open list of its flaps the bend line waits.
    let (Bending { gesture, beside }, list_open) = match state.action {
        Action::Bending(bending) => (bending, false),
        Action::Choosing(Menu::BendFlaps { draft, flaps }) => (Bending::waiting(draft, flaps), true),
        _ => (Bending::default(), false),
    };
    let mirror = state.mirror.then_some(plane.program().mirror);
    let chosen = gesture.draft(BEND_TOOL, &reach);
    // The engine is asked once about a line that stays as it is.
    let proposal = chosen.map(|(draft, flaps)| {
        let now = &plane.program().shape;
        let asked = AskedBend { draft, flaps, mirror, among: now.bends.clone() };
        state.sight.bend.get(asked, || propose_bend(packet, now, draft, mirror, flaps)).clone()
    });
    let state = &*state;
    let waits = matches!(gesture, Gesture::Proposed { .. });

    let mut command = side_panels(ui, frame, state, plane).command;
    let offer = proposal.as_ref().and_then(|proposal| proposal.as_ref().ok()).filter(|_| waits);
    let refused = waits && matches!(proposal, Some(Err(_)));
    let action = text::shape_action(metrics.touch);
    let notes = [action.as_str(), &text::bend_action(metrics.touch)];
    let rows = Rows {
        top: vec![bend_button(true, true), mirror_button(state)],
        note: notes[1],
        notes: &notes,
        line: bend_line_row(offer, refused, list_open),
        waits,
        open: match &state.action {
            Action::Choosing(menu) => Some(menu.opener()),
            _ => None,
        },
        below: 0.0,
    };
    if state.pattern != PatternView::InPanel {
        command = command.or(pattern_view::show(ui, frame.view.rect, state, plane));
    }
    let drawn = (state.pattern == PatternView::InPanel).then(|| tools::draw(ui, frame, &rows));
    let rows_height = drawn.as_ref().map_or(0.0, |drawn| drawn.places.free.top() - frame.view.rect.top());
    // The flaps a bend can take, in a list under "Flaps" (D88).
    let runs: &[FlapRun] = offer.filter(|offer| offer.legal.len() > 1).map_or(&[], |offer| &offer.legal);
    let from_rows = match drawn.as_ref().and_then(|drawn| drawn.pressed) {
        Some(Pressed::Top(0) | Pressed::Line(1)) => Some(Command::Cancel),
        Some(Pressed::Top(_)) => Some(Command::Mirror(!state.mirror)),
        Some(Pressed::Line(0)) => offer.map(|offer| Command::Bend(offer.bends.clone())),
        Some(Pressed::Line(2)) => Some(Command::Flip),
        Some(Pressed::Line(_)) => match gesture {
            _ if list_open => Some(Command::Menu(None)),
            Gesture::Proposed { draft, pick: flaps } => Some(Command::Menu(Some(Menu::BendFlaps { draft, flaps }))),
            _ => None,
        },
        None => None,
    };
    command = command.or(from_rows);
    // The list stays open only under its button, on: when a change leaves
    // the line one choice of flaps or none, it closes (D88).
    let opener = drawn.as_ref().and_then(|drawn| drawn.opener);
    if list_open && opener.is_none() {
        command = command.or(Some(Command::Menu(None)));
    }
    if let (Some(drawn), Some(opener), Some(offer)) = (&drawn, opener, offer) {
        let labels: Vec<String> =
            runs.iter().map(|&run| text::flaps(run, offer.flaps.total, ViewFrom::Above)).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let chosen = runs.iter().position(|&run| run == offer.flaps.chosen);
        let listed = tools::list(ui, "flap-choice", drawn.places.free, opener, text::BEND_FLAPS_TITLE, &labels, chosen);
        let picked = listed.chosen.and_then(|index| runs.get(index)).map(|&run| Command::Flaps(run));
        command = command.or(picked).or(listed.beside.then_some(Command::Menu(None)));
    }
    // The key of "Bend a corner" stops, as its button does; behind an open
    // list the button is off, and so is its key (D88).
    if bend_key && !list_open {
        command = command.or(Some(Command::Cancel));
    }
    // Enter bends the line that waits, not behind the open list.
    if let (true, true, false, Some(Ok(offer))) = (commit, waits, list_open, &proposal) {
        command = Some(Command::Bend(offer.bends.clone()));
    }
    let doing = match (&proposal, gesture) {
        (Some(Err(refusal)), _) => {
            let lone = state.insight.lone_fold().map(row_of(state));
            Some((text::bend_refusal(&refusal.why, row_of(state), lone), Tone::Problem))
        }
        (Some(Ok(offer)), _) => {
            let crossed = offer.bends.iter().filter_map(|bend| resolve_line(packet, &bend.line).ok());
            let crossed = crossed.map(|line| aim.on_paper(&line.line).len()).sum::<usize>();
            let some = crossed > bending_line(packet, &aim, paper.map(Arc::as_ref), offer).len();
            Some((text::bend_waiting(offer.bends.len(), some).to_owned(), Tone::Guide))
        }
        (None, _) if beside => Some((text::bend_beside(metrics.touch), Tone::Problem)),
        (None, Gesture::Chosen(_) | Gesture::Dragging { .. }) => Some((text::BEND_SECOND.to_owned(), Tone::Guide)),
        (None, _) => None,
    };
    let told = drawn.as_ref().and_then(|drawn| drawn.told.clone());
    let doing = tools::with_told(doing, told);
    let note = drawn.as_ref().map(|drawn| drawn.places.note);
    let problem = folding::fold_problem(state, plane, StepsListed::InTheFoldStep);
    tools::hint(ui, frame, note, problem, doing, || None, rows.note);

    let hover = frame.view.response.hover_pos().filter(|_| !metrics.touch && !gesture.holds_the_pointer());
    let aimed = match gesture {
        Gesture::Dragging { grip, pointer } => reach.grip_at(BEND_TOOL, pointer, Some(&grip)),
        Gesture::Chosen(first) => hover.and_then(|at| reach.grip_at(BEND_TOOL, at, Some(&first))),
        Gesture::Idle | Gesture::Proposed { .. } => hover.and_then(|at| reach.grip_at(BEND_TOOL, at, None)),
        Gesture::Lost | Gesture::Touched { .. } => None,
    };
    let mut scene = SceneContent::default();
    // The mirror line while "Mirror" is on, as in the Fold step (row 26).
    if let Some(mirror) = mirror.and_then(|mirror| mirror.on_paper(packet.paper())) {
        let sheet = packet.paper().size;
        let corners = [(0.0, 0.0), (sheet.width, 0.0), (sheet.width, sheet.height), (0.0, sheet.height)];
        let outline = ConvexPolygon::new(corners.iter().map(|&(x, y)| DVec2::new(x, y)).collect());
        if let Some((enter, exit)) = outline.ok().and_then(|outline| outline.line_interval(&mirror)) {
            for piece in aim::pieces(|at| aim.world(at), mirror.at(enter), mirror.at(exit)) {
                scene.polyline(&piece, MIRROR_PEN);
            }
        }
    }
    if !waits {
        let marks = |places: Vec<DVec2>, kind: MarkKind| -> Vec<Mark> {
            places.into_iter().flat_map(|at| aim.images(at)).map(|image| Mark { at: image.world, kind }).collect()
        };
        scene
            .marks
            .extend(marks(picks.landmarks().iter().map(|anchor| anchor.on_packet).collect(), MarkKind::Landmark));
        let held = gesture.first().into_iter().chain(aimed).filter_map(|grip| match grip {
            Grip::Point(anchor) => Some(anchor.on_packet),
            Grip::Edge(_) | Grip::Spot(_) => None,
        });
        scene.marks.extend(marks(held.collect(), MarkKind::SnapTarget));
    }
    let lines: Vec<([DVec3; 2], Pen)> = match &proposal {
        Some(Ok(offer)) => bending_line(packet, &aim, paper.map(Arc::as_ref), offer)
            .into_iter()
            .flat_map(|(from, to)| aim.pieces(from, to))
            .map(|piece| (piece, Pen::VALLEY))
            .collect(),
        Some(Err(refusal)) => {
            refusal.line.iter().flat_map(|line| aim.line(line)).map(|piece| (piece, Pen::PROBLEM)).collect()
        }
        None => Vec::new(),
    };
    for (piece, pen) in &lines {
        scene.polyline(piece, *pen);
    }
    if metrics.touch
        && let Gesture::Dragging { pointer, .. } = gesture
    {
        aim.lens(ui, pointer, picks.landmarks(), aimed, &lines);
    }
    // The paper that bends as a ghost, and once the line waits the plane
    // with the bend made. While a point is dragged the plane stays as the
    // pointer meets it, so that the dots lie on the paper they stand for
    // (R34).
    let shown = match &proposal {
        Some(Ok(offer)) => {
            scene.ghost = paper.map(|paper| bending_ghost(paper, &offer.shaped, pose));
            if waits { Some(&offer.shaped) } else { paper }
        }
        _ => paper,
    };
    scene.paper = shown.map(|shown| Placed { geometry: Arc::clone(shown), pose });
    let camera = camera(ui, frame, subject_of(paper.map(Arc::as_ref)), rows_height);
    (ScreenOutput { scene, camera, pointer, animating: false, request: None }, command)
}

/// The bend line of `offer` on the paper that bends: of the layers it
/// crosses, those where the paper beside it moves between `now` and the
/// plane with the bend made, as segments of the sheet. With "Mirror" off
/// a line crosses both wings of the packet and bends one of them.
fn bending_line(packet: &Packet, aim: &Aim<'_>, now: Option<&PlaneGeometry>, offer: &BendOffer) -> Vec<(DVec2, DVec2)> {
    let lines = offer.bends.iter().filter_map(|bend| resolve_line(packet, &bend.line).ok());
    let crossed = lines.flat_map(|line| aim.on_paper(&line.line));
    let moves = |paper: DVec2| match now.map(|now| on_plane(now.panels(), paper)) {
        Some(Some(was)) => on_plane(offer.shaped.panels(), paper).is_some_and(|is| is.distance(was) > BENDS),
        _ => true,
    };
    crossed
        .filter(|&(from, to)| {
            let (middle, across) = ((from + to) / 2.0, (to - from).perp().normalize_or_zero() * BESIDE);
            moves(middle + across) || moves(middle - across)
        })
        .collect()
}

/// The panels of `bent` that lie elsewhere than the same paper of `now`:
/// the paper a bend that waits moves, as a ghost in the world.
fn bending_ghost(now: &PlaneGeometry, bent: &PlaneGeometry, pose: Pose) -> Ghost {
    let moved = bent.panels().iter().filter(|panel| {
        let mut corners = panel.paper_points().iter().zip(panel.outline());
        corners.any(|(&paper, &at)| on_plane(now.panels(), paper).is_none_or(|was| was.distance(at) > BENDS))
    });
    let polygons = moved.map(|panel| panel.outline().iter().map(|&at| pose.transform_point(at)).collect()).collect();
    Ghost { polygons, tone: GhostTone::Allowed }
}

/// The panels beside the view, or the open tab of the sheet on a phone.
/// The left panel holds the sliders and no list of the fold steps: the
/// Fold step has it (request 164).
fn side_panels(ui: &mut Ui, frame: &ScreenFrame<'_, FoldTab>, state: &FoldState, plane: &Plane) -> FromPanels {
    let only = |command: Option<Command>| FromPanels { command, pointed: None };
    match frame.areas.panels {
        PanelAreas::Sides { left, right } => {
            let from_left = widgets::panel(ui, "fold-left", left, |ui| {
                widgets::panel_title(ui, text::SHAPE);
                controls(ui, state, plane)
            });
            let from_right = widgets::panel(ui, "fold-right", right, |ui| {
                widgets::panel_title(ui, text::SHEET);
                let command = panels::sheet(ui, state, plane, Measured::ShapedPlane);
                widgets::separator(ui);
                widgets::panel_title(ui, text::BALANCE);
                panels::balance(ui, state, plane);
                command
            });
            FromPanels { command: from_left.command.or(from_right), ..from_left }
        }
        PanelAreas::Sheet { tab, body: Some(body) } => widgets::panel_body(ui, "fold-sheet", body, |ui| match tab {
            FoldTab::Steps => controls(ui, state, plane),
            FoldTab::Pattern => only(panels::crease_pattern(ui, state, plane)),
            FoldTab::Balance => {
                let command = panels::sheet(ui, state, plane, Measured::ShapedPlane);
                widgets::separator(ui);
                panels::balance(ui, state, plane);
                only(command)
            }
        }),
        PanelAreas::Sheet { body: None, .. } => FromPanels::default(),
    }
}

/// The row of the step list that holds a step, counted from 1.
fn row_of(state: &FoldState) -> impl Fn(usize) -> usize + '_ {
    |step| state.row_of_step(step)
}

/// What a control shows of a refused change.
fn refusal_under(ui: &mut Ui, state: &FoldState, control: impl Fn(ShapeControl) -> bool) {
    if let Some(refusal) = state.refused.as_ref().filter(|refusal| control(refusal.control)) {
        widgets::verdict(ui, &text::shape_refusal(&refusal.error, row_of(state)), Tone::Problem);
    }
}

/// Whether the two folds of `opening` are shaped apart, and its sliders:
/// the label and the steps each moves. One slider for a fold, or for a pair
/// shaped together; one per side for a pair shaped apart.
pub(super) fn opening_sliders(
    state: &FoldState,
    program: &FoldProgram,
    opening: &Opening,
) -> (bool, Vec<(String, Vec<usize>)>) {
    let Opening { steps, role } = opening;
    let name = text::opening(*role, row_of(state)(steps[0]));
    let angles: Vec<f64> = steps.iter().map(|&step| angle_of(program, step)).collect();
    let apart = steps.len() == 2 && (state.apart.holds(steps) || (angles[0] - angles[1]).abs() > 0.5);
    let sliders = if apart {
        steps.iter().enumerate().map(|(side, &step)| (text::side(&name, side), vec![step])).collect()
    } else {
        vec![(name, steps.clone())]
    };
    (apart, sliders)
}

/// The sliders of the bends: the label and the bends each moves, one or a
/// mirrored pair.
pub(super) fn bend_sliders(state: &FoldState, program: &FoldProgram) -> Vec<(String, Vec<usize>)> {
    let mut sliders = Vec::new();
    for at in 0..program.shape.bends.len() {
        let pair = state.insight.bend_pair(at);
        if pair.is_some_and(|(_, later)| later == at) {
            // Shown with its partner.
            continue;
        }
        let bends = pair.map_or_else(|| vec![at], |(a, b)| vec![a, b]);
        sliders.push((text::bend(sliders.len() + 1, bends.len()), bends));
    }
    sliders
}

/// A slider of the Shape step, as the player reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Slider {
    /// Its label, such as "Wing angle", "Fold 3, second side" or "Bend 1,
    /// both sides".
    pub label: String,
    /// The angle it shows, in degrees.
    pub degrees: f64,
}

/// The sliders the Shape step shows for `plane` with the shape `shape`,
/// top to bottom, with their values: the session journal says by them
/// which slider the player set (D63). Their labels come from the step list
/// of `plane` as it is now, not as the Shape step saw it at the start of
/// the frame, which may be one change behind.
pub fn sliders(state: &FoldState, plane: &Plane, shape: &Shape) -> Vec<Slider> {
    let mut insight = state.insight.clone();
    insight.refresh(plane);
    let state = &FoldState { insight, apart: state.apart.clone(), ..FoldState::default() };
    let program = &FoldProgram { shape: shape.clone(), ..plane.program().clone() };
    let folds = state.insight.openings.iter().flat_map(|opening| {
        let (_, sliders) = opening_sliders(state, program, opening);
        sliders.into_iter().map(|(label, steps)| Slider { label, degrees: angle_of(program, steps[0]) })
    });
    let bends = bend_sliders(state, program)
        .into_iter()
        .map(|(label, bends)| Slider { label, degrees: signed_angle(&program.shape.bends[bends[0]]) });
    folds.chain(bends).collect()
}

/// What the panels of the Shape step ask for in a frame, and what the
/// slider under the pointer or in the hand sets: the plane shows its fold
/// (row 102) and its handles (D128).
#[derive(Debug, Clone, Default)]
struct FromPanels {
    command: Option<Command>,
    pointed: Option<Sets>,
}

/// The sliders of the folds that open and of the bends.
fn controls(ui: &mut Ui, state: &FoldState, plane: &Plane) -> FromPanels {
    let program = plane.program();
    let mut command = None;
    let mut pointed = None;
    if let Some(dropped) = state.dropped {
        widgets::verdict(ui, &text::dropped(dropped), Tone::Guide);
    }
    if state.insight.openings.is_empty() {
        widgets::note(ui, text::NOTHING_OPENS);
    }
    // The folds without a slider, and why they have none.
    let shut: Vec<(usize, Held)> = state
        .insight
        .shut
        .iter()
        .filter_map(|shut| Some((row_of(state)(*shut.steps.first()?), shut.held(&program.steps))))
        .collect();
    for line in text::stay_shut(&shut, row_of(state)) {
        widgets::note(ui, &line);
    }
    for opening in &state.insight.openings {
        let steps = &opening.steps;
        let first = steps[0];
        let (apart, sliders) = opening_sliders(state, program, opening);
        for (label, steps) in sliders {
            let mut degrees = angle_of(program, steps[0]);
            let id = TestId::indexed("hinge", steps[0]);
            let response = widgets::labelled_slider(ui, id, &label, &mut degrees, 0.0..=SHUT, Unit::Degrees);
            if response.hovered() || response.dragged() || response.has_focus() {
                pointed = Some(Sets::Hinge(steps.clone()));
            }
            if response.changed() {
                command = Some(Command::Hinge { steps, degrees });
            }
        }
        if steps.len() == 2 {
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

    for (label, bends) in bend_sliders(state, program) {
        let at = bends[0];
        let mut degrees = signed_angle(&program.shape.bends[at]);
        let range = -BEND_LIMIT..=BEND_LIMIT;
        let response =
            widgets::labelled_slider(ui, TestId::indexed("bend", at), &label, &mut degrees, range, Unit::Degrees);
        if response.hovered() || response.dragged() || response.has_focus() {
            pointed = Some(Sets::Bend(bends.clone()));
        }
        if response.changed() {
            command = Some(Command::BendAngle { bends: bends.clone(), degrees });
        }
        if widgets::tool_button(ui, TestId::indexed("bend-remove", at), text::REMOVE_BEND, false, true).clicked() {
            command = Some(Command::BendRemove(bends.clone()));
        }
        refusal_under(ui, state, |control| matches!(control, ShapeControl::Bend(bend) if bends.contains(&bend)));
    }
    FromPanels { command, pointed }
}

#[cfg(test)]
mod tests {
    use paper_fold::{Preset, build, fold};

    use super::*;
    use crate::fold_stage::pick::Picks;

    fn dart() -> FoldProgram {
        Preset::ClassicDart.program()
    }

    #[test]
    fn a_fold_at_180_degrees_has_no_hinge_and_whole_degrees_are_kept() {
        let dart = dart();
        let packet = fold(&dart).expect("the dart folds");
        assert_eq!(angle_of(&dart, 6), 90.0);
        assert_eq!(angle_of(&dart, 5), SHUT);
        let folded = Folded::of(&packet);
        let wider = with_hinges(&dart, folded, &dart.shape.orientation, &[6, 7], 100.4);
        assert_eq!((angle_of(&wider, 6), angle_of(&wider, 7)), (100.0, 100.0));
        assert_eq!(wider.shape.orientation.up, dart.shape.orientation.up, "the wings are still above the keel");
        let shut = with_hinges(&dart, folded, &dart.shape.orientation, &[6, 7], 180.0);
        assert!(shut.shape.hinges.is_empty());
        let one = with_hinges(&dart, folded, &dart.shape.orientation, &[7], 30.0);
        assert_eq!(angle_of(&one, 6), 90.0);
        assert!((angle_of(&one, 7) - 30.0).abs() < 1e-9);
    }

    /// The angles of a plane give its nose and its upper side, in whatever
    /// order they are set. Only where the axis starts can depend on the
    /// order: an axis that still points the way the nose is found stays.
    #[test]
    fn the_orientation_does_not_depend_on_the_order_of_the_angles() {
        let mut bare = dart();
        bare.shape = Shape::default();
        let packet = fold(&bare).expect("the dart folds");
        let folded = Folded::of(&packet);
        let written = bare.shape.orientation;
        let set = |program: &FoldProgram, steps: &[usize], degrees: f64| {
            with_hinges(program, folded, &written, steps, degrees)
        };
        let keel_first = set(&set(&bare, &[5], 90.0), &[6, 7], 60.0);
        let wings_first = set(&set(&bare, &[6, 7], 60.0), &[5], 90.0);
        assert_eq!(keel_first, wings_first);
        assert!(build(&keel_first).is_ok(), "the dart shapes with the nose found");
        let back = set(&set(&keel_first, &[5], 180.0), &[6, 7], 90.0);
        let straight = set(&bare, &[6, 7], 90.0);
        assert_eq!(back.shape.hinges, straight.shape.hinges);
        let (back, straight) = (back.shape.orientation, straight.shape.orientation);
        assert!(same_nose(&packet, &back.axis, &straight.axis), "and not on the angles it had before");
        assert!(same_up(back.up, straight.up), "{back:?} against {straight:?}");
    }

    #[test]
    fn a_pair_of_bends_keeps_its_two_directions_when_the_angle_changes_sign() {
        let dart = crate::fold_stage::tests::dart_with_bent_corners();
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
        let preset = crate::fold_stage::tests::dart_with_bent_corners();
        let packet = fold(&preset).expect("the dart folds");
        let picks = Picks::of(&packet, Ticks::On, ViewFrom::Above);
        let anchor = |on_sheet: DVec2| {
            let place = packet.locate(PaperPoint(on_sheet)).expect("on the sheet");
            *picks.anchors().iter().find(|anchor| anchor.on_packet.distance(place) < 1e-9).expect("a point lies there")
        };
        let drawn = Draft::Through { from: anchor(DVec2::new(0.04, 0.0)), to: anchor(DVec2::new(0.0, 0.015)) };
        let draft = drawn.with_the_smaller_side_moving(&picks);
        let mut unbent = preset.shape.clone();
        unbent.bends.clear();
        let mirror = Some(MirrorLine::LongCentreLine);
        let offer = propose_bend(&packet, &unbent, draft, mirror, FlapPick::Suggested).expect("the corner bends");
        assert_eq!(offer.bends.len(), 2, "one bend per wing");
        assert_eq!((offer.flaps.chosen, offer.flaps.total), (FlapRun::top(1), 2), "the wing on top, of two");
        assert!(!offer.shaped.panels().is_empty());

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

        let alone = propose_bend(&packet, &unbent, draft, None, FlapPick::Suggested).expect("bends");
        assert_eq!(alone.bends.len(), 1, "without Mirror: one bend");
    }

    /// Every preset, then every corpus plane of the engine that folds.
    fn presets_and_corpus() -> Vec<(String, FoldProgram)> {
        let presets = Preset::ALL.into_iter().map(|preset| (preset.id().to_owned(), preset.program()));
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../paper-fold/tests/corpus");
        let mut files: Vec<_> = std::fs::read_dir(folder).expect("the corpus").flatten().map(|f| f.path()).collect();
        files.sort();
        let corpus = files.into_iter().filter_map(|path| {
            let program = paper_fold::parse_program(&std::fs::read_to_string(&path).ok()?).ok()?;
            Some((path.file_name()?.to_string_lossy().into_owned(), program))
        });
        presets.chain(corpus).filter(|(_, program)| fold(program).is_ok()).collect()
    }

    /// Review R9: a press on a slider that does not move it, or a slider
    /// moved away and back, leaves the program as it was, so the plane
    /// does not count as changed. The nose found again for the angles was
    /// the nose the program's axis gives, written in another form.
    #[test]
    fn a_slider_set_to_its_angle_or_moved_away_and_back_leaves_the_program_as_it_was() {
        let mut checked = 0;
        for (name, program) in presets_and_corpus() {
            let mut plane = Plane::new(crate::plane::Origin::BlankSheet);
            plane.set_program(program.clone());
            let mut insight = super::super::steps::Insight::default();
            insight.refresh(&plane);
            let folded = Folded::of(plane.packet());
            // A plane whose axis is not the one the screen finds gets that
            // one with its first change, and keeps it from then on.
            let written = program.shape.orientation;
            let found = with_its_nose_found(program.clone(), folded, &written) == program;
            for opening in &insight.openings {
                let degrees = angle_of(&program, opening.steps[0]);
                if opening.steps.iter().any(|&step| angle_of(&program, step) != degrees) {
                    continue;
                }
                let set =
                    |from: &FoldProgram, degrees: f64| with_hinges(from, folded, &written, &opening.steps, degrees);
                assert_eq!(set(&program, degrees), program, "{name}, steps {:?} set to {degrees}°", opening.steps);
                if found && build(&program).is_ok() {
                    // Also a slider that turns the nose found by more than
                    // 0.1° on the way, as the keel of some presets does
                    // (weakness row 25).
                    let away = if degrees > 90.0 { degrees - 10.0 } else { degrees + 10.0 };
                    assert_eq!(set(&set(&program, away), degrees), program, "{name}, steps {:?}", opening.steps);
                    checked += 1;
                }
            }
        }
        assert!(checked >= 18, "only {checked} sliders moved away and back");
    }

    #[test]
    fn a_point_of_the_paper_is_found_on_the_shaped_plane() {
        let geometry = build(&dart()).expect("the dart shapes");
        let panel = &geometry.panels()[0];
        let middle = panel.paper_points().iter().sum::<DVec2>() / panel.paper_points().len() as f64;
        let found = on_plane(geometry.panels(), middle).expect("the middle of a panel lies on it");
        let wanted = panel.outline().iter().sum::<DVec3>() / panel.outline().len() as f64;
        assert!(found.distance(wanted) < 1e-9, "{found} against {wanted}");
        assert!(on_plane(geometry.panels(), DVec2::new(5.0, 5.0)).is_none());
    }
}
