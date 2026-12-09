//! The throw screen: the Throw step of D18.
//!
//! # Entry points
//!
//! ```text
//! pub const TOP_BAR_BUTTONS: usize
//! pub fn show(
//!     ui: &mut egui::Ui,
//!     frame: &ScreenFrame<'_, ThrowTab>,
//!     stage: &mut ThrowStage,
//!     state: &mut ThrowState,
//! ) -> ScreenOutput
//! impl ThrowStage { pub fn enter(plane: FlightReady, state: &mut ThrowState) -> ThrowStage }
//! ```
//!
//! The shell calls [`show`] once per frame while the Throw step is open. The
//! contract is described in the README, section "Screens", and in
//! [`crate::screen`].
//!
//! # How the screen works
//!
//! A frame runs in this order: read the pointer and the keys on the 3D view
//! ([`Controls`]); draw the panels, the tool row and the result card, which
//! return at most one [`Command`]; advance the stage with both
//! ([`Session::advance`]); then build the scene and the camera from the new
//! stage.
//!
//! | Module | What it holds |
//! |---|---|
//! | `settings` | The throw settings, the charge gauge's scale, the aim of the pointer, the seeded release error and the scatter of a series. |
//! | `flight` | A flight in progress with its budget of physics steps per frame, and a finished flight to read and replay. |
//! | `classify` | What happened in a flight, from its trajectory. |
//! | `camera` | The camera that follows the plane. |
//! | `record` | The flight record drawing and the throws it keeps. |
//! | `hud` | The charge gauge and the cancel field over the view. |
//! | `panels` | The throw panel, the flight panel, the tool row, the result card. |
//! | `text` | Every word the screen shows. |
//!
//! The stage is one enum, [`Phase`]: a plane in the hand, in flight, landed,
//! replayed, or a series of twenty throws. What must survive leaving the
//! step (the settings, the flight record) is in [`ThrowState`].

pub mod classify;
pub mod flight;
pub mod settings;
pub mod text;

mod camera;
mod hud;
mod panels;
mod record;

use std::sync::Arc;

use egui::{Event, Key, PointerButton, Pos2, Rect, TouchPhase, Ui};
use paper_flight::{Environment, ModelError, RigidState, SimulationError, ThrowParams};
use paper_geom::{Angle, DVec3};
use paper_render::{Camera, Pose};

use self::camera::{CameraMode, Follow};
use self::classify::{FlightClass, classify};
use self::flight::{Airframe, End, FAST_STEPS_PER_FRAME, Flight, Flown, Pace, Path, Reading};
use self::panels::Command;
use self::record::Log;
use self::settings::{Charge, ReleaseAngles, ThrowMode, ThrowSettings, aim, released, scattered};
use crate::plane::FlightReady;
use crate::screen::{CameraRequest, Mark, MarkKind, Placed, Pointer, Request, SceneContent, ScreenFrame, ScreenOutput};
use crate::state::Step;
use crate::ui::pen::Pen;
use crate::ui::registry::TestId;
use crate::ui::widgets::{self, Tab};
use crate::view::{Bounds, Orbit};

/// How many buttons this screen puts into the top bar.
pub const TOP_BAR_BUTTONS: usize = 0;

/// How many throws "Throw it 20 times" makes (D18).
pub const SERIES_THROWS: usize = 20;
/// The most points the line of one throw of a series has: twenty of them
/// are drawn in the hall at once.
const SERIES_LINE_POINTS: usize = 48;
/// The most points of the trail behind the plane.
const TRAIL_POINTS: usize = 240;

/// The camera while the plane is in the hand: over the thrower's shoulder,
/// down the hall, far enough back that the hall shows ahead of the plane.
const HAND_YAW: Angle = Angle::from_degrees(14.0);
const HAND_PITCH: Angle = Angle::from_degrees(9.0);
const HAND_ROOM: f64 = 2.6;
/// The camera the player turns around a flying plane, before their turn.
const FREE_PITCH: Angle = Angle::from_degrees(14.0);
const FREE_ROOM: f64 = 7.0;
/// The camera on a finished series: from above, all landings in view.
const SERIES_PITCH: Angle = Angle::from_degrees(32.0);
const SERIES_ROOM: f64 = 1.1;

