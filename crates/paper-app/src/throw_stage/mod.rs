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
//! ([`Controls`]); advance the stage with them and with the frame's time
//! ([`Session::advance`]); draw the panels, the tool row and the cards from
//! the new stage, which return at most one [`Command`]; carry that out
//! ([`Session::obey`]); then build the scene and the camera. The panels
//! therefore show the same moment as the view and the charge gauge.
//!
//! | Module | What it holds |
//! |---|---|
//! | `settings` | The throw settings, the aim, the charge gauge's scale, the seeded release error and the scatter of a series. |
//! | `flight` | A plane as a flight needs it, a flight in progress with its budget of physics steps per frame, and a finished flight with the report of `paper-flight` on it. Stiff or bending paper (D73) is chosen there, in `Stepper::new`. |
//! | `rest` | How a landed plane comes to rest: shown, not measured. |
//! | `camera` | The camera that follows the plane, and the player's own view. |
//! | `record` | The flight record drawing and what the screen keeps of a plane. |
//! | `balance` | The balance drawing. |
//! | `hud` | The charge gauge with the speeds the plane takes, and the cancel field over the view. |
//! | `panels` | The throw panel, the flight panel, the tool row, the cards. |
//! | `text` | Every word the screen shows, and the words for the classes, events and tips of the flight report. |
//!
//! The stage is one enum, [`Phase`]: a plane in the hand, in flight, landed,
//! replayed, or a series of twenty throws. What must survive leaving the
//! step (the settings, the flight record) is in [`ThrowState`].
//!
//! What happened in a flight is not decided here: class, events, numbers and
//! tip are the flight report's (`paper_flight::FlightReport`, D20), and the
//! speeds a plane takes and its balance are `paper_flight::Handling`'s.

pub mod flight;
pub mod settings;
pub mod text;

mod balance;
mod camera;
mod hud;
mod panels;
mod record;
mod rest;

use std::sync::Arc;

use egui::{Event, Key, PointerButton, Pos2, Rect, TouchPhase, Ui, Vec2};
use paper_flight::flex::ReleaseShape;
use paper_flight::{
    Ending, Environment, FlightReport, ModelError, PHYSICS_DT, RigidState, SimulationError, ThrowParams,
};
use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DVec3};
use paper_render::{Camera, Pose};

use self::camera::{Follow, OwnView, Shot, Stage};
use self::flight::{
    Airframe, Airframes, FAST_STEPS_PER_FRAME, Flight, Flown, Missing, Pace, Path, Readiness, STEPS_PER_FRAME,
};
use self::panels::Command;
use self::record::Log;
use self::rest::Rest;
use self::settings::{Aim, Charge, Gauge, Paper, ReleaseAngles, ThrowMode, ThrowSettings, aim, released, scattered};
use crate::plane::FlightReady;
use crate::screen::{CameraRequest, Mark, MarkKind, Placed, Pointer, Request, SceneContent, ScreenFrame, ScreenOutput};
use crate::ui::pen::{Dash, Ink, Pen, Weight};
use crate::ui::registry::TestId;
use crate::ui::theme::Metrics;
use crate::ui::widgets::{self, Tab};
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

/// The drawn arc shows the path without air for this many metres (D18).
const ARC_LENGTH: f64 = 4.0;
/// Seconds between two points of the arc.
const ARC_STEP: f64 = 0.02;
/// While a throw is charged, the hand draws the plane back by up to this
/// many metres, as an arm does.
const DRAW_BACK: f64 = 0.3;
/// Seconds after a landing in which a click on the view does not bring the
/// next throw: a second click of a player who skipped to the end.
const LANDED_GUARD: f64 = 0.35;
/// Seconds after a release in which a click on the view does not skip the
/// flight: the second click of a double click that threw.
const SKIP_GUARD: f64 = 0.35;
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
    /// The exact fields (D18): launch speed in metres per second, and the
    /// angles. After any throw they hold the values of that throw, with the
    /// error of the arm if it had one.
    pub speed: f64,
    pub angles: ReleaseAngles,
    /// Where a throw by aim and hold points. It is what the player set with
    /// the pointer or the arrow keys, and no throw changes it. Every throw
    /// by aim and hold, the repeats too, throws it with a new error of the
    /// arm (see [`ThrowOrigin`]).
    aim: Aim,
    /// The switch "Paper bends" (D73): how the next throw flies. It is kept
    /// in memory only, so every session starts with stiff paper.
    pub paper: Paper,
    /// How many throws were made. Part of the seed of the next throw's
    /// random error.
    throws: u64,
    /// The flight record: the throws of the plane last thrown.
    log: Log,
    /// Every plane worked out for flight so far.
    airframes: Airframes,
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
            aim: Aim::default(),
            paper: Paper::default(),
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

    fn hold(&mut self, thrown: ThrowSettings) {
        self.speed = thrown.speed;
        self.angles = thrown.angles;
    }

    /// What is still to work out before `plane` can be thrown without a
    /// wait, if anything.
    pub fn missing_for(&self, plane: &FlightReady) -> Option<Missing> {
        self.airframes.missing(plane)
    }

    /// Works out the next missing piece for `plane` and keeps it, so that
    /// entering the Throw step with this plane finds it. The shell calls
    /// this while the player rests on another screen. One call blocks for
    /// one piece, or starts the bending model beside the frames: see
    /// [`Missing`] and the README, "Slow starts".
    pub fn prepare(&mut self, plane: &FlightReady) {
        self.airframes.prepare(plane, &hall_air());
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

    /// What the stage is doing, for a test that drives the program from
    /// outside (the browser's test interface publishes it). `None` for a
    /// plane that cannot fly at all.
    pub fn told(&self) -> Option<Told> {
        let session = self.session.as_ref().ok()?;
        let of = |flown: &Flown| (ToldFlight::of(flown), flown.thrown.params());
        let (phase, flight, series) = match &session.phase {
            Phase::Aiming(Aiming { hand: Hand::Charging(_), .. }) => (ToldPhase::Charging, None, None),
            Phase::Aiming(_) => (ToldPhase::Aiming, None, None),
            Phase::Flying(flying) => {
                return Some(Told {
                    phase: ToldPhase::Flying,
                    flight: None,
                    thrown: Some(flying.flight.thrown().params()),
                    paper: Some(flying.flight.paper()),
                    release: flying.flight.release_shape(),
                    series: None,
                    series_throws: Vec::new(),
                });
            }
            Phase::Landed(landed) => (ToldPhase::Landed, Some(of(&landed.flown)), None),
            Phase::Replay(replay) => (ToldPhase::Replay, Some(of(&replay.landed.flown)), None),
            Phase::Series(series) => (ToldPhase::Series, None, Some((&series.done, series.paper))),
            Phase::SeriesDone(done) => (ToldPhase::SeriesDone, None, Some((&done.throws, done.paper))),
        };
        let paper = flight.as_ref().map(|(flight, _)| flight.paper()).or(series.map(|(_, paper)| paper));
        let (flight, thrown) = flight.unzip();
        let release = flight.as_ref().and_then(|flight| flight.release);
        let series_throws = series
            .map_or_else(Vec::new, |(done, _)| done.iter().map(|throw| (throw.thrown, throw.told.clone())).collect());
        let series = series.map(|(done, _)| done.len());
        Some(Told { phase, flight, thrown, paper, release, series, series_throws })
    }
}

