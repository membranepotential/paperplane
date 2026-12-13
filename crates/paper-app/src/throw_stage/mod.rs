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
//! ([`Controls`](controls::Controls)); advance the stage with them and with
//! the frame's time ([`Session::advance`]); draw the panels, the tools
//! and the cards from the new stage, which return at most one [`Command`];
//! carry that out ([`Session::obey`]); then build the scene and the camera.
//! The panels therefore show the same moment as the view and the charge
//! gauge.
//!
//! | Module | What it holds |
//! |---|---|
//! | `session` | One visit to the step: the frame in order, the transitions of the phase, the throws they start. |
//! | `phase` | [`Phase`](phase::Phase), a variant per state of the step, and the data of each state. |
//! | `controls` | What the player does on the 3D view and with the keys in one frame, read from egui once. |
//! | `scene` | The 3D view of a session: the plane, its arrow, the trail, earlier throws, the camera. |
//! | `forces` | The force arrows (D115): where weight, lift and drag start, how long they are, their labels. |
//! | `arrow` | The throw arrow (D118): where it lies, which part a press takes hold of (D117), the values a drag of it sets. |
//! | `told` | What the stage tells the journal, the browser's test interface and the random player ([`Told`]). |
//! | `settings` | The throw settings, the aim, the charge gauge's scale, the seeded release error and the scatter of a series. |
//! | `flight` | A plane as a flight needs it, a flight in progress with its budget of physics steps per frame, and a finished flight with the report of `paper-flight` on it. Stiff or bending paper (D73) is chosen there, in `Stepper::new`. |
//! | `rest` | How a landed plane comes to rest: shown, not measured. |
//! | `camera` | The camera that follows the plane, and the player's own view. |
//! | `record` | The flight record drawing and what the screen keeps of a plane. |
//! | `balance` | The balance drawing. |
//! | `hud` | The charge gauge with the speeds the plane takes, and the cancel field over the view. |
//! | `panels` | The throw panel, the flight panel, the tools, the timeline, the hint, the cards. |
//! | `text` | Every word the screen shows, and the words for the classes, events and tips of the flight report. |
//!
//! The stage is one enum, [`Phase`](phase::Phase): a plane in the hand, in
//! flight, landed, replayed, or a series of [`SERIES_THROWS`] throws. What must survive leaving the
//! step (the settings, the flight record) is in [`ThrowState`].
//!
//! What happened in a flight is not decided here: class, events, numbers and
//! tip are the flight report's (`paper_flight::FlightReport`, D20), and the
//! speeds a plane takes and its balance are `paper_flight::Handling`'s.

pub mod flight;
pub mod settings;
pub mod text;

mod arrow;
mod balance;
mod camera;
mod forces;
mod hud;
mod panels;
mod record;
mod rest;

mod controls;
mod phase;
mod scene;
mod session;
mod told;

pub use self::flight::MOST_SCAN_FRAMES;
pub use self::told::{Told, ToldFlight, ToldPhase};

use self::session::Session;

use std::sync::Arc;

use egui::{Pos2, Rect, Ui};
use paper_flight::{Environment, ModelError, ThrowParams};
use paper_geom::{Angle, DVec3};
use paper_render::{Camera, Pose};

use self::arrow::Arrow;
use self::flight::{Airframes, FAST_STEPS_PER_FRAME, Missing};
use self::panels::Command;
use self::record::Log;
use self::settings::{Aim, Charge, Gauge, Paper, PaperStiffness, ReleaseAngles, ThrowMode, ThrowSettings, aim, range};
use crate::plane::FlightReady;
use crate::screen::{CameraRequest, Placed, Request, SceneContent, ScreenFrame, ScreenOutput};
use crate::ui::pen::{Dash, Ink, Pen, Weight};
use crate::ui::registry::TestId;
use crate::ui::widgets::Tab;
use crate::view::Bounds;

/// How many buttons this screen puts into the top bar.
pub const TOP_BAR_BUTTONS: usize = 0;