/// The drawn arc shows the path without air for this many metres (D18).
const ARC_LENGTH: f64 = 4.0;
/// Seconds between two points of the arc.
const ARC_STEP: f64 = 0.02;
/// While a throw is charged, the hand draws the plane back by up to this
/// many metres, as an arm does.
const DRAW_BACK: f64 = 0.3;
/// Seconds after a landing in which a press on the view does not start the
/// next throw: a second click of a player who skipped to the end.
const LANDED_GUARD: f64 = 0.35;
/// Seconds the screen keeps drawing after something jumped, so that the
/// following camera can come to rest.
const SETTLE: f64 = 1.5;
/// The speed of a replay in slow motion.
const SLOW_MOTION: f64 = 0.25;

/// The tabs of the sheet on a phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThrowTab {
    #[default]
    Throw,
    Flight,
}

impl Tab for ThrowTab {
    const ALL: &'static [ThrowTab] = &[ThrowTab::Throw, ThrowTab::Flight];

    fn label(self) -> &'static str {
        text::tab(self)
    }

    fn test_id(self) -> TestId {
        TestId::new(match self {
            ThrowTab::Throw => "tab-throw",
            ThrowTab::Flight => "tab-flight",
        })
    }
}

/// What the throw screen keeps between visits.
#[derive(Debug, Clone, PartialEq)]
pub struct ThrowState {
    pub tab: ThrowTab,
    pub mode: ThrowMode,
    /// The exact fields (D18): launch speed in metres per second, and the
    /// angles. After any throw they hold the values of that throw.
    pub speed: f64,
    pub angles: ReleaseAngles,
    /// How many throws were made. The seed of the next throw's random part,
    /// so the same actions give the same throws.
    throws: u64,
    /// The flight record: the throws of the plane last thrown.
    log: Log,
}

impl Default for ThrowState {
    /// A casual throw: 6 m/s (research note 08, "Throw parameter ranges and
    /// defaults").
    fn default() -> Self {
        ThrowState {
            tab: ThrowTab::default(),
            mode: ThrowMode::default(),
            speed: 6.0,
            angles: ReleaseAngles::default(),
            throws: 0,
            log: Log::default(),
        }
    }
}

impl ThrowState {
    /// The throw the exact fields describe.
    pub fn settings(&self) -> ThrowSettings {
        ThrowSettings { speed: self.speed, angles: self.angles }
    }

    fn hold(&mut self, thrown: ThrowSettings) {
        self.speed = thrown.speed;
        self.angles = thrown.angles;
    }
}

/// The throw stage while it is open.
#[derive(Debug, Clone)]
pub struct ThrowStage {
    plane: FlightReady,
    /// The throwing, or why this plane cannot fly at all.
    session: Result<Box<Session>, ModelError>,
}

impl ThrowStage {
    /// The stage as the player enters the Throw step with `plane`. `state`
    /// is what the screen kept from earlier visits: the flight record stays
    /// if it is this plane's, and starts empty otherwise.
    pub fn enter(plane: FlightReady, state: &mut ThrowState) -> Self {
        state.log.open_for(&plane);
        let session = Airframe::new(plane.geometry()).map(|airframe| Box::new(Session::new(airframe, &plane)));
        ThrowStage { plane, session }
    }

    pub fn plane(&self) -> &FlightReady {
        &self.plane
    }
}

/// One visit to the Throw step with a plane that can fly.
#[derive(Debug, Clone)]
struct Session {
    airframe: Airframe,
    environment: Environment,
    /// The radius of a sphere around the plane, for the cameras.
    radius: f64,
    phase: Phase,
    camera: CameraMode,
    /// The following camera. `None` until it next shows a flight: it then
    /// starts from the picture on screen.
    chase: Option<Follow>,
    /// The following camera jumps to the plane in the next frame instead of
    /// flying there: the replay shows another moment of the flight.
    cut: bool,
    /// The plane in the hand for the settings it was last shown with.
    hand: Option<(ThrowSettings, Option<RigidState>)>,
    /// Seconds for which the screen still asks for frames. See [`SETTLE`].
    settle: f64,
}

/// What the stage is doing.
#[derive(Debug, Clone)]
enum Phase {
    /// The plane is in the hand.
    Aiming(Aiming),
    Flying(Flying),
    Landed(Landed),
    Replay(Replay),
    /// "Throw it 20 times", being computed.
    Series(Series),
    SeriesDone(SeriesDone),
}

impl Default for Phase {
    fn default() -> Self {
        Phase::Aiming(Aiming::default())
    }
}

#[derive(Debug, Clone, Default)]
struct Aiming {
    hand: Hand,
    /// Why the last throw could not start.
    refused: Option<SimulationError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Hand {
    #[default]
    Open,
    Charging(Charging),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Charging {
    /// Seconds the press has lasted.
    held: f64,
    by: Trigger,
}

/// What charges a throw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trigger {
    /// The mouse button or a finger on the view.
    Pointer,
    /// The space key.
    Key,
}

/// How a throw was made, so that "Throw again" makes it the same way.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ThrowOrigin {
    Exact,
    /// By aim and hold: what the player aimed, before the error of the arm.
    Aimed {
        intended: ThrowSettings,
        charge: Charge,
    },
}

