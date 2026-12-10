//! A flight: the simulation of `paper-flight` advanced a few steps per
//! frame, and what it leaves behind.
//!
//! - [`Airframe`] is a plane as a flight needs it: its flight model, how it
//!   handles (`paper_flight::Handling`), and how stiff it is.
//! - [`Airframes`] keeps the airframe of every plane worked out so far, so
//!   that no plane is worked out twice.
//! - [`Flight`] is a flight in progress. [`Flight::advance`] runs as many
//!   physics steps as the frame's time asks for, up to a fixed number, so a
//!   slow device shows the flight in slow motion and never waits for it.
//! - [`Flown`] is a flight that has ended: its states every few
//!   milliseconds, for the trail, the flight record and the replay, and the
//!   report of `paper-flight` on it (D20): class, events, numbers, tip.
//!
//! A flight flies stiff paper or bending paper (D73, the switch "Paper
//! bends"). Both fold up by one rule, that of the bending model (D68): a
//! part that turns beyond `flex::FOLD_LIMIT` for `FOLD_TIME`. So every
//! throw needs the plane's bending model, whichever the paper.
//! [`Stepper::new`] is the one place that chooses how a throw flies; the
//! test throws of [`FoldSearch`], which find the mark "can fold up", fly
//! through it too.

use std::cell::Cell;
use std::sync::{Arc, Mutex, PoisonError};

use paper_flight::flex::{FlexError, FlexModel, Layers, ReleaseShape, Shape};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{
    AeroParams, Ending, Environment, FlightModel, FlightReport, Handling, ModelError, PHYSICS_DT, RigidState,
    Simulation, SimulationError, ThrowParams, Trajectory,
};
use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DVec3};
use paper_render::Pose;

use super::settings::{Paper, ReleaseAngles, ThrowSettings, range};
use crate::plane::FlightReady;

/// The most physics steps one frame of a flight in real time runs: 40 ms of
/// flight. A window that draws 25 frames a second or more shows the flight
/// in real time; a slower one shows it in slow motion, and no frame ever
/// computes more than this.
///
/// Measured with `the_flights_of_the_gallery_planes_are_printed` in
/// `tests.rs` (a native debug build with `paper-flight` optimised, as the
/// workspace builds it; the machine had a load of 5 to 17 on 16 threads):
/// one step takes 10 to 45 µs, depending on the plane, and took 30 to
/// 150 µs before the flight model got faster. A full budget therefore takes
/// 0.8 to 3.6 ms (12 ms with the slower model). Not measured in a browser.
pub const STEPS_PER_FRAME: usize = 80;
/// The most steps a frame runs when the player skips to the end of a
/// flight. 0.2 s of flight, 4 to 18 ms by the same measurement (60 ms with
/// the slower model): the window then draws fewer frames, and still answers.
pub const FAST_STEPS_PER_FRAME: usize = 400;
/// Every this many steps a state is kept: every 5 ms, 200 a second. Enough
/// for a replay in slow motion, and a flight of [`CUT_OFF`] seconds stays
/// below a megabyte. It is also the interval at which the flight report of
/// `paper-flight` looks at a flight, so the report on the kept states is
/// the report on the whole flight.
pub const KEEP_EVERY: usize = 10;
/// Seconds after which a flight that has not landed is stopped. The longest
/// flight of a paper plane indoors lasted 31.2 s (research note 08).
pub const CUT_OFF: f64 = 40.0;

/// The release is shown in slow motion (see [`release_pace`]): at this
/// share of real time for the first [`SLOW_UNTIL`] seconds of the flight,
/// and in real time from [`REAL_FROM`] seconds on.
///
/// Why: a toss of a dart lasts 1 to 1.5 s, and what decides it happens in
/// the first tenths of a second, when the plane turns its nose into the
/// wind or rears up. In real time that is a handful of frames. Slowed, the
/// player sees the plane leave the hand. The flight itself is not changed,
/// and the time readout counts the seconds of the flight.
pub const RELEASE_PACE: f64 = 0.3;
pub const SLOW_UNTIL: f64 = 0.12;
pub const REAL_FROM: f64 = 0.4;

/// How fast a flight is shown `time` seconds after the release, as a share
/// of real time: [`RELEASE_PACE`] at first, then rising smoothly to 1.
pub fn release_pace(time: f64) -> f64 {
    let along = ((time - SLOW_UNTIL) / (REAL_FROM - SLOW_UNTIL)).clamp(0.0, 1.0);
    RELEASE_PACE + (1.0 - RELEASE_PACE) * along * along * (3.0 - 2.0 * along)
}

/// How often this thread has done the two slow pieces of work on a plane
/// since it started. Tests count with it that no plane is worked out twice,
/// and `start_times` in `tests/shell.rs` reads what a start costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Builds {
    /// Flight models with their handling values ([`Airframe::new`]).
    pub models: u32,
    /// Stiffnesses ([`Airframe::stiffen`]).
    pub stiffnesses: u32,
    /// Bending models started ([`Airframe::start_bending`]).
    pub bendings: u32,
}

thread_local! {
    static BUILDS: Cell<Builds> = const { Cell::new(Builds { models: 0, stiffnesses: 0, bendings: 0 }) };
}

/// See [`Builds`].
pub fn builds() -> Builds {
    BUILDS.get()
}

/// How stiff a plane is, once that is worked out.
#[derive(Debug, Clone)]
enum Stiffness {
    /// Not worked out yet. It takes 15 to 93 ms for the planes of the
    /// gallery, against 3 to 10 ms for the flight model with the handling
    /// values (a release build, see the README, "Slow starts"), so no frame
    /// does both.
    Unknown,
    /// `None` for a plane whose stiffness cannot be worked out: it flies as
    /// a rigid one. Shared, because every flight of the plane reads it.
    Known(Option<Arc<Structure>>),
}

/// Whether the work on a bending model runs beside the frames: natively on
/// a thread of its own. The browser build has no second thread, so there
/// the work runs in a frame of its own when [`Airframe::take_bending`]
/// takes it.
pub const RUNS_BESIDE: bool = cfg!(not(target_arch = "wasm32"));

/// Seconds of frames after which the screen takes the bending model that is
/// being worked out (D73), waiting for the rest of the work if it is not
/// done. Natively the work takes 0.1 to 0.7 s for the planes of the gallery
/// on a loaded machine (`the_bending_of_the_gallery_planes_is_printed` in
/// `tests.rs`), so it is mostly done by then. The time is counted in the
/// frames' own seconds, never on the clock: a session replays to the same
/// states (D64) only if the model arrives in the same frame. In the browser
/// the work starts in the frame after the one that says "One moment".
///
/// A throw does not wait for this time: it takes the model at once, and
/// waits for the work if it runs (see [`Stepper::new`]).
const READY_AFTER: f64 = if RUNS_BESIDE { 0.75 } else { 0.0 };

/// How far the bending of a plane is worked out (D73). Every throw needs it
/// (D68), so it is started as soon as the plane is stiffened.
#[derive(Debug, Clone)]
enum Bendable {
    /// Not started yet.
    Unasked,
    /// Being worked out by `job`, for `waited` seconds of the screen's
    /// frames so far (see [`READY_AFTER`]).
    Preparing { job: Job, waited: f64 },
    /// Worked out. `Err` for a plane that cannot bend: it flies stiff.
    Known(Result<Arc<FlexModel>, Unbendable>),
}

/// Why a plane has no bending model. It then flies as a rigid plane with
/// either paper, and never folds up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unbendable {
    /// Its stiffness cannot be worked out, and its bending needs it.
    NoStiffness,
    /// Its paper has no bending model (`FlexModel::new` refused it).
    Model(FlexError),
}

/// How far the bending of a plane is, as the throw panel says it (D73).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    /// Not worked out yet: being worked out, or about to be.
    Waiting,
    Ready,
    /// The plane cannot bend, so it flies rigid and never folds up.
    Cannot(Unbendable),
}

/// The work of `FlexModel::new` for one plane. Every copy of the plane's
/// airframe shares it: the one the screen took it from and the one kept for
/// the next visit.
#[derive(Clone)]
struct Job(Arc<Mutex<Work>>);

enum Work {
    /// To be done in the frame that takes it. Only the browser queues work.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Queued {
        plane: Arc<PlaneGeometry>,
        structure: Arc<Structure>,
    },
    /// Running on a thread of its own. `None` once joined, for the moment
    /// [`Job::take`] holds the result.
    #[cfg(not(target_arch = "wasm32"))]
    Running(Option<std::thread::JoinHandle<Result<FlexModel, FlexError>>>),
    Done(Result<Arc<FlexModel>, FlexError>),
}

impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let work = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        f.write_str(match &*work {
            Work::Queued { .. } => "Job::Queued",
            #[cfg(not(target_arch = "wasm32"))]
            Work::Running(_) => "Job::Running",
            Work::Done(Ok(_)) => "Job::Done(Ok)",
            Work::Done(Err(_)) => "Job::Done(Err)",
        })
    }
}

/// The bending model of `plane` with loose layers, the pick of
/// `docs/flight/flexible-plane.md` ("Open decisions").
fn bending_model(plane: &PlaneGeometry, structure: Structure) -> Result<FlexModel, FlexError> {
    FlexModel::new(plane, structure, Layers::Loose)
}