/// How many throws "Throw it 20 times" makes (D18).
pub const SERIES_THROWS: usize = 20;
/// The most points the line of one throw of a series has: twenty of them
/// are drawn in the hall at once.
const SERIES_LINE_POINTS: usize = 48;
/// The most points of the trail behind the plane.
const TRAIL_POINTS: usize = 240;
/// How many earlier throws stay in the hall as pale lines, so the player
/// sees what the last change did.
const EARLIER_TRAILS: usize = 3;
/// The pen of those lines: the colour of the grid, fainter than the trail.
const EARLIER_TRAIL: Pen = Pen::new(Ink::Grid, Weight::Thin, Dash::Solid);

/// The camera while the plane is in the hand: over the thrower's left
/// shoulder, down the hall, far enough back that the hall shows ahead of
/// the plane. The left, because the light comes from there and the camera
/// that follows the flight stands there too (see `camera`).
const HAND_YAW: Angle = Angle::from_degrees(-14.0);
const HAND_PITCH: Angle = Angle::from_degrees(9.0);
const HAND_ROOM: f64 = 2.6;
/// The camera on a finished series: from above, all landings in view.
const SERIES_PITCH: Angle = Angle::from_degrees(32.0);
const SERIES_ROOM: f64 = 1.1;
/// The landed plane shows this far from the middle of the view at most, as
/// a share of the way to its edge, when a card takes the rest.
const FARTHEST_PLACE: f64 = 0.6;
/// The camera at rest shows the landed plane and the spot of its first
/// contact, if they are no further apart than this, in metres.
const SPOT_IN_PICTURE: f64 = 1.0;

/// While a throw is charged, the hand draws the plane back by up to this
/// many metres, as an arm does.
const DRAW_BACK: f64 = 0.3;
/// Seconds for which the screen takes no press after it became another
/// (D92, [`phase::Face`]): the second click of a double click was meant for
/// what stood under the pointer before. A little longer than a double click
/// lasts; egui cannot ask the system for its interval (egui's own, 0.3 s,
/// is a setting of egui's).
const SWAP_GUARD: f64 = 0.35;
/// Seconds the screen keeps drawing after something jumped, so that the
/// following camera can come to rest.
const SETTLE: f64 = 1.5;
/// The speed of a replay in slow motion.
const SLOW_MOTION: f64 = 0.25;

/// "Throw it 20 times" computes more steps per frame while the frames come
/// quickly, and fewer when they come slowly, so that a series of long
/// glides does not take a minute on a fast machine and a slow one still
/// answers. A frame that came within [`QUICK_FRAME`] seconds raises the
/// budget by half; one that took [`SLOW_FRAME`] or longer halves it. The
/// budget is never below what a skipped flight runs per frame and never
/// above [`MOST_SERIES_STEPS`], 3.2 s of flight.
const QUICK_FRAME: f64 = 0.02;
const SLOW_FRAME: f64 = 0.04;
const MOST_SERIES_STEPS: usize = 16 * FAST_STEPS_PER_FRAME;

/// The steps the next frame of a series runs, after a frame that ran
/// `steps` and came `dt` seconds after the one before.
fn series_budget(steps: usize, dt: f64) -> usize {
    let wanted = if dt <= QUICK_FRAME {
        steps + steps / 2
    } else if dt >= SLOW_FRAME {
        steps / 2
    } else {
        steps
    };
    wanted.clamp(FAST_STEPS_PER_FRAME, MOST_SERIES_STEPS)
}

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
    /// The throw as the player set it (D18, D118): launch speed in metres
    /// per second, and the angles. Both ways of throwing read the same
    /// values, so the arrow, the panel and the throw agree in either and a
    /// switch between them changes nothing. By aim and hold the angle and
    /// the direction are the aim ([`ThrowState::aim`]) and the speed is the
    /// arrow's strength, which a short press on the plane throws; tilt and
    /// bank are for the exact values only. No throw changes the aim: every
    /// throw by aim and hold, the repeats too, throws it with a new error
    /// of the arm (see [`ThrowOrigin`](phase::ThrowOrigin)).
    pub speed: f64,
    pub angles: ReleaseAngles,
    /// The switch "Paper bends" (D73): how the next throw flies. It is kept
    /// in memory only, so every session starts with stiff paper.
    pub paper: Paper,
    /// The switch "Forces" (D115): the arrows of weight, lift and drag on
    /// the plane in flight and in the replay. Off at the start.
    pub forces: bool,
    /// The slider "Stiffness" of the section "Simulation" (request 186). The
    /// plane is worked out for it once no press is down
    /// ([`Session::show`]), not at every step of a drag.
    pub stiffness: PaperStiffness,
    /// How many throws were made. Part of the seed of the next throw's
    /// random error.
    throws: u64,
    /// The flight record: the throws of the plane last thrown.
    log: Log,
    /// Every plane worked out for flight so far.
    airframes: Airframes,
}

