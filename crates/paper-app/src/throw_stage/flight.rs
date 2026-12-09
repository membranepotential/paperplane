//! A flight: the simulation of `paper-flight` advanced a few steps per
//! frame, and what it leaves behind.
//!
//! - [`Flight`] is a flight in progress. [`Flight::advance`] runs as many
//!   physics steps as the frame's time asks for, up to a fixed number, so a
//!   slow device shows the flight in slow motion and never waits for it.
//! - [`Flown`] is a flight that has ended: its states every few
//!   milliseconds, for the trail, the flight record and the replay.

use std::sync::Arc;

use paper_flight::structure::{StiffnessParams, Structure, Verdict};
use paper_flight::{
    AeroParams, Environment, FlightModel, Landing, ModelError, PHYSICS_DT, RigidState, Simulation, SimulationError,
};
use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DVec3};
use paper_render::Pose;

use super::settings::ThrowSettings;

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
/// The most steps a frame runs when the flight is not shown as it happens:
/// when the player skips to the end, and in "Throw it 20 times". 0.2 s of
/// flight, 4 to 18 ms by the same measurement (60 ms with the slower
/// model): the window then draws fewer frames, and still answers.
pub const FAST_STEPS_PER_FRAME: usize = 400;
/// Every this many steps a state is kept: every 5 ms, 200 a second. Enough
/// for a replay in slow motion, and a flight of [`CUT_OFF`] seconds stays
/// below a megabyte.
pub const KEEP_EVERY: usize = 10;
/// Seconds after which a flight that has not landed is stopped. The longest
/// flight of a paper plane indoors lasted 31.2 s (research note 08).
pub const CUT_OFF: f64 = 40.0;

/// Every this many steps a flight asks whether the plane still holds its
/// shape: ten times a second. The answer costs about as much as one step.
pub const CHECK_SHAPE_EVERY: usize = 200;

/// A plane as a flight needs it: how it flies, and how stiff it is.
#[derive(Debug, Clone)]
pub struct Airframe {
    model: FlightModel,
    /// `None` for a plane whose stiffness cannot be worked out: it flies as
    /// a rigid one. Shared, because every flight of the plane reads it.
    structure: Option<Arc<Structure>>,
}

impl Airframe {
    pub fn new(plane: &PlaneGeometry) -> Result<Airframe, ModelError> {
        let model = FlightModel::new(plane)?;
        let structure = Structure::new(plane, &model, StiffnessParams::default()).ok().map(Arc::new);
        Ok(Airframe { model, structure })
    }

    pub fn model(&self) -> &FlightModel {
        &self.model
    }
}

/// Whether the wings fold up under the air load of this moment (D17, step
/// 1). Only a certain fold counts: on "undecided" the flight goes on. The
/// one place that asks the stiffness check.
fn folds_up(structure: &Structure, simulation: &Simulation) -> bool {
    matches!(structure.check_flight(simulation), Ok(Verdict::FoldsUp { .. }))
}

/// How fast a flight in progress is computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// As fast as time passes.
    RealTime,
    /// As fast as the frame's budget allows: the player skipped to the end.
    Fast,
}

/// How a flight ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
    /// The plane touched the floor, a wall or the ceiling.
    Touched(Landing),
    /// Still in the air after [`CUT_OFF`] seconds.
    CutOff,
    /// The wings folded in the air. The flight model is of a rigid plane,
    /// so the flight ends where they did.
    FoldedUp,
}

/// A flight in progress.
#[derive(Debug, Clone)]
pub struct Flight {
    simulation: Simulation,
    structure: Option<Arc<Structure>>,
    thrown: ThrowSettings,
    /// The states kept so far: at release and after every [`KEEP_EVERY`] steps.
    kept: Vec<RigidState>,
    steps: usize,
    /// Time that has passed and is not simulated yet, below one step.
    owed: f64,
}

impl Flight {
    /// The flight at the moment of release.
    pub fn start(
        airframe: &Airframe,
        thrown: ThrowSettings,
        environment: Environment,
    ) -> Result<Flight, SimulationError> {
        let model = airframe.model.clone();
        let simulation = Simulation::new(model, thrown.params(), environment, AeroParams::default())?;
        let kept = vec![*simulation.state()];
        Ok(Flight { simulation, structure: airframe.structure.clone(), thrown, kept, steps: 0, owed: 0.0 })
    }

    pub fn thrown(&self) -> ThrowSettings {
        self.thrown
    }

    /// Seconds since release.
    pub fn time(&self) -> f64 {
        self.simulation.time()
    }

    /// The plane now, in the hall.
    pub fn state(&self) -> RigidState {
        *self.simulation.state()
    }

    /// The states kept so far, [`interval`] seconds apart.
    pub fn kept(&self) -> &[RigidState] {
        &self.kept
    }