impl Job {
    /// Starts the work on the bending model of `plane`: natively on a
    /// thread of its own, in the browser not before it is taken.
    fn start(plane: &Arc<PlaneGeometry>, structure: Arc<Structure>) -> Job {
        #[cfg(not(target_arch = "wasm32"))]
        let work = {
            let (plane, structure) = (Arc::clone(plane), Structure::clone(&structure));
            Work::Running(Some(std::thread::spawn(move || bending_model(&plane, structure))))
        };
        #[cfg(target_arch = "wasm32")]
        let work = Work::Queued { plane: Arc::clone(plane), structure };
        Job(Arc::new(Mutex::new(work)))
    }

    /// The model, once the work is done: waits for the thread, or does the
    /// work now. A panic of the work is the program's own and goes on here.
    fn take(&self) -> Result<Arc<FlexModel>, FlexError> {
        let mut work = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let result = match &mut *work {
            Work::Done(result) => return result.clone(),
            Work::Queued { plane, structure } => bending_model(plane, Structure::clone(structure)),
            #[cfg(not(target_arch = "wasm32"))]
            Work::Running(handle) => match handle.take().map(std::thread::JoinHandle::join) {
                Some(Ok(result)) => result,
                Some(Err(panic)) => std::panic::resume_unwind(panic),
                None => unreachable!("a job is joined only here, and then holds its result"),
            },
        }
        .map(Arc::new);
        *work = Work::Done(result.clone());
        result
    }
}

/// The largest turn of a part of `flex`'s plane against the paper across
/// its fold line in `shape`, radians: what D49 compares with its limit.
fn largest_turn(flex: &FlexModel, shape: &Shape) -> f64 {
    flex.part_turns(shape).iter().map(|turn| turn.length()).fold(0.0, f64::max)
}

/// Seconds of flight that a try of [`FoldSearch`] flies. The largest turn
/// of a part comes at the release for most planes of the gallery, and up to
/// 0.7 s later for The Basic, which pitches up and bends most then (44° at
/// 10 m/s; `the_bending_of_the_gallery_planes_is_printed` in `tests.rs`).
const FOLD_TRY_TIME: f64 = 1.0;

/// How many speeds below the top of the slider [`FoldSearch`] tries: each
/// halves the range in which the speed lies, to 0.26 m/s.
const FOLD_SEARCH_ROUNDS: usize = 7;

/// Physics steps [`FoldSearch`] runs in a frame. Natively (W5, a release
/// build, load average about 20) a search for one paper takes 5 to 51 such
/// frames and 30 to 580 ms in all, at most about 11 ms a frame, so the
/// mark "can fold up" is there within a second and no frame waits for it.
/// The browser computes a step about six times slower (200 steps took
/// 50 ms in Chromium), so it runs fewer. Like a series, the search is worked
/// out in frames, never on a thread: a session then replays to the same
/// states.
pub const FOLD_SEARCH_STEPS_PER_FRAME: usize = if cfg!(target_arch = "wasm32") { 50 } else { 200 };

/// The paper and the release angles a mark "can fold up" is for.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FoldCase {
    paper: Paper,
    angles: ReleaseAngles,
}

/// The search for the release speed above which a throw of `case` can fold
/// the plane up (D73, D68): the slowest speed whose first
/// [`FOLD_TRY_TIME`] seconds of flight turn a part beyond `FOLD_LIMIT`,
/// which `paper-flight` records as a strain, or fold it up. Whether a throw
/// there folds up depends on how long the load lasts (D49). It flies the top
/// of the slider first, then halves the range [`FOLD_SEARCH_ROUNDS`] times.
/// Each try flies as a throw of that paper flies ([`Stepper::new`]), so the
/// marks of stiff and of bending paper differ only by the paper.
///
/// The halving takes the bend to grow with the speed. For most planes it
/// does; The Basic's does not everywhere (44° at 10 m/s, 34° at 12 m/s with
/// bending paper), so a throw below the mark can reach the limit too. The
/// mark therefore says "can fold up", never "folds up".
#[derive(Debug, Clone)]
struct FoldSearch {
    case: FoldCase,
    /// The fastest speed tried that held.
    holds: f64,
    /// The slowest speed tried that reached the limit. `None` until the top
    /// of the slider is tried.
    folds: Option<f64>,
    rounds: usize,
    /// The try in the air: its speed and its flight. `None` for a speed that
    /// cannot be thrown, which counts as one that holds.
    try_speed: f64,
    flight: Option<Stepper>,
}

impl FoldSearch {
    fn new(flex: &Arc<FlexModel>, case: FoldCase, environment: &Environment) -> FoldSearch {
        let mut search =
            FoldSearch { case, holds: *range::SPEED.start(), folds: None, rounds: 0, try_speed: 0.0, flight: None };
        search.try_at(*range::SPEED.end(), flex, environment);
        search
    }

    fn try_at(&mut self, speed: f64, flex: &Arc<FlexModel>, environment: &Environment) {
        let throw = ThrowSettings { speed, angles: self.case.angles }.params();
        self.try_speed = speed;
        self.flight = Stepper::new(flex.structure().model(), Some(flex), self.case.paper, throw, *environment).ok();
    }

    /// Runs at most `steps` physics steps. Returns the speed once it is
    /// found: `None` inside it if no speed of the slider reaches the limit.
    fn run(&mut self, steps: usize, flex: &Arc<FlexModel>, environment: &Environment) -> Option<Option<f64>> {
        let mut left = steps;
        while left > 0 {
            let (ran, reached) = match &mut self.flight {
                None => (1, Some(false)),
                Some(flight) => try_flight(flight, left),
            };
            left = left.saturating_sub(ran);
            let Some(reached) = reached else { continue };
            match (self.folds, reached) {
                (None, false) => return Some(None),
                (_, true) => self.folds = Some(self.try_speed),
                (Some(_), false) => self.holds = self.try_speed,
            }
            if self.folds.is_some() && self.try_speed < *range::SPEED.end() {
                self.rounds += 1;
            }
            let folds = self.folds.unwrap_or(*range::SPEED.end());
            if self.rounds == FOLD_SEARCH_ROUNDS {
                return Some(Some(folds));
            }
            self.try_at((self.holds + folds) / 2.0, flex, environment);
        }
        None
    }
}

/// Flies a try of [`FoldSearch`] for at most `steps` steps. Returns the
/// steps it ran, and once it is decided whether it reached the limit: a
/// strain (a part beyond the limit), with or without folding up, is
/// recorded in the step that reaches it, for either paper.
fn try_flight(flight: &mut Stepper, steps: usize) -> (usize, Option<bool>) {
    for ran in 1..=steps {
        let ending = flight.step();
        let simulation = flight.simulation();
        match ending {
            _ if !simulation.strains().is_empty() => return (ran, Some(true)),
            Some(_) => return (ran, Some(false)),
            None if simulation.time() >= FOLD_TRY_TIME => return (ran, Some(false)),
            None => {}
        }
    }
    (steps, None)
}

/// What an airframe knows of the speeds above which a throw can fold it up,
/// by paper and release angles, newest last, and the search under way.
#[derive(Debug, Clone, Default)]
struct FoldSpeeds {
    known: Vec<(FoldCase, Option<f64>)>,
    search: Option<FoldSearch>,
}

/// How many speeds an airframe keeps: for both papers, the angles of the
/// exact fields and of aim and hold, and a few more for a player who goes
/// back and forth.
const KEPT_FOLD_SPEEDS: usize = 8;

/// A plane as a flight needs it: how it flies, how it handles, how stiff it
/// is, and how it bends. Everything in it follows from the geometry and is
/// worked out once per plane.
#[derive(Debug, Clone)]
pub struct Airframe {
    geometry: Arc<PlaneGeometry>,
    model: FlightModel,
    handling: Handling,
    stiffness: Stiffness,
    bendable: Bendable,
    fold_speeds: FoldSpeeds,
}

/// Two airframes are equal if they are of the same plane: everything else
/// in them follows from its geometry.
impl PartialEq for Airframe {
    fn eq(&self, other: &Airframe) -> bool {
        Arc::ptr_eq(&self.geometry, &other.geometry) || self.geometry == other.geometry
    }
}

impl Airframe {
    /// The flight model and the handling values of `plane` in the air of
    /// `environment`. The stiffness follows with [`Airframe::stiffen`].
    pub fn new(plane: &Arc<PlaneGeometry>, environment: &Environment) -> Result<Airframe, ModelError> {
        BUILDS.set(Builds { models: builds().models + 1, ..builds() });
        let model = FlightModel::new(plane)?;
        let handling = model.handling(environment, &AeroParams::default());
        Ok(Airframe {
            geometry: Arc::clone(plane),
            model,
            handling,
            stiffness: Stiffness::Unknown,
            bendable: Bendable::Unasked,
            fold_speeds: FoldSpeeds::default(),
        })
    }

    pub fn geometry(&self) -> &Arc<PlaneGeometry> {
        &self.geometry
    }

    pub fn model(&self) -> &FlightModel {
        &self.model
    }