impl Default for ThrowState {
    /// A firm throw: the middle of the charge gauge of a plane that takes
    /// ordinary throws, about 8.7 m/s (research note 08, "Release speeds":
    /// a Basic Dart thrown in a gym flew at 8.4 to 9.5 m/s).
    fn default() -> Self {
        ThrowState {
            tab: ThrowTab::default(),
            mode: ThrowMode::default(),
            speed: Gauge::default().speed(Charge::MIDDLE),
            angles: ReleaseAngles::default(),
            // Off at the start of every session (D73).
            paper: Paper::Stiff,
            forces: false,
            stiffness: PaperStiffness::COPY_PAPER,
            throws: 0,
            log: Log::default(),
            airframes: Airframes::default(),
        }
    }
}

/// The air and the hall of every throw.
fn hall_air() -> Environment {
    Environment::default()
}

impl ThrowState {
    /// The throw the exact fields describe.
    pub fn settings(&self) -> ThrowSettings {
        ThrowSettings { speed: self.speed, angles: self.angles }
    }

    /// Where a throw by aim and hold points: the angle and the direction
    /// of the throw as set, held to the aim's range. The store keeps what
    /// the player set (D118): an angle of 80° set by numbers shows and
    /// throws 60° by aim and hold and is 80° again by numbers.
    pub(super) fn aim(&self) -> Aim {
        aim::held(Aim { elevation: self.angles.elevation, heading: self.angles.heading })
    }

    fn set_aim(&mut self, aim: Aim) {
        (self.angles.elevation, self.angles.heading) = (aim.elevation, aim.heading);
    }

    /// How full the charge gauge `gauge` stands for the speed set: what a
    /// short press on the plane throws by aim and hold. A speed set by
    /// numbers below the plane's gentlest toss is cut to the gauge.
    pub(super) fn charge(&self, gauge: Gauge) -> Charge {
        gauge.charge(self.speed)
    }

    /// The release angles of the mark "can fold up" for the next throw as
    /// the panel stands (D77): the exact fields, or the aim.
    fn mark_angles(&self) -> ReleaseAngles {
        match self.mode {
            ThrowMode::Exact => mark_angles(ThrowMode::Exact, self.angles),
            ThrowMode::AimAndHold => mark_angles(ThrowMode::AimAndHold, self.aim().with(0.0).angles),
        }
    }

    /// What the throw arrow shows (D118), read from the values the panel
    /// shows too. By aim and hold the strength is the one a short press
    /// throws, on the plane's gauge.
    fn arrow(&self, gauge: Gauge) -> Arrow {
        let (Aim { elevation, heading }, speed) = match self.mode {
            ThrowMode::Exact => (Aim { elevation: self.angles.elevation, heading: self.angles.heading }, self.speed),
            ThrowMode::AimAndHold => (self.aim(), gauge.speed(self.charge(gauge))),
        };
        Arrow { elevation, heading, speed }
    }

