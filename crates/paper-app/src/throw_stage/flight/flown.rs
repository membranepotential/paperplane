//! A flight that has ended ([`Flown`]): its states every few milliseconds,
//! its [`Path`], the report of `paper-flight` on it (D20), and what the
//! flight panel reads of one moment ([`Reading`]).

use paper_flight::flex::ReleaseShape;
use paper_flight::{AeroParams, Ending, FlightModel, FlightReport, Handling, PHYSICS_DT, RigidState, Trajectory};
use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DVec3};
use paper_render::Pose;

use super::in_flight::{Bends, interval, most};
use crate::throw_stage::settings::{Paper, ThrowSettings};
#[cfg(test)]
use {
    super::bending::largest_turn,
    crate::throw_stage::settings::ReleaseAngles,
    paper_flight::flex::{FlexModel, Shape},
    std::sync::Arc,
};

/// A flight that has ended.
#[derive(Debug, Clone, PartialEq)]
pub struct Flown {
    /// The values that were really thrown.
    pub thrown: ThrowSettings,
    /// The states at release and every [`interval`] seconds after it, and
    /// as the last one the state at the end. Never empty.
    pub(super) trajectory: Trajectory,
    /// What `paper-flight` says happened (D20).
    pub(super) report: FlightReport,
    /// The bending of a flight of bending paper; `None` for stiff paper.
    pub(super) bends: Option<Bends>,
    /// See [`Flight::release_shape`].
    pub(super) release: Option<ReleaseShape>,
}

impl Flown {
    /// The record of a flight of a plane that handles as `handling` says.
    /// `trajectory` holds at least the release.
    pub(super) fn new(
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
        let thrown = ThrowSettings { speed: 0.0, angles: ReleaseAngles::default() };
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

    pub(super) fn samples(&self) -> &[RigidState] {
        &self.trajectory.samples
    }

    /// When sample `index` was taken, in seconds since release.
    pub(super) fn time_of(&self, index: usize) -> f64 {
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