    /// What the force model says about the plane before it is thrown (D20).
    pub fn handling(&self) -> &Handling {
        &self.handling
    }

    /// Lets the plane handle as `handling` says, for tests of what shows
    /// the handling of planes the gallery does not have.
    #[cfg(test)]
    pub fn handles_as(&mut self, handling: Handling) {
        self.handling = handling;
    }

    /// Whether [`Airframe::stiffen`] has run.
    pub fn is_stiffened(&self) -> bool {
        matches!(self.stiffness, Stiffness::Known(_))
    }

    /// Works out how stiff the plane is, unless that is known.
    pub fn stiffen(&mut self) {
        if !self.is_stiffened() {
            BUILDS.set(Builds { stiffnesses: builds().stiffnesses + 1, ..builds() });
            let structure = Structure::new(&self.geometry, &self.model, StiffnessParams::default());
            self.stiffness = Stiffness::Known(structure.ok().map(Arc::new));
        }
    }

    /// The release speed above which a throw at the release angles `angles`
    /// can fold the plane up, in m/s, for a flight with the switch "Paper
    /// bends" at `paper`: found by test throws of the way the plane then
    /// flies ([`Airframe::flies`], [`FoldSearch`]), so that the mark "can
    /// fold up" and the card's sentence are true of the throws the player
    /// makes, and the marks of the two papers differ only by the paper.
    /// `None` until [`Airframe::search_folds`] has found it for this paper
    /// and these angles, if no speed of the slider reaches the limit, and
    /// for a plane without a bending model, which never folds up.
    pub fn folds_above(&self, angles: ReleaseAngles, paper: Paper) -> Option<f64> {
        let case = FoldCase { paper: self.flies(paper), angles };
        let known = self.fold_speeds.known.iter().find(|(known, _)| *known == case);
        known.and_then(|(_, speed)| *speed)
    }

    /// One frame of the search for the speed above which a throw at
    /// `angles` with the switch at `paper` can fold the plane up in the air
    /// of `environment`: at most [`FOLD_SEARCH_STEPS_PER_FRAME`] physics
    /// steps. A search for another case is given up. Returns whether the
    /// speed is still being searched, so the screen asks for the next frame.
    /// Nothing to do before the bending model is known.
    pub fn search_folds(&mut self, angles: ReleaseAngles, paper: Paper, environment: &Environment) -> bool {
        let case = FoldCase { paper: self.flies(paper), angles };
        let Bendable::Known(Ok(flex)) = &self.bendable else { return false };
        let speeds = &mut self.fold_speeds;
        if speeds.known.iter().any(|(known, _)| *known == case) {
            return false;
        }
        let search = match &mut speeds.search {
            Some(search) if search.case == case => search,
            other => other.insert(FoldSearch::new(flex, case, environment)),
        };
        let Some(found) = search.run(FOLD_SEARCH_STEPS_PER_FRAME, flex, environment) else { return true };
        speeds.search = None;
        speeds.known.push((case, found));
        let extra = speeds.known.len().saturating_sub(KEPT_FOLD_SPEEDS);
        speeds.known.drain(..extra);
        false
    }

    fn structure(&mut self) -> Option<Arc<Structure>> {
        self.stiffen();
        match &self.stiffness {
            Stiffness::Known(structure) => structure.clone(),
            Stiffness::Unknown => None,
        }
    }

    /// How far the bending of the plane is worked out (D73).
    pub fn readiness(&self) -> Readiness {
        match (&self.stiffness, &self.bendable) {
            (_, Bendable::Known(Ok(_))) => Readiness::Ready,
            (_, Bendable::Known(Err(why))) => Readiness::Cannot(*why),
            (Stiffness::Known(None), _) => Readiness::Cannot(Unbendable::NoStiffness),
            (_, Bendable::Unasked | Bendable::Preparing { .. }) => Readiness::Waiting,
        }
    }

    /// How a throw with the switch "Paper bends" at `paper` flies this
    /// plane: bending only if the plane can bend.
    pub fn flies(&self, paper: Paper) -> Paper {
        match (paper, self.readiness()) {
            (Paper::Bending, Readiness::Waiting | Readiness::Ready) => Paper::Bending,
            (Paper::Bending, Readiness::Cannot(_)) | (Paper::Stiff, _) => Paper::Stiff,
        }
    }

    /// Starts to work out how the plane bends, unless that has started:
    /// natively on a thread of its own, in the browser when it is taken. The
    /// stiffness comes first and is worked out here if it is missing, which
    /// blocks the frame for 15 to 254 ms.
    pub fn start_bending(&mut self) {
        if !matches!(self.bendable, Bendable::Unasked) {
            return;
        }
        self.bendable = match self.structure() {
            None => Bendable::Known(Err(Unbendable::NoStiffness)),
            Some(structure) => {
                BUILDS.set(Builds { bendings: builds().bendings + 1, ..builds() });
                Bendable::Preparing { job: Job::start(&self.geometry, structure), waited: 0.0 }
            }
        };
    }

    /// One frame of `dt` seconds of the throw screen: starts the work on the
    /// bending, or takes its result once it has had [`READY_AFTER`] seconds
    /// of frames. The frame that starts it does not take it, so the player
    /// sees "One moment" before the browser works.
    pub fn prepare_bending(&mut self, dt: f64) {
        match &mut self.bendable {
            Bendable::Unasked => self.start_bending(),
            Bendable::Preparing { waited, .. } => {
                *waited += dt;
                if *waited >= READY_AFTER {
                    self.take_bending();
                }
            }
            Bendable::Known(_) => {}
        }
    }

    /// The bending model, now: waits for the work that runs, or does it.
    /// `None` for a plane that cannot bend, and if the work has not started.
    fn take_bending(&mut self) -> Option<Arc<FlexModel>> {
        if let Bendable::Preparing { job, .. } = &self.bendable {
            self.bendable = Bendable::Known(job.take().map_err(Unbendable::Model));
        }
        match &self.bendable {
            Bendable::Known(Ok(flex)) => Some(Arc::clone(flex)),
            Bendable::Unasked | Bendable::Preparing { .. } | Bendable::Known(Err(_)) => None,
        }
    }

    /// The bending model for a flight that starts now: worked out first
    /// if it is not, which then blocks the frame. `None` for a plane that
    /// cannot bend.
    fn bending_model(&mut self) -> Option<Arc<FlexModel>> {
        self.start_bending();
        self.take_bending()
    }

    /// How a flight that starts now with the switch "Paper bends" at
    /// `paper` flies ([`Airframe::flies`]), once the bending model every
    /// flight needs is worked out: here, if it is not, which then blocks
    /// the frame.
    pub fn ready_for(&mut self, paper: Paper) -> Paper {
        self.bending_model();
        self.flies(paper)
    }

    /// Makes the plane one whose paper `FlexModel::new` refuses, for tests
    /// of what the screen says of such a plane.
    #[cfg(test)]
    pub fn cannot_bend(&mut self) {
        self.bendable = Bendable::Known(Err(Unbendable::Model(FlexError::MassMismatch)));
    }

    /// What is still to work out before a throw flies without a wait, if
    /// anything. A bending model being worked out is not missing: its work
    /// runs. In the browser the bending model is never missing here: there
    /// it would block a frame for up to a few seconds while the player rests
    /// on another screen, and the next click would wait for it without a
    /// word. The throw screen works it out instead, after a frame that says
    /// "One moment".
    fn missing(&self) -> Option<Missing> {
        let bends = RUNS_BESIDE && matches!(self.bendable, Bendable::Unasked);
        match &self.stiffness {
            Stiffness::Unknown => Some(Missing::Stiffness),
            Stiffness::Known(Some(_)) if bends => Some(Missing::Bending),
            Stiffness::Known(_) => None,
        }
    }

    /// How much of the plane is worked out, to compare two copies of its
    /// airframe: the stiffness, then the bending.
    fn progress(&self) -> (bool, u8) {
        let bending = match self.bendable {
            Bendable::Unasked => 0,
            Bendable::Preparing { .. } => 1,
            Bendable::Known(_) => 2,
        };
        (self.is_stiffened(), bending)
    }
}

/// The most planes whose airframe is kept: every plane of the gallery, and
/// some that the player made of them.
pub const KEPT_PLANES: usize = 16;

/// What is still to work out before a plane flies without a wait. The
/// pieces are separate calls into `paper-flight`. The first two block the
/// frame that makes them; the third, the bending model, which every throw
/// needs for its rule of folding up (D68), runs beside the frames natively
/// and blocks its frame in the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// The flight model and the handling values, and then the stiffness.
    Model,
    /// The stiffness, and then the bending model.
    Stiffness,
    /// The bending model alone (D73, D68).
    Bending,
}

/// The airframes worked out so far, one for each plane, the plane used
/// last at the end. A plane is the shaped geometry: two planes folded and
/// shaped alike are one plane here, wherever they came from. So a plane the
/// player throws, changes, and changes back is worked out once.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Airframes {
    kept: Vec<Kept>,
}

#[derive(Debug, Clone, PartialEq)]
struct Kept {
    plane: Arc<PlaneGeometry>,
    /// The error of a plane that cannot fly at all is kept too: asking
    /// again would give it again.
    airframe: Result<Airframe, ModelError>,
}