    /// Sets what the throw arrow shows to `arrow` ([`ThrowState::arrow`]).
    fn set_arrow(&mut self, arrow: Arrow, gauge: Gauge) {
        // A value that did not change keeps the one set exactly (D118): by
        // aim and hold the arrow shows the speed cut to the gauge and the
        // angles held to the aim's range, and the way from a speed to a
        // charge and back rounds. Only what the player moved is written.
        let shown = self.arrow(gauge);
        if arrow.speed != shown.speed {
            self.speed = arrow.speed;
        }
        if arrow.elevation != shown.elevation {
            self.angles.elevation = arrow.elevation;
        }
        if arrow.heading != shown.heading {
            self.angles.heading = arrow.heading;
        }
    }

    /// What the throw arrow may be set to: the ranges of the exact fields,
    /// or those of the aim's keys and of the charge gauge.
    fn arrow_limits(&self, gauge: Gauge) -> arrow::Limits {
        let speed_step = 0.1;
        match self.mode {
            ThrowMode::Exact => {
                arrow::Limits { elevation: range::ELEVATION, heading: range::HEADING, speed: range::SPEED, speed_step }
            }
            ThrowMode::AimAndHold => arrow::Limits {
                elevation: aim::LOWEST..=aim::HIGHEST,
                heading: -aim::WIDEST..=aim::WIDEST,
                speed: gauge.speed(Charge::EMPTY)..=gauge.speed(Charge::FULL),
                speed_step,
            },
        }
    }

    /// The throw the arrow `arrow` sets up: with the tilt and bank of the
    /// exact fields, or as the aim throws.
    fn arrow_throw(&self, arrow: Arrow) -> ThrowSettings {
        match self.mode {
            ThrowMode::Exact => ThrowSettings {
                speed: arrow.speed,
                angles: ReleaseAngles { elevation: arrow.elevation, heading: arrow.heading, ..self.angles },
            },
            ThrowMode::AimAndHold => Aim { elevation: arrow.elevation, heading: arrow.heading }.with(arrow.speed),
        }
    }

    /// What is still to work out before `plane` can be thrown without a
    /// wait, if anything.
    pub fn missing_for(&self, plane: &FlightReady) -> Option<Missing> {
        self.airframes.missing(plane, self.stiffness)
    }