#[derive(Debug, Clone)]
struct Flying {
    flight: Flight,
    origin: ThrowOrigin,
    pace: Pace,
}

#[derive(Debug, Clone)]
struct Landed {
    flown: Flown,
    class: FlightClass,
    origin: ThrowOrigin,
    /// Seconds since the landing.
    shown_for: f64,
}

impl Landed {
    /// What the flight panel and the result card read of the landed plane.
    /// The distance is the one the flight model measured, where it did.
    fn reading(&self) -> Reading {
        let last = Reading::of(self.flown.last(), self.flown.duration());
        match self.flown.end {
            End::Touched(landing) => Reading { distance: landing.distance, ..last },
            End::CutOff | End::FoldedUp => last,
        }
    }
}

#[derive(Debug, Clone)]
struct Replay {
    landed: Landed,
    /// Seconds since release.
    time: f64,
    playing: bool,
    slow: bool,
}

#[derive(Debug, Clone)]
struct Series {
    /// The throw every throw of the series repeats.
    base: ThrowSettings,
    seed: u64,
    done: Vec<SeriesThrow>,
    /// The throw being computed.
    current: Option<Flight>,
}

#[derive(Debug, Clone)]
struct SeriesDone {
    throws: Vec<SeriesThrow>,
}

#[derive(Debug, Clone)]
struct SeriesThrow {
    path: Path,
    end: End,
    class: FlightClass,
}