impl Airframes {
    /// Where the airframe of `plane` is kept. The search starts at the
    /// plane used last, which is the one asked for in nearly every call.
    fn place(&self, plane: &Arc<PlaneGeometry>) -> Option<usize> {
        self.kept.iter().rposition(|kept| Arc::ptr_eq(&kept.plane, plane) || kept.plane == *plane)
    }

    /// What is still to work out for `plane` before a throw, if anything.
    pub fn missing(&self, plane: &FlightReady) -> Option<Missing> {
        match self.place(plane.geometry()).map(|place| &self.kept[place].airframe) {
            None => Some(Missing::Model),
            Some(Ok(airframe)) => airframe.missing(),
            Some(Err(_)) => None,
        }
    }

    /// Works out the next piece that [`Airframes::missing`] names for
    /// `plane`, in the air of `environment`. Nothing if nothing is missing.
    /// The bending model starts on its thread and is not waited for.
    pub fn prepare(&mut self, plane: &FlightReady, environment: &Environment) {
        let missing = self.missing(plane);
        if missing == Some(Missing::Model) {
            self.put(plane.geometry(), Airframe::new(plane.geometry(), environment));
            return;
        }
        let Some(place) = self.place(plane.geometry()) else { return };
        let Ok(airframe) = &mut self.kept[place].airframe else { return };
        match missing {
            None | Some(Missing::Model) => {}
            Some(Missing::Stiffness) => airframe.stiffen(),
            Some(Missing::Bending) => airframe.start_bending(),
        }
    }

    /// The airframe of `plane` for a visit of the Throw step, or why the
    /// plane cannot fly. The flight model is worked out here if it is
    /// missing; the stiffness and the bending are left to whoever has the
    /// time.
    pub fn open(&mut self, plane: &FlightReady, environment: &Environment) -> Result<Airframe, ModelError> {
        if self.missing(plane) == Some(Missing::Model) {
            self.prepare(plane, environment);
        }
        let place = self.place(plane.geometry()).expect("the plane was just prepared");
        // The plane in use is the last to go when there are too many.
        let kept = self.kept.remove(place);
        let airframe = kept.airframe.clone();
        self.kept.push(kept);
        airframe
    }

    /// Keeps `airframe` in place of what was kept for its plane if more of
    /// it is worked out: a visit hands back the airframe it worked the
    /// stiffness or the bending out for.
    pub fn keep(&mut self, airframe: &Airframe) {
        let behind = match self.place(airframe.geometry()).map(|place| &self.kept[place].airframe) {
            Some(Ok(kept)) => kept.progress() < airframe.progress(),
            Some(Err(_)) | None => true,
        };
        if behind {
            let plane = Arc::clone(airframe.geometry());
            self.put(&plane, Ok(airframe.clone()));
        }
    }

    fn put(&mut self, plane: &Arc<PlaneGeometry>, airframe: Result<Airframe, ModelError>) {
        if let Some(place) = self.place(plane) {
            self.kept.remove(place);
        }
        self.kept.push(Kept { plane: Arc::clone(plane), airframe });
        let extra = self.kept.len().saturating_sub(KEPT_PLANES);
        self.kept.drain(..extra);
    }
}

/// Whether `plane` is a sheet that nobody folded: one layer everywhere,
/// all of it in one plane. Creases alone leave it so. Such a sheet can be
/// thrown, and it flutters down as a real one does (which is what makes
/// folding worth it); the card's advice for it is to fold it
/// (`text::advice`).
pub fn is_flat_sheet(plane: &PlaneGeometry) -> bool {
    let Some(first) = plane.panels().first() else { return false };
    plane
        .panels()
        .iter()
        .all(|panel| panel.stack_rank() == first.stack_rank() && panel.normal().dot(first.normal()) > 1.0 - 1e-9)
}

/// How fast a flight in progress is computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// As fast as time passes, after the slow motion of the release.
    RealTime,
    /// As fast as the frame's budget allows: the player skipped to the end.
    Fast,
}

/// How a flight ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
    /// The plane touched the hall or folded up in the air (D49, D68), as
    /// `paper-flight` says. The flight model is of a rigid plane and has no
    /// sliding, so the flight ends there.
    Ended(Ending),
    /// Still in the air after [`CUT_OFF`] seconds.
    CutOff,
}

impl End {
    /// The ending of the flight model. `None` for a flight that was cut off.
    pub fn ending(self) -> Option<Ending> {
        match self {
            End::Ended(ending) => Some(ending),
            End::CutOff => None,
        }
    }
}

/// The simulation of a flight, in one of the two ways of D73. Both fold up
/// by one rule (D68): a part of the bending model that turns beyond
/// `flex::FOLD_LIMIT`, 45°, for `FOLD_TIME`.
#[derive(Debug, Clone)]
enum Stepper {
    /// Stiff paper: `Simulation::stiff_watched`, whose plane flies as the
    /// rigid one of `Simulation::new`, bit for bit, while the bending model
    /// beside it watches for folding up. A plane without a bending model
    /// flies `Simulation::new` and never folds up.
    Stiff(Simulation),
    /// Bending paper (D46 to D49): `Simulation::flexible`.
    Bending(Bending),
}

/// A flight of bending paper, and the shapes it has kept.
#[derive(Debug, Clone)]
struct Bending {
    simulation: Simulation,
    flex: Arc<FlexModel>,
    /// The shape at each kept state, in step with them.
    shapes: Vec<Shape>,
    /// The largest turn of a part against its fold line at each kept
    /// state, radians.
    turns: Vec<f64>,
}

impl Bending {
    /// The shape now. A plane that `paper-flight` finds too stiff for any
    /// mode below its cap has none, and stays as it rests.
    fn shape(&self) -> Shape {
        self.simulation.shape().cloned().unwrap_or_else(|| self.flex.at_rest())
    }

    fn keep(&mut self) {
        let shape = self.shape();
        self.turns.push(largest_turn(&self.flex, &shape));
        self.shapes.push(shape);
    }
}

impl Stepper {
    /// The flight of `throw` of the plane of `model` with the switch "Paper
    /// bends" at `paper`: the one place that chooses how a flight is
    /// computed (D73, D68), for the player's throws and for the test throws
    /// of [`FoldSearch`]. `flex` is the plane's bending model; without one
    /// the plane flies rigid with either paper and never folds up. Fails
    /// like `Simulation::new`.
    fn new(
        model: &FlightModel,
        flex: Option<&Arc<FlexModel>>,
        paper: Paper,
        throw: ThrowParams,
        environment: Environment,
    ) -> Result<Stepper, SimulationError> {
        let params = AeroParams::default();
        Ok(match (flex, paper) {
            (Some(flex), Paper::Stiff) => {
                Stepper::Stiff(Simulation::stiff_watched(Arc::clone(flex), throw, environment, params)?)
            }
            (Some(flex), Paper::Bending) => {
                let simulation = Simulation::flexible(Arc::clone(flex), throw, environment, params)?;
                Stepper::Bending(Bending { simulation, flex: Arc::clone(flex), shapes: Vec::new(), turns: Vec::new() })
            }
            (None, Paper::Stiff | Paper::Bending) => {
                Stepper::Stiff(Simulation::new(model.clone(), throw, environment, params)?)
            }
        })
    }

    fn step(&mut self) -> Option<Ending> {
        match self {
            Stepper::Stiff(simulation) | Stepper::Bending(Bending { simulation, .. }) => simulation.advance(),
        }
    }

    fn simulation(&self) -> &Simulation {
        match self {
            Stepper::Stiff(simulation) | Stepper::Bending(Bending { simulation, .. }) => simulation,
        }
    }

    /// Keeps what goes with a kept state besides it: the shape of bending
    /// paper.
    fn keep(&mut self) {
        if let Stepper::Bending(bending) = self {
            bending.keep();
        }
    }

    fn bending(&self) -> Option<&Bending> {
        match self {
            Stepper::Bending(bending) => Some(bending),
            Stepper::Stiff(_) => None,
        }
    }
}

/// A flight in progress.
#[derive(Debug, Clone)]
pub struct Flight {
    stepper: Stepper,
    handling: Handling,
    thrown: ThrowSettings,
    /// The states kept so far: at release and after every [`KEEP_EVERY`] steps.
    kept: Vec<RigidState>,
    steps: usize,
    /// Time that has passed and is not simulated yet, below one step.
    owed: f64,
}

impl Flight {
    /// The flight at the moment of release, with the switch "Paper bends"
    /// at `paper`. Works out the stiffness of the plane first if that has
    /// not happened, and its bending model, which both papers need (D68):
    /// a throw waits for the model rather than fold up by another rule
    /// than the next throw.
    pub fn start(
        airframe: &mut Airframe,
        thrown: ThrowSettings,
        environment: Environment,
        paper: Paper,
    ) -> Result<Flight, SimulationError> {
        let flex = airframe.bending_model();
        let mut stepper = Stepper::new(&airframe.model, flex.as_ref(), paper, thrown.params(), environment)?;
        stepper.keep();
        let kept = vec![*stepper.simulation().state()];
        Ok(Flight { stepper, handling: airframe.handling, thrown, kept, steps: 0, owed: 0.0 })
    }