    /// Works out the next missing piece for `plane` and keeps it, so that
    /// entering the Throw step with this plane finds it. The shell calls
    /// this while the player rests on another screen. One call blocks for
    /// one piece, or starts the bending model beside the frames: see
    /// [`Missing`] and the README, "Slow starts".
    pub fn prepare(&mut self, plane: &FlightReady) {
        self.airframes.prepare(plane, &hall_air(), self.stiffness);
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
    /// Whether the screen scans for the mark "can fold up" (D77): bounded
    /// work of at most [`MOST_SCAN_FRAMES`] frames, for which it asks for
    /// frames without input.
    pub fn scans_for_mark(&self) -> bool {
        self.session.as_ref().is_ok_and(|session| session.airframe.scans())
    }

    /// The physics steps the last frame of "Throw it 20 times" ran, while
    /// the series runs ([`series_budget`]). The random player gives the next
    /// frame the time they take, as a window would (D80).
    pub fn series_steps(&self) -> Option<usize> {
        let session = self.session.as_ref().ok()?;
        matches!(session.phase, phase::Phase::Series(_)).then_some(session.series_steps)
    }

    /// The stage as the player enters the Throw step with `plane`. `state`
    /// is what the screen kept from earlier visits: the flight record stays
    /// if it is this plane's and starts anew otherwise, and the plane's
    /// airframe is taken from the ones kept.
    ///
    /// A plane that was thrown before, or that [`ThrowState::prepare`] got
    /// ready, costs nothing here. For any other plane this works out the
    /// flight model and how the plane handles, 3 to 10 ms for the planes of
    /// the gallery. How stiff the plane is takes 15 to 93 ms more, so that
    /// waits for the second frame (see [`Session::show`]): the first
    /// picture of the step is on screen before it.
    pub fn enter(plane: FlightReady, state: &mut ThrowState) -> Self {
        state.log.open_for(&plane);
        let environment = hall_air();
        let airframe = state.airframes.open(&plane, &environment);
        let session = airframe.map(|airframe| Box::new(Session::new(airframe, environment, &plane)));
        ThrowStage { plane, session }
    }

    pub fn plane(&self) -> &FlightReady {
        &self.plane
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

/// The width of a view over its height.
fn aspect(view: Rect) -> f64 {
    f64::from(view.width() / view.height().max(1.0))
}

/// The screen for a plane that cannot fly: it says why, and offers the way
/// back to the Fold step.
fn grounded(ui: &mut Ui, frame: &ScreenFrame<'_, ThrowTab>, plane: &FlightReady, error: &ModelError) -> ScreenOutput {
    let command = panels::grounded(ui, &frame.areas, frame.view.rect, text::cannot_fly(error));
    let spot = release_point();
    let scene = SceneContent {
        paper: Some(Placed { geometry: Arc::clone(plane.geometry()), pose: Pose::at(spot) }),
        ..SceneContent::default()
    };
    let radius = Bounds::of(plane.geometry(), Pose::at(spot)).map_or(0.0, |bounds| bounds.radius);
    let camera = CameraRequest::Set(hand_camera(radius, aspect(frame.view.rect)));
    let request = match command {
        Some(Command::ChangePlane(step)) => Some(Request::GoTo(step)),
        _ => None,
    };
    ScreenOutput { request, ..ScreenOutput::new(scene, camera) }
}

/// Where the thrower lets go of the plane.
fn release_point() -> DVec3 {
    DVec3::new(0.0, ThrowParams::default().release_height, 0.0)
}

/// The camera over the thrower's shoulder for a plane of `radius`.
fn hand_camera(radius: f64, aspect: f64) -> Camera {
    let subject = Bounds { centre: release_point(), radius };
    camera::framed(subject, HAND_YAW, HAND_PITCH, HAND_ROOM, aspect)
}

/// Degrees the aim's elevation is rounded to for the mark "can fold up"
/// (D77): a mark of its own for every aim would start a new scan at every
/// small move of the pointer.
const MARK_AIM_STEP: f64 = 5.0;

/// The release angles of the mark "can fold up" (D77) for a throw made in
/// `mode` that is meant to leave the hand at `intended`, before the arm's
/// error. Exact values are their own case. By aim and hold it is the
/// aim, its elevation rounded to [`MARK_AIM_STEP`] and straight down the
/// hall: a throw to the side flies the same flight turned. The arm's error
/// is in the scan's test throws, not in the case.
fn mark_angles(mode: ThrowMode, intended: ReleaseAngles) -> ReleaseAngles {
    match mode {
        ThrowMode::Exact => intended,
        ThrowMode::AimAndHold => {
            let elevation = (intended.elevation.degrees() / MARK_AIM_STEP).round() * MARK_AIM_STEP;
            ReleaseAngles { elevation: Angle::from_degrees(elevation), heading: Angle::ZERO, ..intended }
        }
    }
}

/// The line of a throw: its direction over the floor.
fn along(thrown: &ThrowSettings) -> DVec3 {
    let (sin, cos) = thrown.angles.heading.radians().sin_cos();
    DVec3::new(cos, 0.0, sin)
}

/// Where in a view the landed plane shows when `card` covers a part of it:
/// in the middle of the larger part that stays free, left of the card or
/// above it. From −1 at the left and bottom edges to 1 at the right and top.
fn beside(view: Rect, card: Option<Rect>) -> (f64, f64) {
    let Some(card) = card.map(|card| card.intersect(view)).filter(Rect::is_positive) else {
        return (0.0, 0.0);
    };
    let left = Rect::from_min_max(view.min, Pos2::new(card.left(), view.bottom()));
    let above = Rect::from_min_max(view.min, Pos2::new(view.right(), card.top()));
    let free = if left.area() > above.area() { left } else { above };
    let across = f64::from((free.center().x - view.center().x) / (view.width() / 2.0).max(1.0));
    let up = f64::from((view.center().y - free.center().y) / (view.height() / 2.0).max(1.0));
    (across.clamp(-FARTHEST_PLACE, FARTHEST_PLACE), up.clamp(-FARTHEST_PLACE, FARTHEST_PLACE))
}

#[cfg(test)]
mod tests;