/// What the player does on the 3D view and with the keys in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Controls {
    /// The free part of the view.
    view: Rect,
    /// Where the pointer moved to in this frame, over the view with no
    /// button down. A pointer that rests does not aim, so the arrow keys
    /// can.
    hover: Option<Pos2>,
    /// The main button or a finger went down on the view in this frame,
    /// here. Also when it came up again within the frame, as a tap does on
    /// a device that draws slowly.
    pressed: Option<Pos2>,
    /// Where the pointer is or last was, also beside the view.
    pointer: Option<Pos2>,
    /// The main button or a finger is down, and went down on the view.
    held: bool,
    /// The main button or a finger came up in this frame.
    released: bool,
    /// Escape, the right mouse button, a touch the system took away, or a
    /// second finger.
    cancelled: bool,
    /// A click on the view that was no drag.
    clicked: bool,
    /// The player turns or zooms the view: a drag, the wheel, two fingers.
    turning: bool,
    space: KeyHold,
    /// Presses of the arrow keys: to the right, and up.
    nudge: (i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct KeyHold {
    pressed: bool,
    down: bool,
    released: bool,
}

impl Controls {
    fn read(ui: &Ui, frame: &ScreenFrame<'_, ThrowTab>) -> Controls {
        let response = &frame.view.response;
        // Asked before `ui.input`: each of these reads egui's state itself.
        let on_view = response.is_pointer_button_down_on();
        let (hovered, hover, clicked, dragged) =
            (response.hovered(), response.hover_pos(), response.clicked(), response.dragged());
        // A key belongs to the control that has the focus, such as a slider
        // the player reached with the tab key.
        let keys_free = response.has_focus() || ui.memory(|memory| memory.focused().is_none());
        let fingers = ui.ctx().multi_touch().map_or(0, |touch| touch.num_touches);
        ui.input(|input| {
            let pointer = &input.pointer;
            let taken_away =
                input.events.iter().any(|event| matches!(event, Event::Touch { phase: TouchPhase::Cancel, .. }));
            let presses = |key: Key| if keys_free { input.num_presses(key) as i32 } else { 0 };
            let wheel = hovered && (input.smooth_scroll_delta.y != 0.0 || input.zoom_delta() != 1.0);
            Controls {
                view: frame.view.rect,
                hover: hover.filter(|_| !pointer.any_down() && pointer.delta() != egui::Vec2::ZERO),
                pressed: pointer.interact_pos().filter(|_| pointer.primary_pressed() && (on_view || clicked)),
                pointer: pointer.interact_pos(),
                held: on_view && pointer.primary_down(),
                released: pointer.primary_released(),
                cancelled: input.key_pressed(Key::Escape)
                    || pointer.button_pressed(PointerButton::Secondary)
                    || taken_away
                    || fingers >= 2,
                clicked,
                turning: dragged || wheel || (on_view && fingers >= 2),
                space: KeyHold {
                    pressed: keys_free && input.key_pressed(Key::Space),
                    down: input.key_down(Key::Space),
                    released: input.key_released(Key::Space),
                },
                nudge: (
                    presses(Key::ArrowRight) - presses(Key::ArrowLeft),
                    presses(Key::ArrowUp) - presses(Key::ArrowDown),
                ),
            }
        })
    }
}

/// Draws the throw screen for one frame. See the module documentation.
pub fn show(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, ThrowTab>,
    stage: &mut ThrowStage,
    state: &mut ThrowState,
) -> ScreenOutput {
    let ThrowStage { plane, session } = stage;
    match session {
        Ok(session) => session.show(ui, frame, plane, state),
        Err(error) => grounded(ui, frame, plane, error),
    }
}

/// The screen for a plane that cannot fly: it says why, and offers the way
/// back to the Fold step.
fn grounded(ui: &mut Ui, frame: &ScreenFrame<'_, ThrowTab>, plane: &FlightReady, error: &ModelError) -> ScreenOutput {
    let command = panels::grounded(ui, &frame.areas, text::cannot_fly(error));
    let spot = release_point();
    let scene = SceneContent {
        paper: Some(Placed { geometry: Arc::clone(plane.geometry()), pose: Pose::at(spot) }),
        ..SceneContent::default()
    };
    let camera = hand_camera(Bounds::of(plane.geometry(), Pose::at(spot)).map_or(0.0, |bounds| bounds.radius));
    let request = (command == Some(Command::ChangePlane)).then_some(Request::GoTo(Step::Fold));
    ScreenOutput { request, ..ScreenOutput::new(scene, camera) }
}

/// Where the thrower lets go of the plane.
fn release_point() -> DVec3 {
    DVec3::new(0.0, ThrowParams::default().release_height, 0.0)
}

/// The camera over the thrower's shoulder for a plane of `radius`.
fn hand_camera(radius: f64) -> CameraRequest {
    let subject = Bounds { centre: release_point(), radius };
    CameraRequest::Orbit(Orbit { subject, yaw: HAND_YAW, pitch: HAND_PITCH, room: HAND_ROOM })
}

impl Session {
    fn new(airframe: Airframe, plane: &FlightReady) -> Session {
        let radius = Bounds::of(plane.geometry(), Pose::at(DVec3::ZERO)).map_or(0.0, |bounds| bounds.radius);
        Session {
            airframe,
            environment: Environment::default(),
            radius,
            phase: Phase::default(),
            camera: CameraMode::default(),
            chase: None,
            cut: false,
            hand: None,
            settle: 0.0,
        }
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        frame: &ScreenFrame<'_, ThrowTab>,
        plane: &FlightReady,
        state: &mut ThrowState,
    ) -> ScreenOutput {
        let metrics = widgets::metrics(ui);
        let controls = Controls::read(ui, frame);
        let command = panels::show(ui, frame, self, state, metrics.touch);
        let on_screen = frame.view.projection.camera;
        let request = self.advance(state, &controls, command, frame.dt, &on_screen, metrics.touch);

        if let Phase::Aiming(Aiming { hand: Hand::Charging(charging), .. }) = &self.phase {
            let hand = frame.view.to_screen(release_point()).unwrap_or(frame.view.rect.center());
            let (at, above) = match charging.by {
                Trigger::Pointer => (controls.pointer.unwrap_or(hand), metrics.touch),
                Trigger::Key => (hand, false),
            };
            hud::charge_gauge(ui, hud::gauge_rect(at, above, frame.view.rect), Charge::after(charging.held));
            if charging.by == Trigger::Pointer {
                let field = hud::cancel_rect(frame.view.rect, metrics);
                hud::cancel_field(ui, field, controls.pointer.is_some_and(|at| field.contains(at)));
            }
        }

        let aspect = f64::from(frame.view.rect.width() / frame.view.rect.height().max(1.0));
        let scene = self.scene(plane, state);
        let camera = self.film(frame.dt, aspect, &on_screen);
        ScreenOutput { scene, camera, pointer: self.pointer(), animating: self.animating(), request }
    }

    /// One frame of the stage: what the player did, and `dt` seconds.
    fn advance(
        &mut self,
        state: &mut ThrowState,
        controls: &Controls,
        command: Option<Command>,
        dt: f64,
        on_screen: &Camera,
        touch: bool,
    ) -> Option<Request> {
        if command == Some(Command::ChangePlane) {
            return Some(Request::GoTo(Step::Fold));
        }
        if command.is_some() {
            self.settle = SETTLE;
        }
        let shows_flight = matches!(self.phase, Phase::Flying(_) | Phase::Landed(_) | Phase::Replay(_));
        if command == Some(Command::Follow) {
            self.camera = CameraMode::Follow;
        } else if controls.turning && shows_flight && self.camera == CameraMode::Follow {
            self.camera = CameraMode::Free;
        }
        self.settle = (self.settle - dt).max(0.0);

        let cancel_field = hud::cancel_rect(controls.view, crate::ui::theme::Metrics::new(touch));
        self.phase = match (command, std::mem::take(&mut self.phase)) {
            (Some(Command::Throw), _) => self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen),
            (Some(Command::Series), _) => {
                let series = Series { base: state.settings(), seed: state.throws, done: Vec::new(), current: None };
                state.throws += SERIES_THROWS as u64;
                self.series(series, state, None)
            }
            (_, Phase::Aiming(aiming)) => self.aiming(aiming, state, controls, dt, on_screen, cancel_field),
            (command, Phase::Flying(flying)) => self.flying(flying, state, controls, command, dt),
            (command, Phase::Landed(mut landed)) => {
                landed.shown_for += dt;
                let rested = landed.shown_for >= LANDED_GUARD;
                match command {
                    Some(Command::Replay) => {
                        self.cut = true;
                        Phase::Replay(Replay { landed, time: 0.0, playing: true, slow: false })
                    }
                    _ => match self.next_throw(state, controls, command, landed.origin, rested, on_screen) {
                        Some(next) => next,
                        None => Phase::Landed(landed),
                    },
                }
            }
            (command, Phase::Replay(replay)) => self.replay(replay, controls, command, dt),
            (command, Phase::Series(series)) => self.series(series, state, command),
            (command, Phase::SeriesDone(done)) => {
                match self.next_throw(state, controls, command, ThrowOrigin::Exact, true, on_screen) {
                    Some(next) => next,
                    None => Phase::SeriesDone(done),
                }
            }
        };
        None
    }

    /// Starts the flight of `thrown`, or says why it cannot start.
    fn launch(
        &mut self,
        state: &mut ThrowState,
        thrown: ThrowSettings,
        origin: ThrowOrigin,
        on_screen: &Camera,
    ) -> Phase {
        match Flight::start(&self.airframe, thrown, self.environment) {
            Ok(flight) => {
                state.hold(thrown);
                state.throws += 1;
                self.camera = CameraMode::Follow;
                self.chase = Some(Follow::from(on_screen));
                Phase::Flying(Flying { flight, origin, pace: Pace::RealTime })
            }
            Err(error) => Phase::Aiming(Aiming { hand: Hand::Open, refused: Some(error) }),
        }
    }

    /// Throws what the player aimed, with the error of a real arm.
    fn release(
        &mut self,
        state: &mut ThrowState,
        intended: ThrowSettings,
        charge: Charge,
        on_screen: &Camera,
    ) -> Phase {
        let thrown = released(intended, charge, state.throws);
        self.launch(state, thrown, ThrowOrigin::Aimed { intended, charge }, on_screen)
    }

    /// "Throw again": the same settings at once. By aim and hold that is
    /// the same aim and strength with a new error of the arm; with exact
    /// values it is the exact fields as they stand.
    fn again(&mut self, state: &mut ThrowState, origin: ThrowOrigin, on_screen: &Camera) -> Phase {
        match (state.mode, origin) {
            (ThrowMode::Exact, _) => self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen),
            (ThrowMode::AimAndHold, ThrowOrigin::Aimed { intended, charge }) => {
                self.release(state, intended, charge, on_screen)
            }
            (ThrowMode::AimAndHold, ThrowOrigin::Exact) => {
                let intended = state.settings();
                self.release(state, intended, Charge::for_speed(intended.speed), on_screen)
            }
        }
    }

    fn aiming(
        &mut self,
        aiming: Aiming,
        state: &mut ThrowState,
        controls: &Controls,
        dt: f64,
        on_screen: &Camera,
        cancel_field: Rect,
    ) -> Phase {
        let aim_at = |state: &mut ThrowState, at: Pos2| {
            (state.angles.elevation, state.angles.heading) = aim::at(at, controls.view);
        };
        match (state.mode, aiming.hand) {
            (ThrowMode::Exact, _) if controls.space.pressed => {
                self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen)
            }
            (ThrowMode::Exact, _) => Phase::Aiming(Aiming { hand: Hand::Open, ..aiming }),
            (ThrowMode::AimAndHold, Hand::Open) => {
                if controls.nudge != (0, 0) {
                    state.angles = aim::nudged(state.angles, controls.nudge.0, controls.nudge.1);
                }
                if let Some(at) = controls.hover.or(controls.pressed) {
                    aim_at(state, at);
                }
                let by = match (controls.pressed, controls.space.pressed) {
                    (Some(_), _) => Some(Trigger::Pointer),
                    (None, true) => Some(Trigger::Key),
                    (None, false) => None,
                };
                match by {
                    Some(by) => {
                        Phase::Aiming(Aiming { hand: Hand::Charging(Charging { held: 0.0, by }), refused: None })
                    }
                    None => Phase::Aiming(aiming),
                }
            }
            (ThrowMode::AimAndHold, Hand::Charging(charging)) => {
                if controls.cancelled {
                    return Phase::default();
                }
                let held = charging.held + dt;
                if controls.nudge != (0, 0) {
                    state.angles = aim::nudged(state.angles, controls.nudge.0, controls.nudge.1);
                }
                let let_go = match charging.by {
                    Trigger::Pointer => {
                        if let Some(at) = controls.pointer {
                            aim_at(state, at);
                        }
                        if (controls.released || !controls.held)
                            && controls.pointer.is_some_and(|at| cancel_field.contains(at))
                        {
                            return Phase::default();
                        }
                        controls.released || !controls.held
                    }
                    Trigger::Key => {
                        if let Some(at) = controls.hover {
                            aim_at(state, at);
                        }
                        controls.space.released || !controls.space.down
                    }
                };
                if let_go {
                    let charge = Charge::after(held);
                    self.release(state, aimed(state, charge), charge, on_screen)
                } else {
                    Phase::Aiming(Aiming { hand: Hand::Charging(Charging { held, ..charging }), refused: None })
                }
            }
        }
    }

    fn flying(
        &mut self,
        mut flying: Flying,
        state: &mut ThrowState,
        controls: &Controls,
        command: Option<Command>,
        dt: f64,
    ) -> Phase {
        if controls.clicked || controls.space.pressed || command == Some(Command::Skip) {
            flying.pace = Pace::Fast;
        }
        match flying.flight.advance(dt, flying.pace) {
            None => Phase::Flying(flying),
            Some(end) => {
                let flown = flying.flight.flown(end);
                state.log.add(flown.path(record::LINE_POINTS));
                self.settle = SETTLE;
                Phase::Landed(Landed { class: classify(&flown), flown, origin: flying.origin, shown_for: 0.0 })
            }
        }
    }

    /// The next throw from a result: "Throw again", the space key, or by
    /// aim and hold a press on the view, which starts to charge at once.
    /// `rested` is false just after a landing, when a press is still the
    /// player's last click on the flight.
    fn next_throw(
        &mut self,
        state: &mut ThrowState,
        controls: &Controls,
        command: Option<Command>,
        origin: ThrowOrigin,
        rested: bool,
        on_screen: &Camera,
    ) -> Option<Phase> {
        if command == Some(Command::ThrowAgain) {
            return Some(self.again(state, origin, on_screen));
        }
        let charge =
            |by: Trigger| Phase::Aiming(Aiming { hand: Hand::Charging(Charging { held: 0.0, by }), refused: None });
        match state.mode {
            ThrowMode::Exact => controls.space.pressed.then(|| self.again(state, origin, on_screen)),
            ThrowMode::AimAndHold => match (controls.pressed.filter(|_| rested), controls.space.pressed) {
                (Some(at), _) => {
                    (state.angles.elevation, state.angles.heading) = aim::at(at, controls.view);
                    Some(charge(Trigger::Pointer))
                }
                (None, true) => Some(charge(Trigger::Key)),
                (None, false) => None,
            },
        }
    }

    fn replay(&mut self, mut replay: Replay, controls: &Controls, command: Option<Command>, dt: f64) -> Phase {
        let duration = replay.landed.flown.duration();
        let toggle = command == Some(Command::TogglePlay) || controls.space.pressed;
        match command {
            Some(Command::CloseReplay) => {
                self.cut = true;
                return Phase::Landed(replay.landed);
            }
            Some(Command::Scrub(time)) => {
                replay.time = time.clamp(0.0, duration);
                replay.playing = false;
                self.cut = true;
            }
            Some(Command::ToggleSlow) => replay.slow = !replay.slow,
            _ => {}
        }
        if toggle {
            replay.playing = !replay.playing;
            // Play at the end starts over.
            if replay.playing && replay.time >= duration {
                replay.time = 0.0;
                self.cut = true;
            }
        }
        if replay.playing {
            replay.time += dt * if replay.slow { SLOW_MOTION } else { 1.0 };
            if replay.time >= duration {
                replay.time = duration;
                replay.playing = false;
                self.settle = SETTLE;
            }
        }
        Phase::Replay(replay)
    }

    /// One frame of "Throw it 20 times": as many physics steps as a fast
    /// frame may run, over as many throws as they reach.
    fn series(&mut self, mut series: Series, state: &mut ThrowState, command: Option<Command>) -> Phase {
        if command == Some(Command::StopSeries) {
            return Phase::default();
        }
        let mut budget = FAST_STEPS_PER_FRAME;
        while budget > 0 && series.done.len() < SERIES_THROWS {
            let mut flight = match series.current.take() {
                Some(flight) => flight,
                None => {
                    let thrown = scattered(series.base, series.seed, series.done.len());
                    match Flight::start(&self.airframe, thrown, self.environment) {
                        Ok(flight) => flight,
                        Err(error) => return Phase::Aiming(Aiming { hand: Hand::Open, refused: Some(error) }),
                    }
                }
            };
            let (ran, end) = flight.run(budget);
            // A throw that ends at once still uses up a step, so the loop ends.
            budget -= ran.clamp(1, budget);
            match end {
                None => series.current = Some(flight),
                Some(end) => {
                    let flown = flight.flown(end);
                    let path = flown.path(SERIES_LINE_POINTS);
                    state.log.add(path.clone());
                    series.done.push(SeriesThrow { path, end, class: classify(&flown) });
                }
            }
        }
        if series.done.len() == SERIES_THROWS {
            self.settle = SETTLE;
            Phase::SeriesDone(SeriesDone { throws: series.done })
        } else {
            Phase::Series(series)
        }
    }

    /// The plane a flight shows now, if the stage shows a flight.
    fn flying_plane(&self) -> Option<RigidState> {
        match &self.phase {
            Phase::Flying(flying) => Some(flying.flight.state()),
            Phase::Landed(landed) => Some(*landed.flown.last()),
            Phase::Replay(replay) => Some(replay.landed.flown.state_at(replay.time)),
            Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
        }
    }

    /// The plane in the hand for a throw of `pending`: where the flight
    /// would start, as the simulation says. `None` for a throw that cannot
    /// start; the plane is then shown level.
    fn in_hand(&mut self, pending: ThrowSettings) -> Option<RigidState> {
        match &self.hand {
            Some((shown, state)) if *shown == pending => *state,
            _ => {
                let state = Flight::start(&self.airframe, pending, self.environment).ok().map(|flight| flight.state());
                self.hand = Some((pending, state));
                state
            }
        }
    }

    fn scene(&mut self, plane: &FlightReady, state: &ThrowState) -> SceneContent {
        let mut scene = SceneContent::default();
        let level = Pose::at(release_point() - self.airframe.model().center_of_mass());
        // The plane of a flight; the cases below place the others.
        let mut pose = self.flying_plane().map_or(level, |flying| flight::pose(&flying, self.airframe.model()));
        match &self.phase {
            Phase::Aiming(aiming) => {
                let pending = pending(state, &aiming.hand);
                let charge = match aiming.hand {
                    Hand::Charging(charging) => Charge::after(charging.held),
                    Hand::Open => Charge::EMPTY,
                };
                if let Some(release) = self.in_hand(pending) {
                    scene.polyline(&arc(&release, self.environment.gravity), Pen::PENCIL);
                    pose = flight::pose(&release, self.airframe.model());
                    pose.translation -= release.velocity.normalize_or_zero() * DRAW_BACK * charge.fraction();
                }
            }
            Phase::Flying(flying) => {
                let kept = flying.flight.kept();
                let trail = Path::through(kept.iter().map(|state| state.position), kept.len(), TRAIL_POINTS);
                scene.polyline(trail.points(), Pen::PENCIL);
                if let Some(last) = trail.points().last() {
                    scene.polyline(&[*last, flying.flight.state().position], Pen::PENCIL);
                }
            }
            Phase::Landed(landed) => {
                scene.polyline(landed.flown.path(TRAIL_POINTS).points(), Pen::PENCIL);
                scene.marks.extend(touch_mark(&landed.flown.end));
            }
            Phase::Replay(replay) => {
                let flown = &replay.landed.flown;
                let so_far: Vec<DVec3> = flown
                    .states()
                    .take_while(|(time, _)| *time <= replay.time)
                    .map(|(_, state)| state.position)
                    .collect();
                let trail = Path::through(so_far.iter().copied(), so_far.len(), TRAIL_POINTS);
                scene.polyline(trail.points(), Pen::PENCIL);
                if let Some(last) = trail.points().last() {
                    scene.polyline(&[*last, flown.state_at(replay.time).position], Pen::PENCIL);
                }
            }
            Phase::Series(Series { done: throws, .. }) | Phase::SeriesDone(SeriesDone { throws }) => {
                for throw in throws {
                    scene.polyline(throw.path.points(), Pen::PENCIL);
                    scene.marks.extend(touch_mark(&throw.end));
                }
            }
        }
        scene.paper = Some(Placed { geometry: Arc::clone(plane.geometry()), pose });
        scene
    }

    /// The camera of this frame. `on_screen` is the picture the player
    /// sees, from which the following camera starts.
    fn film(&mut self, dt: f64, aspect: f64, on_screen: &Camera) -> CameraRequest {
        match (self.flying_plane(), &self.phase) {
            (Some(plane), _) => match self.camera {
                CameraMode::Follow => {
                    let chase = self.chase.get_or_insert_with(|| Follow::from(on_screen));
                    if std::mem::take(&mut self.cut) {
                        chase.cut_to(&plane, &self.environment.hall, aspect);
                    } else {
                        chase.follow(&plane, &self.environment.hall, aspect, dt);
                    }
                    CameraRequest::Set(chase.camera())
                }
                CameraMode::Free => {
                    self.chase = None;
                    let subject = Bounds { centre: plane.position, radius: self.radius };
                    CameraRequest::Orbit(Orbit { subject, yaw: HAND_YAW, pitch: FREE_PITCH, room: FREE_ROOM })
                }
            },
            (None, Phase::SeriesDone(done)) => {
                let points = done.throws.iter().filter_map(|throw| throw.path.points().last());
                let (low, high) = points
                    .fold((release_point(), release_point()), |(low, high), point| (low.min(*point), high.max(*point)));
                let subject = Bounds { centre: (low + high) / 2.0, radius: (high - low).length() / 2.0 + self.radius };
                CameraRequest::Orbit(Orbit { subject, yaw: HAND_YAW, pitch: SERIES_PITCH, room: SERIES_ROOM })
            }
            (None, _) => hand_camera(self.radius),
        }
    }

    /// While a throw is charged, the pointer on the view belongs to the
    /// throw, not to the camera.
    fn pointer(&self) -> Pointer {
        match &self.phase {
            Phase::Aiming(Aiming { hand: Hand::Charging(_), .. }) => Pointer::Screen,
            _ => Pointer::Camera,
        }
    }

    fn animating(&self) -> bool {
        let moving = match &self.phase {
            Phase::Aiming(aiming) => aiming.hand != Hand::Open,
            Phase::Flying(_) | Phase::Series(_) => true,
            Phase::Replay(replay) => replay.playing,
            Phase::Landed(_) | Phase::SeriesDone(_) => false,
        };
        moving || self.settle > 0.0
    }
}