    pub fn thrown(&self) -> ThrowSettings {
        self.thrown
    }

    /// How the paper of this flight behaves.
    pub fn paper(&self) -> Paper {
        match self.stepper {
            Stepper::Bending(_) => Paper::Bending,
            Stepper::Stiff(_) => Paper::Stiff,
        }
    }

    /// The shape the plane left the hand in (D61): bent so that it balances
    /// the air load of the release, or unbent if that balance could not be
    /// found. `None` for a plane without a bending model.
    pub fn release_shape(&self) -> Option<ReleaseShape> {
        self.stepper.simulation().release_shape()
    }

    /// The plane as bent now, in the frame of its geometry. `None` for
    /// stiff paper: the plane then has its shaped geometry.
    pub fn bent_now(&self) -> Option<PlaneGeometry> {
        self.stepper.bending().map(|bending| bending.flex.bent(&bending.shape()))
    }

    /// The largest turn of a part against its fold line so far, at the
    /// kept states. `None` for stiff paper.
    pub fn most_bent(&self) -> Option<Angle> {
        self.stepper.bending().map(|bending| most(&bending.turns))
    }

    /// Seconds since release.
    pub fn time(&self) -> f64 {
        self.stepper.simulation().time()
    }

    /// The plane now, in the hall.
    pub fn state(&self) -> RigidState {
        *self.stepper.simulation().state()
    }

    /// The states kept so far, [`interval`] seconds apart.
    pub fn kept(&self) -> &[RigidState] {
        &self.kept
    }

    /// Lets `dt` seconds pass. Returns how the flight ended, once it has.
    pub fn advance(&mut self, dt: f64, pace: Pace) -> Option<End> {
        let steps = match pace {
            Pace::RealTime => {
                let shown = dt * release_pace(self.time());
                steps_due(&mut self.owed, shown)
            }
            Pace::Fast => FAST_STEPS_PER_FRAME,
        };
        self.run(steps).1
    }

    /// Runs up to `steps` physics steps. Returns how many it ran, and how
    /// the flight ended if it did.
    pub fn run(&mut self, steps: usize) -> (usize, Option<End>) {
        let last = (CUT_OFF / PHYSICS_DT).round() as usize;
        for ran in 0..steps {
            if self.steps >= last {
                return (ran, Some(End::CutOff));
            }
            let ending = self.stepper.step();
            self.steps += 1;
            if let Some(ending) = ending {
                return (ran + 1, Some(End::Ended(ending)));
            }
            if self.steps.is_multiple_of(KEEP_EVERY) {
                self.kept.push(self.state());
                self.stepper.keep();
            }
        }
        (steps, (self.steps >= last).then_some(End::CutOff))
    }

    /// The flight as a record, once [`Flight::advance`] has returned its end.
    pub fn flown(mut self, end: End) -> Flown {
        let mut samples = self.kept;
        // The state at the ending is the last sample, as the flight report
        // asks. A flight that was cut off stopped on a kept state.
        if end.ending().is_some() || !self.steps.is_multiple_of(KEEP_EVERY) {
            samples.push(*self.stepper.simulation().state());
            self.stepper.keep();
        }
        let trajectory = Trajectory {
            sample_interval: interval(),
            samples,
            ending: end.ending(),
            strains: self.stepper.simulation().strains().to_vec(),
        };
        let release = self.stepper.simulation().release_shape();
        let bends = match self.stepper {
            Stepper::Bending(Bending { flex, shapes, turns, .. }) => Some(Bends { flex, shapes, turns }),
            Stepper::Stiff(_) => None,
        };
        Flown::new(self.thrown, trajectory, &self.handling, bends, release)
    }
}

/// The largest of `turns`, radians, as an angle; zero for none.
fn most(turns: &[f64]) -> Angle {
    Angle::from_radians(turns.iter().copied().fold(0.0, f64::max))
}

/// What a flight of bending paper keeps besides its states (D73): the
/// shape at each of them, to draw the plane bent in the replay and at rest,
/// and how far it was bent then.
#[derive(Debug, Clone)]
struct Bends {
    flex: Arc<FlexModel>,
    /// In step with the states of the flight.
    shapes: Vec<Shape>,
    /// The largest turn of a part at each state, radians.
    turns: Vec<f64>,
}

/// Two records are equal if they are of the same model and kept the same.
impl PartialEq for Bends {
    fn eq(&self, other: &Bends) -> bool {
        Arc::ptr_eq(&self.flex, &other.flex) && self.shapes == other.shapes && self.turns == other.turns
    }
}

/// How many steps a frame of `dt` seconds runs in real time. `owed` carries
/// the part of a step left over to the next frame, so that many short
/// frames fly exactly as far as one long one. A frame that asks for more
/// than [`STEPS_PER_FRAME`] gets that many and the rest is dropped: the
/// flight then runs slower than time, which is the point.
pub fn steps_due(owed: &mut f64, dt: f64) -> usize {
    *owed += dt.max(0.0);
    let due = (*owed / PHYSICS_DT).floor();
    if due > STEPS_PER_FRAME as f64 {
        *owed = 0.0;
        return STEPS_PER_FRAME;
    }
    *owed -= due * PHYSICS_DT;
    due as usize
}

/// Seconds between two kept states.
pub fn interval() -> f64 {
    KEEP_EVERY as f64 * PHYSICS_DT
}

/// A flight that has ended.
#[derive(Debug, Clone, PartialEq)]
pub struct Flown {
    /// The values that were really thrown.
    pub thrown: ThrowSettings,
    /// The states at release and every [`interval`] seconds after it, and
    /// as the last one the state at the end. Never empty.
    trajectory: Trajectory,
    /// What `paper-flight` says happened (D20).
    report: FlightReport,
    /// The bending of a flight of bending paper; `None` for stiff paper.
    bends: Option<Bends>,
    /// See [`Flight::release_shape`].
    release: Option<ReleaseShape>,
}

impl Flown {
    /// The record of a flight of a plane that handles as `handling` says.
    /// `trajectory` holds at least the release.
    fn new(
        thrown: ThrowSettings,
        trajectory: Trajectory,
        handling: &Handling,
        bends: Option<Bends>,
        release: Option<ReleaseShape>,
    ) -> Flown {
        let report = FlightReport::new(&trajectory, handling, &AeroParams::default())
            .expect("a flight keeps at least the state at its release");
        Flown { thrown, trajectory, report, bends, release }
    }

    /// A flight from states [`interval`] seconds apart, for tests of what
    /// reads a flight. The last state is the one at the ending.
    #[cfg(test)]
    pub fn from_states(states: Vec<RigidState>, ending: Option<Ending>, handling: &Handling) -> Flown {
        let thrown = ThrowSettings { speed: 0.0, angles: super::settings::ReleaseAngles::default() };
        let trajectory = Trajectory { sample_interval: interval(), samples: states, ending, strains: Vec::new() };
        Flown::new(thrown, trajectory, handling, None, None)
    }

    /// This flight as one of bending paper of `flex`, for tests of what
    /// shows a bent plane: each state with the shape `shapes` gives for its
    /// share of the flight, from 0 at the release to 1 at the end.
    #[cfg(test)]
    pub fn bent_by(self, flex: &Arc<FlexModel>, shapes: impl Fn(f64) -> Shape) -> Flown {
        let count = self.samples().len();
        let shapes: Vec<Shape> =
            (0..count).map(|index| shapes(index as f64 / count.saturating_sub(1).max(1) as f64)).collect();
        let turns = shapes.iter().map(|shape| largest_turn(flex, shape)).collect();
        Flown { bends: Some(Bends { flex: Arc::clone(flex), shapes, turns }), ..self }
    }

    /// This flight as one that left the hand in the shape `release`, for
    /// tests of what the card says of it.
    #[cfg(test)]
    pub fn released(self, release: ReleaseShape) -> Flown {
        Flown { release: Some(release), ..self }
    }

    /// How the paper of this flight behaved.
    pub fn paper(&self) -> Paper {
        match self.bends {
            Some(_) => Paper::Bending,
            None => Paper::Stiff,
        }
    }

    /// The largest turn of a part against its fold line over the flight.
    /// `None` for stiff paper.
    pub fn most_bent(&self) -> Option<Angle> {
        self.bends.as_ref().map(|bends| most(&bends.turns))
    }

    /// See [`Flight::release_shape`].
    pub fn release_shape(&self) -> Option<ReleaseShape> {
        self.release
    }

    /// The same up to `time` seconds after release.
    pub fn bent_until(&self, time: f64) -> Option<Angle> {
        let before = self.states().take_while(|(at, _)| *at <= time).count().max(1);
        self.bends.as_ref().map(|bends| most(&bends.turns[..before.min(bends.turns.len())]))
    }

    /// The plane as bent `time` seconds after release, in the frame of its
    /// geometry: at the kept state at or before that time, 5 ms apart at
    /// most. `None` for stiff paper.
    pub fn bent_at(&self, time: f64) -> Option<PlaneGeometry> {
        let bends = self.bends.as_ref()?;
        let at = self.states().take_while(|(at, _)| *at <= time).count().max(1) - 1;
        bends.shapes.get(at.min(bends.shapes.len() - 1)).map(|shape| bends.flex.bent(shape))
    }