/// See [`ThrowStage::told`].
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub phase: ToldPhase,
    /// The flight that the result card or the replay is about.
    pub flight: Option<ToldFlight>,
    /// The values really thrown, with the error of the arm: of the flight
    /// in the air, on the result card or in the replay.
    pub thrown: Option<paper_flight::ThrowParams>,
    /// How the paper of that flight behaves, or of the throws of a series.
    pub paper: Option<Paper>,
    /// The shape that flight left the hand in (D61): bent in the balance of
    /// the air load, or unbent if that balance could not be found. `None`
    /// for a plane without a bending model.
    pub release: Option<ReleaseShape>,
    /// How many throws of "Throw it 20 times" have been made, whatever
    /// became of them: landed, folded up or stopped in the air.
    pub series: Option<usize>,
    /// Those throws, each as thrown and as it ended.
    pub series_throws: Vec<(paper_flight::ThrowParams, ToldFlight)>,
}

/// What the stage is doing, as [`Phase`] says it without its data: the
/// plane in the hand (open or charging), in the air, landed, replayed, or a
/// series under way or done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToldPhase {
    Aiming,
    Charging,
    Flying,
    Landed,
    Replay,
    Series,
    SeriesDone,
}

impl ToldPhase {
    /// The name the browser's test interface publishes, such as
    /// `"series-done"`.
    pub fn name(self) -> &'static str {
        match self {
            ToldPhase::Aiming => "aiming",
            ToldPhase::Charging => "charging",
            ToldPhase::Flying => "flying",
            ToldPhase::Landed => "landed",
            ToldPhase::Replay => "replay",
            ToldPhase::Series => "series",
            ToldPhase::SeriesDone => "series-done",
        }
    }
}

/// A landed flight as the result card tells it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToldFlight {
    /// Metres from the throw line, as the card writes it.
    pub distance: f64,
    pub seconds: f64,
    /// The card's sentence of what happened.
    pub sentence: String,
    /// The speed that was really thrown, in m/s.
    pub speed: f64,
    /// The largest turn of a part against its fold line over the flight,
    /// in degrees. `None` for stiff paper.
    pub bent: Option<f64>,
    /// See [`Told::release`].
    pub release: Option<ReleaseShape>,
}

impl ToldFlight {
    fn of(flown: &Flown) -> ToldFlight {
        ToldFlight {
            distance: flown.report().numbers.distance,
            seconds: flown.duration(),
            sentence: panels::told(flown),
            speed: flown.thrown.speed,
            bent: flown.most_bent().map(Angle::degrees),
            release: flown.release_shape(),
        }
    }

    /// How the paper of the flight behaved.
    pub fn paper(&self) -> Paper {
        match self.bent {
            Some(_) => Paper::Bending,
            None => Paper::Stiff,
        }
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
    look: Look,
    /// The following camera. `None` until it next shows a flight: it then
    /// starts from the picture on screen.
    chase: Option<Follow>,
    /// The following camera jumps to the plane in the next frame instead of
    /// flying there: the replay shows another moment of the flight.
    cut: bool,
    /// Where the card over the view stood in the last frame.
    card: Option<Rect>,
    /// Seconds for which the screen still asks for frames. See [`SETTLE`].
    settle: f64,
    /// The physics steps a frame of a series runs. See [`series_budget`].
    series_steps: usize,
    /// A frame of this visit has been shown.
    shown: bool,
}

/// Who places the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Look {
    /// The screen: the view of the hand, the camera that follows the
    /// flight, the view of a series.
    Staged,
    /// The player, since they turned, zoomed or moved the view. It lasts
    /// until the plane is back in the hand, a new flight starts, or the
    /// player asks for the screen's camera again.
    Own {
        view: OwnView,
        /// The player took the view over in this frame: the shell's orbit
        /// camera starts anew with it.
        anew: bool,
    },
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

impl Phase {
    /// How the throw the stage shows was made, if it shows one.
    fn origin(&self) -> Option<ThrowOrigin> {
        match self {
            Phase::Flying(Flying { origin, .. })
            | Phase::Landed(Landed { origin, .. })
            | Phase::Replay(Replay { landed: Landed { origin, .. }, .. })
            | Phase::Series(Series { origin, .. })
            | Phase::SeriesDone(SeriesDone { origin, .. }) => Some(*origin),
            Phase::Aiming(_) => None,
        }
    }