    /// Lets `dt` seconds pass. Returns how the flight ended, once it has.
    pub fn advance(&mut self, dt: f64, pace: Pace) -> Option<End> {
        let steps = match pace {
            Pace::RealTime => steps_due(&mut self.owed, dt),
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
            let landing = self.simulation.step();
            self.steps += 1;
            if let Some(landing) = landing {
                return (ran + 1, Some(End::Touched(landing)));
            }
            if self.steps.is_multiple_of(KEEP_EVERY) {
                self.kept.push(self.state());
            }
            let folded = self.steps.is_multiple_of(CHECK_SHAPE_EVERY)
                && self.structure.as_deref().is_some_and(|structure| folds_up(structure, &self.simulation));
            if folded {
                return (ran + 1, Some(End::FoldedUp));
            }
        }
        (steps, (self.steps >= last).then_some(End::CutOff))
    }

    /// The flight as a record, once [`Flight::advance`] has returned its end.
    pub fn flown(self, end: End) -> Flown {
        let last = self.state();
        Flown { thrown: self.thrown, states: self.kept, last, duration: self.simulation.time(), end }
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
    /// The states at release and every [`interval`] seconds after it.
    states: Vec<RigidState>,
    /// The state at the end, `duration` seconds after release.
    last: RigidState,
    duration: f64,
    pub end: End,
}

impl Flown {
    /// A flight from states [`interval`] seconds apart, for tests of what
    /// reads a flight. `last` is the state at `duration`.
    #[cfg(test)]
    pub fn from_states(states: Vec<RigidState>, end: End) -> Flown {
        let thrown = ThrowSettings { speed: 0.0, angles: super::settings::ReleaseAngles::default() };
        let last = *states.last().expect("a flight has a release");
        let duration = (states.len() - 1) as f64 * interval();
        Flown { thrown, states, last, duration, end }
    }

    /// Seconds from release to the end.
    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// The kept states and the last one, each with its time.
    pub fn states(&self) -> impl Iterator<Item = (f64, &RigidState)> {
        let kept = self.states.iter().enumerate().map(|(index, state)| (index as f64 * interval(), state));
        kept.chain([(self.duration, &self.last)])
    }

    /// The state at the end of the flight.
    pub fn last(&self) -> &RigidState {
        &self.last
    }