    /// This flight with another report on it, for tests of what shows a
    /// report: every class, event and tip can be put on screen then, also
    /// those no plane of the gallery flies today.
    #[cfg(test)]
    pub fn reported(self, report: FlightReport) -> Flown {
        Flown { report, ..self }
    }

    /// What the flight model recorded of the flight.
    #[cfg(test)]
    pub fn trajectory(&self) -> &Trajectory {
        &self.trajectory
    }

    /// What happened in the flight: class, events, numbers and tip.
    pub fn report(&self) -> &FlightReport {
        &self.report
    }

    /// How the flight model ended the flight. `None` for a flight that was
    /// still in the air after [`CUT_OFF`] seconds.
    pub fn ending(&self) -> Option<Ending> {
        self.trajectory.ending
    }

    /// Whether the plane folded up as it left the hand: at the first check
    /// that can end a flight, once the load lasted `paper_flight::FOLD_TIME`
    /// from the release. Such a plane never flew, so its distance and time
    /// say nothing.
    pub fn ended_in_the_hand(&self) -> bool {
        matches!(self.ending(), Some(Ending::FoldedUp(fold)) if fold.time <= paper_flight::FOLD_TIME + PHYSICS_DT / 2.0)
    }

    /// Seconds from release to the end.
    pub fn duration(&self) -> f64 {
        self.report.numbers.time_aloft
    }

    fn samples(&self) -> &[RigidState] {
        &self.trajectory.samples
    }

    /// When sample `index` was taken, in seconds since release.
    fn time_of(&self, index: usize) -> f64 {
        if index + 1 >= self.samples().len() { self.duration() } else { index as f64 * interval() }
    }

    /// The kept states and the last one, each with its time.
    pub fn states(&self) -> impl Iterator<Item = (f64, &RigidState)> {
        self.samples().iter().enumerate().map(|(index, state)| (self.time_of(index), state))
    }

    /// The state at the end of the flight.
    pub fn last(&self) -> &RigidState {
        &self.samples()[self.samples().len() - 1]
    }

    /// The plane `time` seconds after release, between the kept states.
    pub fn state_at(&self, time: f64) -> RigidState {
        let time = time.clamp(0.0, self.duration());
        let samples = self.samples();
        let index = ((time / interval()).floor() as usize).min(samples.len().saturating_sub(2));
        let (from, from_time) = (&samples[index], index as f64 * interval());
        let Some(to) = samples.get(index + 1) else { return *from };
        let span = self.time_of(index + 1) - from_time;
        let along = if span > 0.0 { ((time - from_time) / span).clamp(0.0, 1.0) } else { 1.0 };
        if along >= 1.0 {
            // Exactly the later state, not one rounded by the interpolation.
            return *to;
        }
        RigidState {
            position: from.position.lerp(to.position, along),
            velocity: from.velocity.lerp(to.velocity, along),
            orientation: from.orientation.slerp(to.orientation, along),
            angular_velocity: from.angular_velocity.lerp(to.angular_velocity, along),
        }
    }

    /// What the flight panel reads `time` seconds after release. At the end
    /// of the flight these are the numbers of the flight report, so the
    /// panel, the replay and the result card state one distance: the one
    /// the flight model measured, to the point of first contact. Before the
    /// end the distance is that of the centre of mass.
    pub fn reading_at(&self, time: f64) -> Reading {
        if time < self.duration() {
            return Reading::of(&self.state_at(time), time.max(0.0));
        }
        let numbers = &self.report.numbers;
        Reading {
            distance: numbers.distance,
            time: numbers.time_aloft,
            speed: numbers.end.speed,
            angle_of_attack: numbers.end.angle_of_attack,
        }
    }

    /// The path of the centre of mass, with at most `points` points.
    pub fn path(&self, points: usize) -> Path {
        Path::through(self.samples().iter().map(|state| state.position), self.samples().len(), points)
    }

    /// The path up to `time` seconds after release. It ends where the plane
    /// was then.
    pub fn path_until(&self, time: f64, points: usize) -> Path {
        let before = self.states().take_while(|(at, _)| *at < time).count();
        let positions = self.samples()[..before].iter().map(|state| state.position);
        Path::through(positions.chain([self.state_at(time).position]), before + 1, points)
    }
}

/// The path of a flight through the hall: what the trail, the flight record
/// and the lines of earlier throws are drawn from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Path(Vec<DVec3>);

impl Path {
    /// Every so many-th of `count` positions that at most `points` remain,
    /// and always the last.
    pub fn through(positions: impl Iterator<Item = DVec3>, count: usize, points: usize) -> Path {
        let every = count.div_ceil(points.max(2)).max(1);
        let last = count.saturating_sub(1);
        Path(
            positions
                .enumerate()
                .filter(|(index, _)| index % every == 0 || *index == last)
                .map(|(_, position)| position)
                .collect(),
        )
    }

    pub fn points(&self) -> &[DVec3] {
        &self.0
    }
}

/// What the flight panel shows of one moment of a flight (D18 "Flying").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// Along the hall from the throw line, metres.
    pub distance: f64,
    /// Seconds since release.
    pub time: f64,
    /// Metres per second.
    pub speed: f64,
    /// The angle at which the air meets the wing.
    pub angle_of_attack: Angle,
}

impl Reading {
    pub fn of(state: &RigidState, time: f64) -> Reading {
        Reading {
            distance: state.position.x,
            time,
            speed: state.velocity.length(),
            angle_of_attack: angle_of_attack(state),
        }
    }
}

/// The angle of attack: how far below the nose the plane moves, seen from
/// the plane. Zero for a plane that stands still. `paper-flight` works it
/// out the same way for its report and does not offer the function.
pub fn angle_of_attack(state: &RigidState) -> Angle {
    let through_air = state.orientation.inverse() * state.velocity;
    if through_air.length_squared() < 1e-12 {
        return Angle::ZERO;
    }
    Angle::from_radians((-through_air.y).atan2(through_air.x))
}

/// Where the renderer draws a plane whose flight state is `state`: the
/// state places the centre of mass, the renderer the plane frame of the
/// geometry.
pub fn pose(state: &RigidState, model: &FlightModel) -> Pose {
    Pose { rotation: state.orientation, translation: state.to_world(-model.center_of_mass()) }
}

#[cfg(test)]
mod tests {
    use paper_flight::{FlightClass, Obstacle};
    use paper_fold::Paper as Sheet;
    use paper_fold::fixtures::dart;

    use super::*;
    use crate::throw_stage::settings::ReleaseAngles;

    fn airframe() -> Airframe {
        Airframe::new(&Arc::new(dart()), &Environment::default()).expect("the dart flies")
    }

    /// The dart of paper far too soft to keep its shape.
    fn soft_dart() -> Airframe {
        let airframe = airframe();
        let soft = StiffnessParams {
            modulus_machine: 1e4,
            modulus_cross: 1e4,
            crease_stiffness: 1e-7,
            ..StiffnessParams::default()
        };
        let structure = Structure::new(&dart(), &airframe.model, soft).expect("numbers in their ranges");
        Airframe { stiffness: Stiffness::Known(Some(Arc::new(structure))), ..airframe }
    }

    fn throw(speed: f64, elevation: f64, heading: f64) -> ThrowSettings {
        let angles = ReleaseAngles {
            elevation: Angle::from_degrees(elevation),
            heading: Angle::from_degrees(heading),
            ..ReleaseAngles::default()
        };
        ThrowSettings { speed, angles }
    }

    fn fly_with(airframe: &mut Airframe, thrown: ThrowSettings) -> Flown {
        let mut flight =
            Flight::start(airframe, thrown, Environment::default(), Paper::Stiff).expect("a throw inside the hall");
        loop {
            if let Some(end) = flight.advance(1.0 / 60.0, Pace::RealTime) {
                return flight.flown(end);
            }
        }
    }

    fn fly(thrown: ThrowSettings) -> Flown {
        fly_with(&mut airframe(), thrown)
    }

    fn landing(flown: &Flown) -> paper_flight::Landing {
        flown.ending().and_then(|ending| ending.landing()).unwrap_or_else(|| panic!("it lands: {:?}", flown.ending()))
    }