    /// The finished flight the stage shows, if it shows one.
    fn flown(&self) -> Option<&Flown> {
        match self {
            Phase::Landed(Landed { flown, .. }) | Phase::Replay(Replay { landed: Landed { flown, .. }, .. }) => {
                Some(flown)
            }
            Phase::Aiming(_) | Phase::Flying(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
        }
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
    /// Seconds the press has lasted, as the gauge shows them.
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

/// How a throw was made, so that a repeat ("Throw again", "Throw it 20
/// times") makes it the same way.
///
/// It holds no direction: a repeat by aim and hold always throws the
/// player's aim ([`ThrowState`]'s `aim`, which no throw changes), never
/// the values of a throw that already carry an error of the arm.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ThrowOrigin {
    /// With the exact values, as the fields stood.
    Exact,
    /// By aim and hold, with the press held to this charge.
    Aimed(Charge),
}

#[derive(Debug, Clone)]
struct Flying {
    flight: Flight,
    origin: ThrowOrigin,
    pace: Pace,
    /// Seconds the flight has been on screen.
    shown_for: f64,
}

/// Whether the result card is on the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Card {
    Shown,
    /// The player took it away to see the hall.
    Hidden,
}

#[derive(Debug, Clone)]
struct Landed {
    flown: Flown,
    origin: ThrowOrigin,
    /// Seconds since the landing.
    shown_for: f64,
    /// How the plane comes to rest. `None` for a flight that was still in
    /// the air when it was stopped: the plane stays where it was.
    rest: Option<Rest>,
    card: Card,
}

impl Landed {
    /// A flight of `airframe` that has just ended.
    fn new(flown: Flown, origin: ThrowOrigin, airframe: &Airframe) -> Landed {
        let lies = flown.bent_at(flown.duration());
        let geometry = lies.as_ref().unwrap_or(airframe.geometry());
        let rest = flown.ending().map(|ending| Rest::after(&ending, flown.last(), airframe.model(), geometry));
        Landed { flown, origin, shown_for: 0.0, rest, card: Card::Shown }
    }

    /// The plane as the flight left it: bent as it was at the end, for
    /// bending paper.
    fn bent(&self) -> Option<PlaneGeometry> {
        self.flown.bent_at(self.flown.duration())
    }

    /// Seconds until the plane lies still.
    fn comes_to_rest_in(&self) -> f64 {
        self.rest.as_ref().map_or(0.0, Rest::duration)
    }

    /// Where the plane is drawn `seconds` after the end of the flight.
    fn pose(&self, seconds: f64, airframe: &Airframe) -> Pose {
        match &self.rest {
            Some(rest) => rest.pose(seconds),
            None => flight::pose(self.flown.last(), airframe.model()),
        }
    }

    /// Where its centre of mass is then.
    fn centre(&self, seconds: f64) -> DVec3 {
        self.rest.as_ref().map_or(self.flown.last().position, |rest| rest.centre(seconds))
    }

    /// What the following camera shows of it: the plane where it lies, and
    /// with it the spot of the first contact if that is near.
    fn shot(&self, place: (f64, f64)) -> Shot {
        let lies = self.rest.as_ref().map_or(self.flown.last().position, Rest::lies_at);
        let spot = touch_point(self.flown.ending()).filter(|spot| spot.distance(lies) <= SPOT_IN_PICTURE);
        Shot::rest(spot.map_or(lies, |spot| (spot + lies) / 2.0), along(&self.flown.thrown), place)
    }
}

#[derive(Debug, Clone)]
struct Replay {
    landed: Landed,
    /// Seconds since release.
    time: f64,
    playing: bool,
    slow: bool,
    /// Seconds the replay has stood at the end of the flight: the plane
    /// comes to rest there as it did after the flight.
    ended_for: f64,
}

impl Replay {
    fn at_the_end(&self) -> bool {
        self.time >= self.landed.flown.duration()
    }