    /// The plane `time` seconds after release, between the kept states.
    pub fn state_at(&self, time: f64) -> RigidState {
        let time = time.clamp(0.0, self.duration);
        let index = ((time / interval()).floor() as usize).min(self.states.len() - 1);
        let (from, from_time) = (&self.states[index], index as f64 * interval());
        let (to, to_time) = match self.states.get(index + 1) {
            Some(next) => (next, from_time + interval()),
            None => (&self.last, self.duration),
        };
        let span = to_time - from_time;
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

    /// The path of the centre of mass, with at most `points` points.
    pub fn path(&self, points: usize) -> Path {
        Path::through(self.states().map(|(_, state)| state.position), self.states.len() + 1, points)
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
/// the plane. Zero for a plane that stands still.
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
    use paper_fold::fixtures::dart;

    use super::*;
    use crate::throw_stage::settings::ReleaseAngles;

    fn model() -> Airframe {
        Airframe::new(&dart()).expect("the dart flies")
    }

    /// The dart of paper far too soft to keep its shape.
    fn soft_dart() -> Airframe {
        let model = FlightModel::new(&dart()).expect("the dart flies");
        let soft = StiffnessParams {
            modulus_machine: 1e4,
            modulus_cross: 1e4,
            crease_stiffness: 1e-7,
            ..StiffnessParams::default()
        };
        let structure = Structure::new(&dart(), &model, soft).expect("numbers in their ranges");
        Airframe { model, structure: Some(Arc::new(structure)) }
    }

    #[test]
    fn wings_that_fold_up_end_the_flight_at_the_next_check_of_the_shape() {
        let mut flight = Flight::start(&soft_dart(), throw(20.0, 10.0, 0.0), Environment::default()).expect("inside");
        let (ran, end) = flight.run(10 * CHECK_SHAPE_EVERY);
        assert_eq!((ran, end), (CHECK_SHAPE_EVERY, Some(End::FoldedUp)), "soft paper folds in a hard throw");
        let flown = flight.flown(End::FoldedUp);
        assert!(flown.last().position.y > 1.0, "in the air: {}", flown.last().position);
        assert_eq!(crate::throw_stage::classify::classify(&flown), crate::throw_stage::classify::FlightClass::FoldedUp);

        let toss = fly(throw(5.0, 10.0, 0.0));
        assert!(matches!(toss.end, End::Touched(_)), "copy paper holds in a toss: {:?}", toss.end);
    }

    fn throw(speed: f64, elevation: f64, heading: f64) -> ThrowSettings {
        let angles = ReleaseAngles {
            elevation: Angle::from_degrees(elevation),
            heading: Angle::from_degrees(heading),
            ..ReleaseAngles::default()
        };
        ThrowSettings { speed, angles }
    }

    fn fly(thrown: ThrowSettings) -> Flown {
        let mut flight = Flight::start(&model(), thrown, Environment::default()).expect("a throw inside the hall");
        loop {
            if let Some(end) = flight.advance(1.0 / 60.0, Pace::RealTime) {
                return flight.flown(end);
            }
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
    fn a_slow_device_sees_slow_motion_and_the_same_flight() {
        let thrown = throw(9.0, 10.0, 0.0);
        let smooth = fly(thrown);
        // Ten frames a second: every frame gets the budget.
        let mut flight = Flight::start(&model(), thrown, Environment::default()).expect("inside the hall");
        let mut frames = 0;
        let end = loop {
            frames += 1;
            let before = flight.time();
            if let Some(end) = flight.advance(0.1, Pace::RealTime) {
                break end;
            }
            let flown = flight.time() - before;
            assert!((flown - STEPS_PER_FRAME as f64 * PHYSICS_DT).abs() < 1e-9, "a frame flies {flown} s");
        };
        let slow = flight.flown(end);
        assert_eq!(slow.end, smooth.end, "the flight does not depend on the frame rate");
        assert!(frames as f64 * 0.1 > 2.0 * slow.duration(), "it takes longer than the flight: slow motion");
    }

    #[test]
    fn a_flight_keeps_its_states_and_can_be_read_at_any_time() {
        let flown = fly(throw(9.0, 10.0, 0.0));
        let End::Touched(landing) = flown.end else { panic!("the dart lands: {:?}", flown.end) };
        assert!((flown.duration() - landing.time).abs() <= PHYSICS_DT);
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
    }

    #[test]
    fn skipping_computes_the_same_flight_in_fewer_frames() {
        let thrown = throw(9.0, 10.0, 0.0);
        let watched = fly(thrown);
        let mut flight = Flight::start(&model(), thrown, Environment::default()).expect("inside the hall");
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
        let mut flight = Flight::start(&model(), throw(0.0, 0.0, 0.0), floating).expect("inside the hall");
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
        assert_eq!(flown.duration(), flown.states().last().map(|(time, _)| time).unwrap_or_default());
    }

    #[test]
    fn a_throw_to_the_side_flies_the_same_flight_turned() {
        let straight = fly(throw(9.0, 10.0, 0.0));
        let right = fly(throw(9.0, 10.0, 20.0));
        let (End::Touched(ahead), End::Touched(aside)) = (straight.end, right.end) else { panic!("both land") };
        assert!(aside.point.z > 1.0, "a throw to the right lands on the right: {}", aside.point);
        assert!(aside.distance < ahead.distance, "and less far down the hall");
        assert!((aside.point.length() - ahead.point.length()).abs() < 1e-6, "as far from the thrower");
        assert_eq!(aside.distance, aside.point.x);
        let attack = |flown: &Flown| angle_of_attack(&flown.state_at(0.3)).radians();
        assert!((attack(&right) - attack(&straight)).abs() < 1e-6);
    }

    #[test]
    fn the_readings_of_a_release_are_the_throw() {
        let thrown = throw(12.0, 30.0, 0.0);
        let flight = Flight::start(&model(), thrown, Environment::default()).expect("inside the hall");
        let reading = Reading::of(&flight.state(), flight.time());
        assert_eq!((reading.distance, reading.time), (0.0, 0.0));
        assert!((reading.speed - 12.0).abs() < 1e-9);
        assert!((reading.angle_of_attack.degrees() - thrown.angles.tilt.degrees()).abs() < 1e-9);
        assert_eq!(angle_of_attack(&RigidState { velocity: DVec3::ZERO, ..flight.state() }), Angle::ZERO);
    }

    #[test]
    fn the_pose_puts_the_centre_of_mass_where_the_flight_has_it() {
        let model = model();
        let flight = Flight::start(&model, throw(9.0, 10.0, 15.0), Environment::default()).expect("inside the hall");
        let state = flight.state();
        let pose = pose(&state, model.model());
        assert!((pose.transform_point(model.model().center_of_mass()) - state.position).length() < 1e-12);
    }

    #[test]
    fn a_throw_the_flight_model_refuses_gives_its_error() {
        let low = Environment { hall: paper_flight::Hall { height: 1.0, ..Default::default() }, ..Default::default() };
        let refused = Flight::start(&model(), throw(9.0, 10.0, 0.0), low).map(|_| ());
        assert!(matches!(refused, Err(SimulationError::StartsOutsideHall { .. })), "{refused:?}");
        let too_fast = Flight::start(&model(), throw(500.0, 10.0, 0.0), Environment::default()).map(|_| ());
        assert!(matches!(too_fast, Err(SimulationError::OutOfRange { .. })), "{too_fast:?}");
    }

    /// Prints what the budget costs. Not a check: the machine that runs the
    /// tests may be busy.
    #[test]
    fn the_step_budget_is_measured() {
        let mut flight = Flight::start(&model(), throw(6.0, 40.0, 0.0), Environment::default()).expect("inside");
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