    /// A stiff flight is the watched flight of `paper-flight` (D68): its
    /// plane is where the rigid plane of `Simulation::new` is, bit for bit,
    /// at every kept state, and its report is the one `paper-flight` writes
    /// on the whole watched flight.
    #[test]
    fn a_stiff_flight_flies_as_the_rigid_plane_bit_for_bit_and_has_its_report() {
        let mut airframe = airframe();
        let thrown = throw(9.0, 10.0, 0.0);
        let flown = fly_with(&mut airframe, thrown);
        assert_eq!(flown.release_shape(), Some(ReleaseShape::Balanced), "the bending is watched");
        let (environment, params) = (Environment::default(), AeroParams::default());
        // The whole flight of `simulation`, with the states a flight keeps.
        let whole = |mut simulation: Simulation| {
            let mut samples = vec![*simulation.state()];
            let ending = (1..)
                .find_map(|step: usize| {
                    let ending = simulation.advance();
                    if ending.is_none() && step.is_multiple_of(KEEP_EVERY) {
                        samples.push(*simulation.state());
                    }
                    ending
                })
                .expect("it ends");
            samples.push(*simulation.state());
            Trajectory {
                sample_interval: interval(),
                samples,
                ending: Some(ending),
                strains: simulation.strains().to_vec(),
            }
        };
        let rigid = whole(Simulation::new(airframe.model().clone(), thrown.params(), environment, params).expect("in"));
        assert_eq!(flown.trajectory().samples, rigid.samples, "every kept state, bit for bit");
        assert_eq!(flown.ending(), rigid.ending, "the same landing");

        let flex = airframe.bending_model().expect("the dart bends");
        let whole = whole(Simulation::stiff_watched(flex, thrown.params(), environment, params).expect("inside"));
        let report = FlightReport::new(&whole, airframe.handling(), &params).expect("it has samples");
        assert_eq!(flown.report().class, report.class);
        assert_eq!(flown.report().tip, report.tip);
        assert_eq!(flown.report().events, report.events, "the kept states tell the same story as all of them");
        assert_eq!(flown.report().numbers.distance, report.numbers.distance);
        assert_eq!(flown.duration(), report.numbers.time_aloft);
    }

    /// Stiff paper folds up by the rule of the bending model (D68): soft
    /// paper in a hard throw, while copy paper holds in a toss.
    #[test]
    fn paper_that_folds_up_ends_the_flight_in_the_air_and_the_report_says_so() {
        let flown = fly_with(&mut soft_dart(), throw(20.0, 10.0, 0.0));
        assert_eq!(flown.paper(), Paper::Stiff);
        assert!(matches!(flown.ending(), Some(Ending::FoldedUp(_))), "soft paper folds in a hard throw");
        assert!(flown.last().position.y > 1.0, "in the air: {}", flown.last().position);
        assert!(matches!(flown.report().class, FlightClass::FoldedUp { .. }), "{:?}", flown.report().class);
        assert!(flown.duration() >= paper_flight::FOLD_TIME, "paper needs time to fold: {} s", flown.duration());

        let toss = fly(throw(5.0, 10.0, 0.0));
        assert_eq!(landing(&toss).obstacle, Obstacle::Floor, "copy paper holds in a toss");
    }

    #[test]
    fn the_stiffness_is_worked_out_once_and_at_the_latest_for_the_first_flight() {
        let mut airframe = airframe();
        assert!(!airframe.is_stiffened(), "opening the step does not wait for it");
        Flight::start(&mut airframe, throw(5.0, 10.0, 0.0), Environment::default(), Paper::Stiff)
            .expect("inside the hall");
        assert!(airframe.is_stiffened());
        let known = airframe.structure().expect("the dart's stiffness can be worked out");
        airframe.stiffen();
        assert!(Arc::ptr_eq(&known, &airframe.structure().expect("still known")), "and not again");
    }

    /// The store of airframes: a plane is its shaped geometry, it is worked
    /// out in three pieces and never again, and the store has an end. The
    /// third, the bending model, runs on a thread of its own.
    #[test]
    fn each_plane_has_one_airframe_that_is_worked_out_in_three_pieces_and_once() {
        use crate::plane::{Origin, Plane};
        let ready = |origin: Origin| Plane::new(origin).flight_ready().expect("the plane flies").clone();
        let dart_of_the_gallery = Origin::Preset(paper_fold::Preset::ClassicDart);
        // The same plane folded twice: two geometries that are equal.
        let (one, other) = (ready(dart_of_the_gallery), ready(dart_of_the_gallery));
        assert!(!Arc::ptr_eq(one.geometry(), other.geometry()));
        let air = Environment::default();
        let mut airframes = Airframes::default();
        let before = builds();
        let built = || {
            let now = builds();
            (now.models - before.models, now.stiffnesses - before.stiffnesses, now.bendings - before.bendings)
        };

        assert_eq!(airframes.missing(&one), Some(Missing::Model));
        airframes.prepare(&one, &air);
        assert_eq!((airframes.missing(&other), built()), (Some(Missing::Stiffness), (1, 0, 0)), "one piece a call");
        airframes.prepare(&other, &air);
        assert_eq!((airframes.missing(&one), built()), (Some(Missing::Bending), (1, 1, 0)));
        airframes.prepare(&one, &air);
        assert_eq!((airframes.missing(&one), built()), (None, (1, 1, 1)), "the bending model is under way");
        airframes.prepare(&one, &air);
        let opened = airframes.open(&other, &air).expect("the dart flies");
        assert!(opened.is_stiffened() && Arc::ptr_eq(opened.geometry(), one.geometry()));
        assert_eq!(built(), (1, 1, 1), "nothing is worked out twice");

        // A plane nobody prepared: opening works out the model alone, and
        // the visit hands back the airframe it stiffened.
        let sheet = ready(Origin::BlankSheet);
        let mut opened = airframes.open(&sheet, &air).expect("a sheet flies");
        assert_eq!((airframes.missing(&sheet), built()), (Some(Missing::Stiffness), (2, 1, 1)));
        opened.stiffen();
        opened.start_bending();
        airframes.keep(&opened);
        assert_eq!((airframes.missing(&sheet), built()), (None, (2, 2, 2)));

        // More planes than are kept: the one used longest ago goes.
        airframes.open(&one, &air).expect("the dart flies");
        for extra in 1..KEPT_PLANES {
            let grammage = paper_geom::Grammage::try_from_gsm(80.0 + extra as f64).expect("a paper weight");
            let heavier = PlaneGeometry::new(Sheet { grammage, ..*dart().paper() }, dart().panels().to_vec());
            airframes.keep(&Airframe::new(&Arc::new(heavier), &air).expect("it flies"));
        }
        assert_eq!(airframes.kept.len(), KEPT_PLANES);
        assert_eq!(airframes.missing(&sheet), Some(Missing::Model), "the sheet was used before the dart");
        assert_eq!(airframes.missing(&one), None, "the dart is the oldest that stays");
    }

    #[test]
    fn a_sheet_without_folds_is_flat_and_a_folded_plane_is_not() {
        use crate::plane::{Origin, Plane};
        let shaped = |origin: Origin| Arc::clone(Plane::new(origin).flight_ready().expect("it flies").geometry());
        assert!(is_flat_sheet(&shaped(Origin::BlankSheet)));
        for origin in Origin::all().filter(|origin| *origin != Origin::BlankSheet) {
            assert!(!is_flat_sheet(&shaped(origin)), "{}", origin.id());
        }
    }

    #[test]
    fn a_frame_runs_the_steps_its_time_asks_for_and_never_more_than_the_budget() {
        let mut owed = 0.0;
        let sixty: usize = (0..600).map(|_| steps_due(&mut owed, 1.0 / 60.0)).sum();
        let ten_seconds = (10.0 / PHYSICS_DT) as usize;
        assert!(sixty.abs_diff(ten_seconds) <= 1, "ten seconds of frames fly ten seconds: {sixty} steps");
        let mut owed = 0.0;
        assert_eq!(steps_due(&mut owed, 0.1), STEPS_PER_FRAME, "a slow frame gets the budget");
        assert_eq!(owed, 0.0, "and what it missed is dropped, not caught up later");
        assert_eq!(steps_due(&mut owed, 0.0), 0);
        assert_eq!(steps_due(&mut owed, -1.0), 0);
        assert_eq!(steps_due(&mut owed, STEPS_PER_FRAME as f64 * PHYSICS_DT / 2.0), STEPS_PER_FRAME / 2);
    }

    #[test]
    fn the_release_is_shown_slowly_and_the_rest_in_real_time() {
        assert_eq!(release_pace(0.0), RELEASE_PACE);
        assert_eq!(release_pace(SLOW_UNTIL), RELEASE_PACE);
        assert_eq!(release_pace(REAL_FROM), 1.0);
        assert_eq!(release_pace(30.0), 1.0);
        let paces: Vec<f64> = (0..=40).map(|step| release_pace(f64::from(step) * 0.01)).collect();
        assert!(paces.windows(2).all(|pair| pair[1] >= pair[0]), "the pace only rises: {paces:?}");
        assert!(paces.windows(2).all(|pair| pair[1] - pair[0] < 0.06), "and without a jump");

        // The same flight, however it is shown.
        let dt = 1.0 / 60.0;
        let mut flight = Flight::start(&mut airframe(), throw(9.0, 10.0, 0.0), Environment::default(), Paper::Stiff)
            .expect("inside");
        flight.advance(dt, Pace::RealTime);
        assert!((flight.time() - dt * RELEASE_PACE).abs() <= PHYSICS_DT, "the first frame flies {} s", flight.time());
        let mut frames = 1;
        while flight.time() < REAL_FROM {
            flight.advance(dt, Pace::RealTime);
            frames += 1;
        }
        let shown = f64::from(frames) * dt;
        assert!(shown > 1.5 * REAL_FROM && shown < 3.0 * REAL_FROM, "the release takes {shown} s to watch");
        let before = flight.time();
        flight.advance(dt, Pace::RealTime);
        assert!((flight.time() - before - dt).abs() <= PHYSICS_DT, "then a frame flies its own time");
    }