    /// Play or pause. Play at the end starts over.
    fn toggle(&mut self) -> bool {
        self.playing = !self.playing;
        let starts_over = self.playing && self.at_the_end();
        if starts_over {
            self.time = 0.0;
        }
        starts_over
    }
}

#[derive(Debug, Clone)]
struct Series {
    /// How the throw the series repeats was made: "Throw again" on its
    /// card repeats that.
    origin: ThrowOrigin,
    /// The throw every throw of the series repeats with small changes:
    /// what the player set or aimed, without an error of the arm.
    base: ThrowSettings,
    seed: u64,
    /// How the paper of every throw of the series behaves: the switch
    /// "Paper bends" as it stood at the start, for this plane.
    paper: Paper,
    done: Vec<SeriesThrow>,
    /// The throw being computed.
    current: Option<Flight>,
}

#[derive(Debug, Clone)]
struct SeriesDone {
    origin: ThrowOrigin,
    base: ThrowSettings,
    seed: u64,
    paper: Paper,
    throws: Vec<SeriesThrow>,
}

impl SeriesDone {
    /// A sphere around the hand and every place a throw ended at.
    fn bounds(&self, radius: f64) -> Bounds {
        let ends = self.throws.iter().filter_map(|throw| throw.path.points().last());
        let (low, high) =
            ends.fold((release_point(), release_point()), |(low, high), point| (low.min(*point), high.max(*point)));
        Bounds { centre: (low + high) / 2.0, radius: (high - low).length() / 2.0 + radius }
    }
}

#[derive(Debug, Clone)]
struct SeriesThrow {
    path: Path,
    ending: Option<Ending>,
    report: FlightReport,
    /// The values thrown, scattered around the series' settings.
    thrown: paper_flight::ThrowParams,
    /// The throw as a result card would tell it.
    told: ToldFlight,
}

impl SeriesThrow {
    /// The throw that flew as `flown`, drawn as `path`.
    fn of(flown: &Flown, path: Path) -> SeriesThrow {
        SeriesThrow {
            path,
            ending: flown.ending(),
            report: flown.report().clone(),
            thrown: flown.thrown.params(),
            told: ToldFlight::of(flown),
        }
    }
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
    /// The pointer left the window.
    gone: bool,
    /// The window does not have the focus.
    unfocused: bool,
    /// A press on the view that came up again without moving: a click, or
    /// a tap of a finger.
    clicked: bool,
    /// The player turns, zooms or moves the view itself: a drag, the
    /// wheel, a zoom gesture or two fingers.
    steers: bool,
    space: KeyHold,
    /// Presses of the arrow keys: to the right, and up.
    nudge: (i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct KeyHold {
    /// The key went down in this frame. A key that is held repeats; a
    /// repeat is not a press.
    pressed: bool,
    down: bool,
    released: bool,
}

impl Controls {
    fn read(ui: &Ui, frame: &ScreenFrame<'_, ThrowTab>) -> Controls {
        let response = &frame.view.response;
        // Asked before `ui.input`: each of these reads egui's state itself.
        let on_view = response.is_pointer_button_down_on();
        let (hovered, hover, clicked) = (response.hovered(), response.hover_pos(), response.clicked());
        let dragged = response.dragged_by(PointerButton::Primary);
        // A key belongs to the control that has the focus, such as a slider
        // the player reached with the tab key.
        let keys_free = response.has_focus() || ui.memory(|memory| memory.focused().is_none());
        let touches = ui.ctx().multi_touch().filter(|touch| touch.num_touches >= 2);
        ui.input(|input| {
            let pointer = &input.pointer;
            let any = |wanted: fn(&Event) -> bool| input.events.iter().any(wanted);
            let taken_away = any(|event| matches!(event, Event::Touch { phase: TouchPhase::Cancel, .. }));
            let space = any(|event| matches!(event, Event::Key { key: Key::Space, pressed: true, repeat: false, .. }));
            let presses = |key: Key| if keys_free { input.num_presses(key) as i32 } else { 0 };
            // What the shell's orbit camera takes as a turn, a zoom or a
            // move (`core::navigate`). A drag counts only once egui calls
            // it a drag: a click with a shaky hand skips the flight and
            // leaves the camera with the plane.
            let steers = match touches {
                Some(_) => on_view || dragged,
                None => {
                    (dragged && pointer.delta() != Vec2::ZERO)
                        || (hovered && (input.smooth_scroll_delta.y != 0.0 || input.zoom_delta() != 1.0))
                }
            };
            Controls {
                view: frame.view.rect,
                hover: hover.filter(|_| !pointer.any_down() && pointer.delta() != Vec2::ZERO),
                pressed: pointer.interact_pos().filter(|_| pointer.primary_pressed() && (on_view || clicked)),
                pointer: pointer.interact_pos(),
                held: on_view && pointer.primary_down(),
                released: pointer.primary_released(),
                cancelled: input.key_pressed(Key::Escape)
                    || pointer.button_pressed(PointerButton::Secondary)
                    || taken_away
                    || touches.is_some(),
                gone: any(|event| matches!(event, Event::PointerGone)),
                unfocused: !input.focused || any(|event| matches!(event, Event::WindowFocused(false))),
                clicked,
                steers,
                space: KeyHold {
                    pressed: keys_free && space,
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

/// The width of a view over its height.
fn aspect(view: Rect) -> f64 {
    f64::from(view.width() / view.height().max(1.0))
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

/// The release angles the mark "can fold up" is searched for and shown at:
/// those of the exact fields, or by aim and hold those of a casual throw
/// (`ReleaseAngles::default`).
fn mark_angles(state: &ThrowState) -> ReleaseAngles {
    match state.mode {
        ThrowMode::Exact => state.angles,
        ThrowMode::AimAndHold => ReleaseAngles::default(),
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

impl Session {
    /// The charge gauge of the plane in the hand.
    fn gauge(&self) -> Gauge {
        Gauge::for_plane(self.airframe.handling().throw_speeds().as_ref())
    }

    /// The release speed above which a throw at `angles` can fold the plane
    /// up in the hall, with the switch "Paper bends" at `paper`
    /// ([`Airframe::folds_above`]).
    fn folds_above(&self, angles: ReleaseAngles, paper: Paper) -> Option<f64> {
        self.airframe.folds_above(angles, paper)
    }

    fn new(airframe: Airframe, environment: Environment, plane: &FlightReady) -> Session {
        let radius = Bounds::of(plane.geometry(), Pose::at(DVec3::ZERO)).map_or(0.0, |bounds| bounds.radius);
        Session {
            airframe,
            environment,
            radius,
            phase: Phase::default(),
            look: Look::Staged,
            chase: None,
            cut: false,
            card: None,
            settle: 0.0,
            series_steps: FAST_STEPS_PER_FRAME,
            shown: false,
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
        let on_screen = frame.view.projection.camera;
        self.advance(state, &controls, frame.dt, &on_screen, metrics);
        let shown = panels::show(ui, frame, self, state, metrics.touch);
        self.card = shown.card;
        let request = shown.command.and_then(|command| self.obey(command, state, &on_screen));

        if let Phase::Aiming(Aiming { hand: Hand::Charging(charging), .. }) = &self.phase {
            let hand = frame.view.to_screen(release_point()).unwrap_or(frame.view.rect.center());
            let (at, above) = match charging.by {
                Trigger::Pointer => (controls.pointer.unwrap_or(hand), metrics.touch),
                Trigger::Key => (hand, false),
            };
            // The plane in the hand and the start of its arc stay in sight.
            let reach = frame.view.to_screen(release_point() + DVec3::Y * self.radius);
            let keep_free = reach.map(|reach| Rect::from_center_size(hand, Vec2::splat(2.0 * hand.distance(reach))));
            let speeds = self.airframe.handling().throw_speeds();
            let folds = self.folds_above(mark_angles(state), state.paper);
            let place = hud::gauge_rect(at, above, frame.view.rect, keep_free);
            hud::charge_gauge(ui, place, Charge::after(charging.held), self.gauge(), speeds, folds);
            if charging.by == Trigger::Pointer {
                let field = hud::cancel_rect(frame.view.rect, metrics);
                let calls_off = |at: Pos2| field.contains(at) || !frame.view.rect.contains(at);
                hud::cancel_field(ui, field, controls.pointer.is_some_and(calls_off));
            }
        }

        let scene = self.scene(plane, state);
        let camera = self.film(frame.dt, frame.view.rect, &on_screen);
        let pointer = self.pointer(state.mode);

        // How stiff the plane is takes the longest to work out, so the
        // first frame of a visit is drawn without it and asks for a second.
        // How it bends, which both papers need for their rule of folding up
        // (D68), is worked out from the second frame on, beside the frames
        // that follow (D73).
        let mut waits = !self.airframe.is_stiffened() || self.airframe.readiness() == Readiness::Waiting;
        if self.shown {
            self.airframe.stiffen();
            self.airframe.prepare_bending(frame.dt);
        }
        // The mark "can fold up" is searched for in the frames in which no
        // flight is computed.
        let quiet = !matches!(self.phase, Phase::Flying(_) | Phase::Series(_));
        if quiet {
            waits |= self.airframe.search_folds(mark_angles(state), state.paper, &self.environment);
        }
        self.shown = true;
        state.airframes.keep(&self.airframe);
        ScreenOutput { scene, camera, pointer, animating: self.animating() || waits, request }
    }

    /// One frame of the stage: what the player did on the view and with
    /// the keys, and `dt` seconds.
    fn advance(&mut self, state: &mut ThrowState, controls: &Controls, dt: f64, on_screen: &Camera, metrics: Metrics) {
        self.settle = (self.settle - dt).max(0.0);
        self.take_over(controls, state.mode, on_screen);
        self.phase = match std::mem::take(&mut self.phase) {
            Phase::Aiming(aiming) => {
                let cancel_field = hud::cancel_rect(controls.view, metrics);
                self.aiming(aiming, state, controls, dt, on_screen, cancel_field)
            }
            Phase::Flying(flying) => self.flying(flying, state, controls, dt),
            Phase::Landed(mut landed) => {
                landed.shown_for += dt;
                let rested = landed.shown_for >= LANDED_GUARD;
                match self.next_throw(state, controls, rested, on_screen) {
                    Some(next) => next,
                    None => Phase::Landed(landed),
                }
            }
            Phase::Replay(replay) => self.replay(replay, controls, dt),
            Phase::Series(series) => self.series(series, state, dt),
            Phase::SeriesDone(done) => match self.next_throw(state, controls, true, on_screen) {
                Some(next) => next,
                None => Phase::SeriesDone(done),
            },
        };
    }

    /// Carries out what the player asked for with a control of the panels.
    fn obey(&mut self, command: Command, state: &mut ThrowState, on_screen: &Camera) -> Option<Request> {
        self.settle = SETTLE;
        self.phase = match (command, std::mem::take(&mut self.phase)) {
            (Command::ChangePlane(step), phase) => {
                self.phase = phase;
                return Some(Request::GoTo(step));
            }
            (Command::Follow, phase) => {
                self.look = Look::Staged;
                // It flies back to the plane from the player's view.
                let follows = matches!(phase, Phase::Flying(_) | Phase::Landed(_) | Phase::Replay(_));
                self.chase = follows.then(|| Follow::from(on_screen));
                phase
            }
            // "Throw" while a plane flies does what the space key does then:
            // it skips to the end, and the flight lands in the record.
            (Command::Throw, Phase::Flying(mut flying)) => {
                flying.pace = Pace::Fast;
                Phase::Flying(flying)
            }
            // The button is off then (`panels::can_throw`).
            (Command::Throw, phase @ (Phase::Series(_) | Phase::Replay(_))) => phase,
            (Command::Throw, _) => self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen),
            (Command::ThrowAgain, phase) => self.again(state, &phase, on_screen),
            (Command::Series, phase) => {
                let paper = self.airframe.ready_for(state.paper);
                let (origin, base, seed) = match phase {
                    // The switch "Paper bends" was flipped since this
                    // series: the same twenty throws the other way (D73).
                    Phase::SeriesDone(done) if done.paper != paper => (done.origin, done.base, done.seed),
                    phase => {
                        let origin = self.repeat(state, phase.origin());
                        (origin, self.intended(state, origin), state.throws)
                    }
                };
                let series = Series { origin, base, seed, paper, done: Vec::new(), current: None };
                state.throws += SERIES_THROWS as u64;
                self.series_steps = FAST_STEPS_PER_FRAME;
                self.back_to_hand();
                Phase::Series(series)
            }
            (Command::StopSeries, Phase::Series(_)) => Phase::default(),
            (Command::Replay, Phase::Landed(landed)) => {
                self.cut = true;
                Phase::Replay(Replay { landed, time: 0.0, playing: true, slow: true, ended_for: 0.0 })
            }
            (Command::CloseReplay, Phase::Replay(replay)) => {
                self.cut = true;
                Phase::Landed(replay.landed)
            }
            // A press on an event of a landed flight opens the replay there.
            (Command::Scrub(time), Phase::Landed(landed)) => {
                self.cut = true;
                let time = time.clamp(0.0, landed.flown.duration());
                Phase::Replay(Replay { landed, time, playing: false, slow: true, ended_for: 0.0 })
            }
            (Command::Scrub(time), Phase::Replay(mut replay)) => {
                replay.time = time.clamp(0.0, replay.landed.flown.duration());
                replay.playing = false;
                self.cut = true;
                Phase::Replay(replay)
            }
            (Command::TogglePlay, Phase::Replay(mut replay)) => {
                self.cut |= replay.toggle();
                Phase::Replay(replay)
            }
            (Command::ToggleSlow, Phase::Replay(mut replay)) => {
                replay.slow = !replay.slow;
                Phase::Replay(replay)
            }
            (Command::Skip, Phase::Flying(mut flying)) => {
                flying.pace = Pace::Fast;
                Phase::Flying(flying)
            }
            (Command::HideCard, Phase::Landed(landed)) => Phase::Landed(Landed { card: Card::Hidden, ..landed }),
            (Command::ShowCard, Phase::Landed(landed)) => Phase::Landed(Landed { card: Card::Shown, ..landed }),
            // A control of a phase that has just ended: nothing to do.
            (
                Command::StopSeries
                | Command::Replay
                | Command::CloseReplay
                | Command::Scrub(_)
                | Command::TogglePlay
                | Command::ToggleSlow
                | Command::Skip
                | Command::HideCard
                | Command::ShowCard,
                phase,
            ) => phase,
        };
        None
    }

    /// Puts the plane back into the hand, as far as the camera goes: the
    /// player's own view of the last flight ends with it.
    fn back_to_hand(&mut self) {
        self.look = Look::Staged;
        self.chase = None;
    }

    /// Whether the player may turn the view now. By aim and hold a drag on
    /// the view aims and charges while the plane is in the hand.
    fn may_turn(&self, mode: ThrowMode) -> bool {
        !(matches!(self.phase, Phase::Aiming(_)) && mode == ThrowMode::AimAndHold)
    }

    /// Hands the view to the player when they start to turn, zoom or move
    /// it: they go on from the picture they see. From the next frame on the
    /// shell's orbit camera turns it; the frame of the hand-over shows the
    /// picture as it was.
    fn take_over(&mut self, controls: &Controls, mode: ThrowMode, on_screen: &Camera) {
        if self.look == Look::Staged && controls.steers && self.may_turn(mode) {
            let view = OwnView::from(on_screen, self.subject(), aspect(controls.view));
            self.look = Look::Own { view, anew: true };
            self.chase = None;
        }
    }

    /// Starts the flight of `thrown`, or says why it cannot start.
    fn launch(
        &mut self,
        state: &mut ThrowState,
        thrown: ThrowSettings,
        origin: ThrowOrigin,
        on_screen: &Camera,
    ) -> Phase {
        match Flight::start(&mut self.airframe, thrown, self.environment, state.paper) {
            Ok(flight) => {
                state.hold(thrown);
                state.throws += 1;
                self.look = Look::Staged;
                self.chase = Some(Follow::from(on_screen));
                self.cut = false;
                Phase::Flying(Flying { flight, origin, pace: Pace::RealTime, shown_for: 0.0 })
            }
            Err(error) => {
                self.back_to_hand();
                Phase::Aiming(Aiming { hand: Hand::Open, refused: Some(error) })
            }
        }
    }

    /// Throws the player's aim with `charge`, with the error of a real arm.
    fn release(&mut self, state: &mut ThrowState, charge: Charge, on_screen: &Camera) -> Phase {
        let thrown = released(state.aim, charge, self.gauge(), state.throws);
        self.launch(state, thrown, ThrowOrigin::Aimed(charge), on_screen)
    }

    /// How a repeat of the throw made as `last` is made in the way to throw
    /// that is on now. With exact values it throws the fields as they
    /// stand. By aim and hold it throws the player's aim with the charge of
    /// that throw; after an exact throw, or with none, with the charge of
    /// the speed in the fields, cut to the gauge.
    fn repeat(&self, state: &ThrowState, last: Option<ThrowOrigin>) -> ThrowOrigin {
        match (state.mode, last) {
            (ThrowMode::Exact, _) => ThrowOrigin::Exact,
            (ThrowMode::AimAndHold, Some(ThrowOrigin::Aimed(charge))) => ThrowOrigin::Aimed(charge),
            (ThrowMode::AimAndHold, Some(ThrowOrigin::Exact) | None) => {
                ThrowOrigin::Aimed(self.gauge().charge(state.speed))
            }
        }
    }

    /// The throw `origin` makes, before any error of the arm.
    fn intended(&self, state: &ThrowState, origin: ThrowOrigin) -> ThrowSettings {
        match origin {
            ThrowOrigin::Exact => state.settings(),
            ThrowOrigin::Aimed(charge) => state.aim.with(self.gauge().speed(charge)),
        }
    }

    /// "Throw again": the same throw at once, made as [`Session::repeat`]
    /// says. By aim and hold that is the same aim and strength with a new
    /// error of the arm.
    ///
    /// If the switch "Paper bends" was flipped since the flight on the card,
    /// it throws exactly the values of that flight, the error of the arm
    /// included: the player compares the same throw flown stiff and flown
    /// bending (D73).
    fn again(&mut self, state: &mut ThrowState, last: &Phase, on_screen: &Camera) -> Phase {
        if let (Some(flown), Some(origin)) = (last.flown(), last.origin())
            && flown.paper() != self.airframe.flies(state.paper)
        {
            return self.launch(state, flown.thrown, origin, on_screen);
        }
        match self.repeat(state, last.origin()) {
            ThrowOrigin::Exact => self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen),
            ThrowOrigin::Aimed(charge) => self.release(state, charge, on_screen),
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
        let charging = |held: f64, by: Trigger| {
            Phase::Aiming(Aiming { hand: Hand::Charging(Charging { held, by }), refused: None })
        };
        match (state.mode, aiming.hand) {
            (ThrowMode::Exact, _) if controls.space.pressed => {
                self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen)
            }
            (ThrowMode::Exact, _) => Phase::Aiming(Aiming { hand: Hand::Open, ..aiming }),
            (ThrowMode::AimAndHold, Hand::Open) => {
                if controls.nudge != (0, 0) {
                    state.aim = aim::nudged(state.aim, controls.nudge.0, controls.nudge.1);
                }
                if let Some(at) = controls.hover.or(controls.pressed) {
                    state.aim = aim::at(at, controls.view);
                }
                match (controls.pressed, controls.space.pressed) {
                    // Down and up within one frame, as a tap is on a device
                    // that draws slowly: the gentlest toss.
                    (Some(_), _) if controls.released => self.release(state, Charge::EMPTY, on_screen),
                    (Some(_), _) => charging(0.0, Trigger::Pointer),
                    (None, true) => charging(0.0, Trigger::Key),
                    (None, false) => Phase::Aiming(aiming),
                }
            }
            (ThrowMode::AimAndHold, Hand::Charging(Charging { held, by })) => {
                if controls.cancelled {
                    return Phase::default();
                }
                if controls.nudge != (0, 0) {
                    state.aim = aim::nudged(state.aim, controls.nudge.0, controls.nudge.1);
                }
                // What the gauge shows is what is thrown: the frame of the
                // release adds nothing to the charge.
                let charge = Charge::after(held);
                // Letting go throws. Anything else that ends the hold calls
                // the throw off: the pointer leaves the window, the window
                // loses the focus, the button is up without a release.
                let let_go = match by {
                    Trigger::Pointer => {
                        // The pointer aims while it is over the hall.
                        let over_hall = controls.pointer.filter(|at| controls.view.contains(*at));
                        if let Some(at) = over_hall {
                            state.aim = aim::at(at, controls.view);
                        }
                        // Let go on the Cancel field or beside the hall,
                        // over a panel: the throw is called off.
                        let aimed = over_hall.is_some_and(|at| !cancel_field.contains(at));
                        match (controls.released, aimed) {
                            (true, true) => Some(true),
                            (true, false) => Some(false),
                            (false, _) if controls.gone || controls.unfocused || !controls.held => Some(false),
                            (false, _) => None,
                        }
                    }
                    Trigger::Key => {
                        if let Some(at) = controls.hover {
                            state.aim = aim::at(at, controls.view);
                        }
                        match controls.space.released {
                            true => Some(true),
                            false if controls.unfocused || !controls.space.down => Some(false),
                            false => None,
                        }
                    }
                };
                match let_go {
                    Some(true) => self.release(state, charge, on_screen),
                    Some(false) => Phase::default(),
                    None => charging(held + dt, by),
                }
            }
        }
    }

    fn flying(&mut self, mut flying: Flying, state: &mut ThrowState, controls: &Controls, dt: f64) -> Phase {
        flying.shown_for += dt;
        if (controls.clicked && flying.shown_for >= SKIP_GUARD) || controls.space.pressed {
            flying.pace = Pace::Fast;
        }
        // A skipped flight jumps a fifth of a second per frame: the camera
        // stays at its place beside the plane.
        self.cut |= flying.pace == Pace::Fast;
        match flying.flight.advance(dt, flying.pace) {
            None => Phase::Flying(flying),
            Some(end) => {
                let flown = flying.flight.flown(end);
                state.log.add(flown.path(record::LINE_POINTS));
                let landed = Landed::new(flown, flying.origin, &self.airframe);
                self.settle = SETTLE + landed.comes_to_rest_in();
                self.cut = false;
                Phase::Landed(landed)
            }
        }
    }

    /// The next throw from a result, by something the player does on the
    /// view or with the keys. The rule is the same for a mouse and a
    /// finger, and in both ways to throw:
    ///
    /// - a drag turns the view (see [`Session::steer`]);
    /// - a press that comes up again without moving puts the plane back
    ///   into the hand, ready to aim or to set;
    /// - the space key throws: at once with exact values, and by aim and
    ///   hold it starts to charge.
    ///
    /// `rested` is false just after a landing, when a click is still the
    /// player's last click on the flight.
    fn next_throw(
        &mut self,
        state: &mut ThrowState,
        controls: &Controls,
        rested: bool,
        on_screen: &Camera,
    ) -> Option<Phase> {
        if controls.space.pressed {
            return Some(match state.mode {
                ThrowMode::Exact => self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen),
                ThrowMode::AimAndHold => {
                    self.back_to_hand();
                    Phase::Aiming(Aiming {
                        hand: Hand::Charging(Charging { held: 0.0, by: Trigger::Key }),
                        refused: None,
                    })
                }
            });
        }
        (controls.clicked && rested).then(|| {
            self.back_to_hand();
            Phase::default()
        })
    }

    fn replay(&mut self, mut replay: Replay, controls: &Controls, dt: f64) -> Phase {
        let duration = replay.landed.flown.duration();
        if controls.space.pressed {
            self.cut |= replay.toggle();
        }
        if replay.playing {
            // Like a flight in the air, no frame shows more than the
            // flight of a full budget of steps: on a device that draws
            // slowly the replay runs in slow motion, as the flight did.
            let pace = if replay.slow { SLOW_MOTION } else { 1.0 };
            replay.time += (dt * pace).min(STEPS_PER_FRAME as f64 * PHYSICS_DT);
            if replay.time >= duration {
                replay.time = duration;
                replay.playing = false;
                self.settle = SETTLE + replay.landed.comes_to_rest_in();
            }
        }
        replay.ended_for = if replay.at_the_end() { replay.ended_for + dt } else { 0.0 };
        Phase::Replay(replay)
    }

    /// One frame of "Throw it 20 times": as many physics steps as the
    /// budget allows, over as many throws as they reach.
    fn series(&mut self, mut series: Series, state: &mut ThrowState, dt: f64) -> Phase {
        self.series_steps = series_budget(self.series_steps, dt);
        let mut budget = self.series_steps;
        while budget > 0 && series.done.len() < SERIES_THROWS {
            let mut flight = match series.current.take() {
                Some(flight) => flight,
                None => {
                    let thrown = scattered(series.base, series.seed, series.done.len());
                    match Flight::start(&mut self.airframe, thrown, self.environment, series.paper) {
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
                    series.done.push(SeriesThrow::of(&flown, path));
                }
            }
        }
        if series.done.len() == SERIES_THROWS {
            self.settle = SETTLE;
            let Series { origin, base, seed, paper, done, .. } = series;
            Phase::SeriesDone(SeriesDone { origin, base, seed, paper, throws: done })
        } else {
            Phase::Series(series)
        }
    }

    /// The point the view is about: the plane where it shows, the hand, or
    /// the middle of a series. The player's own view turns around it and
    /// goes with it.
    fn subject(&self) -> DVec3 {
        match &self.phase {
            Phase::Flying(flying) => flying.flight.state().position,
            Phase::Landed(landed) => landed.centre(landed.shown_for),
            Phase::Replay(replay) if replay.at_the_end() => replay.landed.centre(replay.ended_for),
            Phase::Replay(replay) => replay.landed.flown.state_at(replay.time).position,
            Phase::SeriesDone(done) => done.bounds(self.radius).centre,
            Phase::Aiming(_) | Phase::Series(_) => release_point(),
        }
    }

    /// What the following camera shows in a view `view`, if the stage shows
    /// a flight.
    fn shot(&self, view: Rect) -> Option<Shot> {
        let place = beside(view, self.card);
        match &self.phase {
            Phase::Flying(flying) => {
                let state = flying.flight.state();
                // How fast the plane moves on screen.
                let pace = match flying.pace {
                    Pace::RealTime => flight::release_pace(flying.flight.time()),
                    Pace::Fast => 1.0,
                };
                Some(Shot::flight(state.position, state.velocity, pace, along(&flying.flight.thrown())))
            }
            Phase::Landed(landed) => Some(landed.shot(place)),
            Phase::Replay(replay) if replay.at_the_end() => Some(replay.landed.shot(place)),
            Phase::Replay(replay) => {
                let flown = &replay.landed.flown;
                let state = flown.state_at(replay.time);
                let pace = match (replay.playing, replay.slow) {
                    (false, _) => 0.0,
                    (true, true) => SLOW_MOTION,
                    (true, false) => 1.0,
                };
                Some(Shot::flight(state.position, state.velocity, pace, along(&flown.thrown)))
            }
            Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
        }
    }

    fn scene(&self, plane: &FlightReady, state: &ThrowState) -> SceneContent {
        let mut scene = SceneContent::default();
        let model = self.airframe.model();
        // The newest line of the log is the flight a result or a replay
        // shows, which has its own trail.
        let earlier = match &self.phase {
            Phase::Landed(_) | Phase::Replay(_) => state.log.throws().split_last().map_or(&[][..], |(_, rest)| rest),
            Phase::Aiming(_) | Phase::Flying(_) => state.log.throws(),
            Phase::Series(_) | Phase::SeriesDone(_) => &[],
        };
        for throw in earlier.iter().rev().take(EARLIER_TRAILS) {
            scene.polyline(throw.points(), EARLIER_TRAIL);
        }
        // Bending paper shows as it is bent at the moment shown (D73).
        let bent = match &self.phase {
            Phase::Flying(flying) => flying.flight.bent_now(),
            Phase::Landed(landed) => landed.bent(),
            Phase::Replay(replay) if replay.at_the_end() => replay.landed.bent(),
            Phase::Replay(replay) => replay.landed.flown.bent_at(replay.time),
            Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
        };
        let pose = match &self.phase {
            Phase::Aiming(aiming) => {
                let release = pending(state, &aiming.hand, self.gauge()).params().release();
                let charge = match aiming.hand {
                    Hand::Charging(charging) => Charge::after(charging.held),
                    Hand::Open => Charge::EMPTY,
                };
                scene.polyline(&arc(&release, self.environment.gravity), Pen::PENCIL);
                let mut pose = flight::pose(&release, model);
                pose.translation -= release.velocity.normalize_or_zero() * DRAW_BACK * charge.fraction();
                pose
            }
            Phase::Flying(flying) => {
                let kept = flying.flight.kept();
                let now = flying.flight.state();
                let trail = Path::through(
                    kept.iter().map(|state| state.position).chain([now.position]),
                    kept.len() + 1,
                    TRAIL_POINTS,
                );
                scene.polyline(trail.points(), Pen::PENCIL);
                flight::pose(&now, model)
            }
            Phase::Landed(landed) => {
                scene.polyline(landed.flown.path(TRAIL_POINTS).points(), Pen::PENCIL);
                scene.marks.extend(touch_mark(landed.flown.ending()));
                landed.pose(landed.shown_for, &self.airframe)
            }
            Phase::Replay(replay) => {
                let flown = &replay.landed.flown;
                scene.polyline(flown.path_until(replay.time, TRAIL_POINTS).points(), Pen::PENCIL);
                match replay.at_the_end() {
                    true => {
                        scene.marks.extend(touch_mark(flown.ending()));
                        replay.landed.pose(replay.ended_for, &self.airframe)
                    }
                    false => flight::pose(&flown.state_at(replay.time), model),
                }
            }
            Phase::Series(Series { done: throws, .. }) | Phase::SeriesDone(SeriesDone { throws, .. }) => {
                for throw in throws {
                    scene.polyline(throw.path.points(), Pen::PENCIL);
                    scene.marks.extend(touch_mark(throw.ending));
                }
                Pose::at(release_point() - model.center_of_mass())
            }
        };
        let geometry = bent.map_or_else(|| Arc::clone(plane.geometry()), Arc::new);
        scene.paper = Some(Placed { geometry, pose });
        scene
    }

    /// The camera of this frame. `on_screen` is the picture the player
    /// sees, from which the following camera starts.
    ///
    /// The screen places its own cameras itself. The player's own view is
    /// the shell's orbit camera, started anew whenever the player takes the
    /// view over: that camera keeps the player's turn for as long as the
    /// step is open, and a view turned during one flight would otherwise
    /// show the plane in the hand from above for every later throw.
    fn film(&mut self, dt: f64, view: Rect, on_screen: &Camera) -> CameraRequest {
        let aspect = aspect(view);
        let subject = self.subject();
        if let Look::Own { view, anew } = &mut self.look {
            let orbit = view.orbit(subject);
            return if std::mem::take(anew) { CameraRequest::OrbitAnew(orbit) } else { CameraRequest::Orbit(orbit) };
        }
        let hall = self.environment.hall;
        let stage = Stage { hall: &hall, aspect, radius: self.radius };
        CameraRequest::Set(match (self.shot(view), &self.phase) {
            (Some(shot), _) => {
                let chase = self.chase.get_or_insert_with(|| Follow::from(on_screen));
                if std::mem::take(&mut self.cut) {
                    chase.cut_to(&shot, &stage);
                } else {
                    chase.follow(&shot, &stage, dt);
                }
                chase.camera(subject, &stage)
            }
            (None, Phase::SeriesDone(done)) => {
                camera::framed(done.bounds(self.radius), HAND_YAW, SERIES_PITCH, SERIES_ROOM, aspect)
            }
            (None, _) => hand_camera(self.radius, aspect),
        })
    }

    /// While the plane is in the hand and the pointer aims and charges, the
    /// pointer on the view belongs to the throw. Otherwise it is the
    /// camera's: the shell turns the player's own view with it.
    fn pointer(&self, mode: ThrowMode) -> Pointer {
        if self.may_turn(mode) { Pointer::Camera } else { Pointer::Screen }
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
fn pending(state: &ThrowState, hand: &Hand, gauge: Gauge) -> ThrowSettings {
    match (state.mode, hand) {
        (ThrowMode::Exact, _) => state.settings(),
        (ThrowMode::AimAndHold, Hand::Charging(charging)) => state.aim.with(gauge.speed(Charge::after(charging.held))),
        (ThrowMode::AimAndHold, Hand::Open) => state.aim.with(gauge.speed(Charge::EMPTY)),
    }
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

/// Where a flight first touched the hall, as the flight model measured it.
fn touch_point(ending: Option<Ending>) -> Option<DVec3> {
    ending.and_then(|ending| ending.landing()).map(|landing| landing.point)
}

/// A dot where a flight touched the hall.
fn touch_mark(ending: Option<Ending>) -> Option<Mark> {
    touch_point(ending).map(|at| Mark { at, kind: MarkKind::Landmark })
}

#[cfg(test)]
mod tests;