/// The throw a release right now would make, before the error of the arm.
fn pending(state: &ThrowState, hand: &Hand) -> ThrowSettings {
    match (state.mode, hand) {
        (ThrowMode::Exact, _) => state.settings(),
        (ThrowMode::AimAndHold, Hand::Charging(charging)) => aimed(state, Charge::after(charging.held)),
        (ThrowMode::AimAndHold, Hand::Open) => aimed(state, Charge::EMPTY),
    }
}

/// What the player aims by aim and hold with `charge`: the direction of the
/// pointer, the tilt of the exact fields, the wings level.
fn aimed(state: &ThrowState, charge: Charge) -> ThrowSettings {
    ThrowSettings { speed: charge.speed(), angles: ReleaseAngles { bank: Angle::ZERO, ..state.angles } }
}

/// The first metres of the path of a throw released as `release`, without
/// air (D18): a parabola, cut at the floor.
fn arc(release: &RigidState, gravity: f64) -> Vec<DVec3> {
    let mut points = vec![release.position];
    let mut length = 0.0;
    let mut time = 0.0;
    while length < ARC_LENGTH && points.len() < 400 {
        time += ARC_STEP;
        let point = release.position + release.velocity * time - DVec3::Y * (gravity * time * time / 2.0);
        if point.y < 0.0 {
            break;
        }
        length += point.distance(points[points.len() - 1]);
        points.push(point);
    }
    points
}

/// A dot where a flight touched the hall.
fn touch_mark(end: &End) -> Option<Mark> {
    match end {
        End::Touched(landing) => Some(Mark { at: landing.point, kind: MarkKind::Landmark }),
        End::CutOff | End::FoldedUp => None,
    }
}

#[cfg(test)]
mod tests;