    #[test]
    fn a_slow_device_sees_slow_motion_and_the_same_flight() {
        let thrown = throw(9.0, 10.0, 0.0);
        let smooth = fly(thrown);
        // Ten frames a second: after the release every frame gets the budget.
        let mut flight =
            Flight::start(&mut airframe(), thrown, Environment::default(), Paper::Stiff).expect("inside the hall");
        let mut frames = 0;
        let end = loop {
            frames += 1;
            let before = flight.time();
            if let Some(end) = flight.advance(0.1, Pace::RealTime) {
                break end;
            }
            let flown = flight.time() - before;
            assert!(flown <= STEPS_PER_FRAME as f64 * PHYSICS_DT + 1e-9, "a frame flies {flown} s");
        };
        let slow = flight.flown(end);
        assert_eq!(slow.ending(), smooth.ending(), "the flight does not depend on the frame rate");
        assert_eq!(slow.report(), smooth.report(), "nor does what is said about it");
        assert!(frames as f64 * 0.1 > 2.0 * slow.duration(), "it takes longer than the flight: slow motion");
    }

    #[test]
    fn a_flight_keeps_its_states_and_can_be_read_at_any_time() {
        let flown = fly(throw(9.0, 10.0, 0.0));
        let landing = landing(&flown);
        assert_eq!(flown.duration(), landing.time);
        assert!(landing.distance > 2.0 && landing.distance < 60.0, "{landing:?}");
        let release = flown.state_at(0.0);
        assert_eq!(release.position, DVec3::new(0.0, 1.8, 0.0));
        assert_eq!(flown.state_at(-5.0), release);
        assert_eq!(flown.state_at(1e9), *flown.last());
        let times: Vec<f64> = flown.states().map(|(time, _)| time).collect();
        assert!(times.windows(2).all(|pair| pair[1] > pair[0] - 1e-12), "the states are in order");
        assert_eq!(times.last(), Some(&flown.duration()));
        // Between two kept states the plane lies between them.
        let middle = flown.state_at(1.5 * interval());
        let (before, after) = (flown.state_at(interval()), flown.state_at(2.0 * interval()));
        assert!((middle.position - (before.position + after.position) / 2.0).length() < 1e-9);
        let path = flown.path(50);
        assert!(path.points().len() <= 51 && path.points().len() > 10, "{}", path.points().len());
        assert_eq!(path.points().last(), Some(&flown.last().position), "the path ends where the flight did");
        let half = flown.path_until(flown.duration() / 2.0, 50);
        assert_eq!(half.points().first(), Some(&release.position));
        assert_eq!(half.points().last(), Some(&flown.state_at(flown.duration() / 2.0).position));
        assert_eq!(flown.path_until(0.0, 50).points(), [release.position]);
    }

    /// The panel, the replay and the card state one distance at the end:
    /// the one of the flight report, to the point of first contact.
    #[test]
    fn the_reading_at_the_end_is_the_report_s() {
        let flown = fly(throw(9.0, 10.0, 0.0));
        let numbers = flown.report().numbers;
        let end = flown.reading_at(flown.duration());
        assert_eq!((end.distance, end.time, end.speed), (numbers.distance, numbers.time_aloft, numbers.end.speed));
        assert_eq!(end.distance, landing(&flown).distance, "the distance the flight model measured");
        assert_eq!(flown.reading_at(1e9), end);
        let before = flown.reading_at(flown.duration() - 0.2);
        assert_eq!(before, Reading::of(&flown.state_at(flown.duration() - 0.2), flown.duration() - 0.2));
        assert!((before.distance - end.distance).abs() < 3.0, "{before:?} {end:?}");
    }

    #[test]
    fn skipping_computes_the_same_flight_in_fewer_frames() {
        let thrown = throw(9.0, 10.0, 0.0);
        let watched = fly(thrown);
        let mut flight =
            Flight::start(&mut airframe(), thrown, Environment::default(), Paper::Stiff).expect("inside the hall");
        let mut frames = 0;
        let end = loop {
            frames += 1;
            if let Some(end) = flight.advance(1.0 / 60.0, Pace::Fast) {
                break end;
            }
        };
        assert_eq!(flight.flown(end), watched);
        assert!(frames <= (watched.duration() / (FAST_STEPS_PER_FRAME as f64 * PHYSICS_DT)).ceil() as usize + 1);
    }

    #[test]
    fn a_flight_that_does_not_land_is_cut_off() {
        let floating = Environment { gravity: 0.0, air_density: 0.0, ..Environment::default() };
        let mut flight =
            Flight::start(&mut airframe(), throw(0.0, 0.0, 0.0), floating, Paper::Stiff).expect("inside the hall");
        let mut frames = 0;
        let end = loop {
            frames += 1;
            if let Some(end) = flight.advance(1.0 / 60.0, Pace::Fast) {
                break end;
            }
        };
        assert_eq!(end, End::CutOff);
        assert!((flight.time() - CUT_OFF).abs() < 1e-6, "{}", flight.time());
        assert_eq!(frames, (CUT_OFF / PHYSICS_DT) as usize / FAST_STEPS_PER_FRAME, "no frame ran more than its budget");
        assert_eq!(flight.run(10), (0, Some(End::CutOff)), "and it stays cut off");
        let flown = flight.flown(end);
        assert_eq!(flown.ending(), None);
        assert!((flown.duration() - CUT_OFF).abs() < 1e-6, "{}", flown.duration());
        assert_eq!(flown.duration(), flown.states().last().map(|(time, _)| time).unwrap_or_default());
    }

    #[test]
    fn a_throw_to_the_side_flies_the_same_flight_turned() {
        let straight = fly(throw(9.0, 10.0, 0.0));
        let right = fly(throw(9.0, 10.0, 20.0));
        let (ahead, aside) = (landing(&straight), landing(&right));
        assert!(aside.point.z > 1.0, "a throw to the right lands on the right: {}", aside.point);
        assert!(aside.distance < ahead.distance, "and less far down the hall");
        assert!((aside.point.length() - ahead.point.length()).abs() < 1e-6, "as far from the thrower");
        assert_eq!(aside.distance, aside.point.x);
        let attack = |flown: &Flown| angle_of_attack(&flown.state_at(0.3)).radians();
        assert!((attack(&right) - attack(&straight)).abs() < 1e-6);
        // What the card can say about it: flown over the floor, and along the hall.
        let numbers = right.report().numbers;
        assert!(numbers.flown > numbers.distance + 0.2, "{numbers:?}");
    }

    #[test]
    fn the_readings_of_a_release_are_the_throw() {
        let thrown = throw(12.0, 30.0, 0.0);
        let flight =
            Flight::start(&mut airframe(), thrown, Environment::default(), Paper::Stiff).expect("inside the hall");
        let reading = Reading::of(&flight.state(), flight.time());
        assert_eq!((reading.distance, reading.time), (0.0, 0.0));
        assert!((reading.speed - 12.0).abs() < 1e-9);
        assert!((reading.angle_of_attack.degrees() - thrown.angles.tilt.degrees()).abs() < 1e-9);
        assert_eq!(flight.state(), thrown.params().release(), "the release of the flight crate, without a flight");
        assert_eq!(angle_of_attack(&RigidState { velocity: DVec3::ZERO, ..flight.state() }), Angle::ZERO);
    }

    #[test]
    fn the_pose_puts_the_centre_of_mass_where_the_flight_has_it() {
        let mut airframe = airframe();
        let flight =
            Flight::start(&mut airframe, throw(9.0, 10.0, 15.0), Environment::default(), Paper::Stiff).expect("inside");
        let state = flight.state();
        let pose = pose(&state, airframe.model());
        assert!((pose.transform_point(airframe.model().center_of_mass()) - state.position).length() < 1e-12);
    }

    #[test]
    fn a_throw_the_flight_model_refuses_gives_its_error() {
        let low = Environment { hall: paper_flight::Hall { height: 1.0, ..Default::default() }, ..Default::default() };
        let refused = Flight::start(&mut airframe(), throw(9.0, 10.0, 0.0), low, Paper::Stiff).map(|_| ());
        assert!(matches!(refused, Err(SimulationError::StartsOutsideHall { .. })), "{refused:?}");
        let too_fast =
            Flight::start(&mut airframe(), throw(500.0, 10.0, 0.0), Environment::default(), Paper::Stiff).map(|_| ());
        assert!(matches!(too_fast, Err(SimulationError::OutOfRange { .. })), "{too_fast:?}");
    }

    /// Prints what the budget costs. Not a check: the machine that runs the
    /// tests may be busy.
    #[test]
    fn the_step_budget_is_measured() {
        let mut flight = Flight::start(&mut airframe(), throw(6.0, 40.0, 0.0), Environment::default(), Paper::Stiff)
            .expect("inside");
        let start = std::time::Instant::now();
        let (ran, _) = flight.run(2000);
        let each = start.elapsed().as_secs_f64() / ran.max(1) as f64;
        println!(
            "one step: {:.1} µs; a frame in real time: {:.2} ms; a fast frame: {:.1} ms",
            each * 1e6,
            each * STEPS_PER_FRAME as f64 * 1e3,
            each * FAST_STEPS_PER_FRAME as f64 * 1e3
        );
    }
}
