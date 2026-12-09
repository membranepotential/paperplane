//! What happened in a flight (D18 "What happened"): one class per flight,
//! read from its trajectory with a few simple rules.
//!
//! `paper-flight` will classify flights itself (workstream F). Until then
//! this module does it; [`classify`] is the one function to replace.

use std::f64::consts::{PI, TAU};

use paper_flight::{AeroParams, Landing, Obstacle, RigidState};

use super::flight::{End, Flown, angle_of_attack};

/// The classes of D18, and one the table lacks: a stall the plane did not
/// recover from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlightClass {
    CleanGlide,
    StallRecovered,
    /// Not in the table of D18: the plane stalled once and came down
    /// stalled. "Stalled, then recovered" would be wrong for it.
    Stalled,
    RepeatedStalls,
    NoseDive,
    Tumble,
    Spiral,
    /// A wall or the ceiling ended the flight.
    Hit(Barrier),
    /// The wings folded in the air: the stiffness check of `paper-flight`
    /// ended the flight (D17).
    FoldedUp,
}

/// What a flight can hit besides the floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Barrier {
    Wall,
    Ceiling,
}

/// Below this airspeed, in m/s, the direction of the air says nothing.
const STILL_AIR: f64 = 0.3;
/// A stall counts once the angle of attack has stayed above the angle at
/// which the flow has separated for this long, in seconds: a gust of
/// rotation at release is no stall.
const STALL_LASTS: f64 = 0.05;
/// A stall is over when the angle of attack is this far below the stall
/// angle again, in radians (2°). Without the gap a plane that hovers at the
/// stall angle would stall a hundred times.
const STALL_CLEARS_BY: f64 = 0.035;
/// A plane has recovered if it flew this long after its last stall, in seconds.
const RECOVERED_AFTER: f64 = 0.3;
/// A flight that ends steeper than this below the horizon, in radians
/// (30°), dived. A paper plane glides at 11° to 16° (research note 08:
/// glide ratios of 3.5 to 5).
const DIVE_STEEPER_THAN: f64 = 0.52;
/// The course must turn by this much for a spiral: half a turn.
const SPIRAL_TURNS_BY: f64 = PI;
/// A plane has a course while it moves over the floor at this speed, in
/// m/s, and at this share of its whole speed. A stalled plane that falls
/// almost straight down sways from side to side; that is no turn.
const COURSE_ABOVE: f64 = 1.0;
const COURSE_SHARE: f64 = 0.35;
/// Between two kept states, 5 ms apart, a flying plane changes course or
/// angle of attack by less than this, in radians. A larger jump is the
/// direction flipping as the speed passes through zero, not a turn.
const SMOOTH_CHANGE: f64 = 0.6;

/// The class of `flight`.
pub fn classify(flight: &Flown) -> FlightClass {
    match flight.end {
        End::FoldedUp => return FlightClass::FoldedUp,
        End::Touched(Landing { obstacle: Obstacle::Wall, .. }) => return FlightClass::Hit(Barrier::Wall),
        End::Touched(Landing { obstacle: Obstacle::Ceiling, .. }) => return FlightClass::Hit(Barrier::Ceiling),
        End::Touched(Landing { obstacle: Obstacle::Floor, .. }) | End::CutOff => {}
    }
    let motion = Motion::of(flight);
    if motion.somersaults >= TAU {
        FlightClass::Tumble
    } else if motion.course_change >= SPIRAL_TURNS_BY {
        FlightClass::Spiral
    } else {
        match (motion.stalls, motion.recovered) {
            (0, _) if motion.final_descent > DIVE_STEEPER_THAN => FlightClass::NoseDive,
            (0, _) => FlightClass::CleanGlide,
            (1, true) => FlightClass::StallRecovered,
            (1, false) => FlightClass::Stalled,
            _ => FlightClass::RepeatedStalls,
        }
    }
}

/// What the rules read from a trajectory.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Motion {
    /// How far the angle of attack went round, in radians: a plane that
    /// turns over once relative to the air reaches a full turn.
    somersaults: f64,
    /// The largest change of course since release, in radians.
    course_change: f64,
    stalls: usize,
    /// True if the plane flew on unstalled after its last stall.
    recovered: bool,
    /// How steeply the plane came down at the end, in radians below the horizon.
    final_descent: f64,
}

impl Motion {
    fn of(flight: &Flown) -> Motion {
        let aero = AeroParams::default();
        // Where the flow has separated: the middle of the transition.
        let stalled_above = aero.stall_angle.radians() + aero.stall_width.radians() / 2.0;
        let clear_below = aero.stall_angle.radians() - STALL_CLEARS_BY;

        let mut attack = Unwrapped::default();
        let mut course = Unwrapped::default();
        let (mut stalls, mut stalled_since, mut in_stall, mut clear_since) = (0, None, false, Some(0.0));
        for (time, state) in flight.states() {
            if state.velocity.length() < STILL_AIR {
                continue;
            }
            let angle = angle_of_attack(state).radians();
            attack.add(angle);
            let level = state.velocity.with_y(0.0);
            if level.length() >= COURSE_ABOVE.max(COURSE_SHARE * state.velocity.length()) {
                course.add(level.z.atan2(level.x));
            }
            if angle.abs() > stalled_above {
                let since = *stalled_since.get_or_insert(time);
                if !in_stall && time - since >= STALL_LASTS {
                    in_stall = true;
                    stalls += 1;
                }
                clear_since = None;
            } else {
                stalled_since = None;
                if angle.abs() < clear_below {
                    in_stall = false;
                    clear_since.get_or_insert(time);
                }
            }
        }
        Motion {
            somersaults: attack.range(),
            course_change: course.range(),
            stalls,
            recovered: clear_since.is_some_and(|since| flight.duration() - since >= RECOVERED_AFTER),
            final_descent: descent(flight.last()),
        }
    }
}

/// The angle of the velocity below the horizon, in radians.
fn descent(state: &RigidState) -> f64 {
    (-state.velocity.y).atan2(state.velocity.with_y(0.0).length())
}

/// An angle followed from sample to sample without the jump at ±180°.
#[derive(Debug, Clone, Copy, Default)]
struct Unwrapped {
    last: Option<f64>,
    now: f64,
    lowest: f64,
    highest: f64,
}

impl Unwrapped {
    fn add(&mut self, angle: f64) {
        if let Some(last) = self.last {
            let change = (angle - last + PI).rem_euclid(TAU) - PI;
            if change.abs() < SMOOTH_CHANGE {
                self.now += change;
                self.lowest = self.lowest.min(self.now);
                self.highest = self.highest.max(self.now);
            }
        }
        self.last = Some(angle);
    }

    /// How far the angle moved between its two extremes.
    fn range(&self) -> f64 {
        self.highest - self.lowest
    }
}

#[cfg(test)]
mod tests {
    use paper_geom::{DQuat, DVec3};

    use super::*;
    use crate::throw_stage::flight::interval;

    /// A flight made by hand: one state every 5 ms from `state(time)`.
    fn flight(seconds: f64, obstacle: Obstacle, state: impl Fn(f64) -> RigidState) -> Flown {
        let count = (seconds / interval()).round() as usize;
        let states: Vec<RigidState> = (0..=count).map(|index| state(index as f64 * interval())).collect();
        let point = states.last().expect("at least the release").position;
        let landing = Landing { time: seconds, point, distance: point.x, obstacle };
        Flown::from_states(states, End::Touched(landing))
    }

    /// A plane that moves along `velocity` with its nose `attack` radians
    /// above its path and its course turned `course` radians to the right.
    fn moving(velocity: DVec3, attack: f64, course: f64) -> RigidState {
        let climb = velocity.y.atan2(velocity.with_y(0.0).length());
        let orientation = DQuat::from_rotation_y(-course) * DQuat::from_rotation_z(climb + attack);
        let velocity = DQuat::from_rotation_y(-course) * velocity;
        RigidState { position: DVec3::new(0.0, 1.0, 0.0), velocity, orientation, angular_velocity: DVec3::ZERO }
    }

    const GLIDE: DVec3 = DVec3::new(5.0, -1.0, 0.0);
    const DEGREE: f64 = PI / 180.0;

    #[test]
    fn a_steady_descent_at_a_small_angle_is_a_clean_glide() {
        let glide = flight(3.0, Obstacle::Floor, |_| moving(GLIDE, 5.0 * DEGREE, 0.0));
        assert_eq!(classify(&glide), FlightClass::CleanGlide);
    }

    #[test]
    fn a_steep_end_without_a_stall_is_a_nose_dive() {
        let dive = flight(1.0, Obstacle::Floor, |_| moving(DVec3::new(4.0, -6.0, 0.0), 2.0 * DEGREE, 0.0));
        assert_eq!(classify(&dive), FlightClass::NoseDive);
    }

    #[test]
    fn stalls_are_counted_and_a_recovery_is_seen() {
        // The angle of attack rises above the stall once, for 0.4 s.
        let once = |time: f64| if (1.0..1.4).contains(&time) { 30.0 } else { 5.0 };
        let recovered = flight(3.0, Obstacle::Floor, |time| moving(GLIDE, once(time) * DEGREE, 0.0));
        assert_eq!(classify(&recovered), FlightClass::StallRecovered);

        let to_the_end = |time: f64| if time >= 1.0 { 30.0 } else { 5.0 };
        let fell = flight(1.5, Obstacle::Floor, |time| moving(GLIDE, to_the_end(time) * DEGREE, 0.0));
        assert_eq!(classify(&fell), FlightClass::Stalled);

        let again = |time: f64| if (time % 1.0) > 0.6 { 30.0 } else { 5.0 };
        let repeated = flight(3.5, Obstacle::Floor, |time| moving(GLIDE, again(time) * DEGREE, 0.0));
        assert_eq!(classify(&repeated), FlightClass::RepeatedStalls);

        // One kept state above the stall angle is a flick, not a stall.
        let flick = |time: f64| if (1.0..1.004).contains(&time) { 30.0 } else { 5.0 };
        let flicked = flight(3.0, Obstacle::Floor, |time| moving(GLIDE, flick(time) * DEGREE, 0.0));
        assert_eq!(classify(&flicked), FlightClass::CleanGlide);
    }

    #[test]
    fn a_plane_that_turns_over_against_the_air_tumbles() {
        let tumble = flight(2.0, Obstacle::Floor, |time| moving(GLIDE, time * 2.0 * TAU, 0.0));
        assert_eq!(classify(&tumble), FlightClass::Tumble);
        // A loop turns the plane over once against the hall, not against the air.
        let looping = flight(2.0, Obstacle::Floor, |time| {
            let around = time / 2.0 * TAU;
            moving(DVec3::new(6.0 * around.cos(), 6.0 * around.sin(), 0.0), 5.0 * DEGREE, 0.0)
        });
        assert_ne!(classify(&looping), FlightClass::Tumble);
    }

    #[test]
    fn a_course_that_turns_half_round_is_a_spiral() {
        let spiral = flight(4.0, Obstacle::Floor, |time| moving(GLIDE, 5.0 * DEGREE, time * 0.5 * PI));
        assert_eq!(classify(&spiral), FlightClass::Spiral);
        let curve = flight(4.0, Obstacle::Floor, |time| moving(GLIDE, 5.0 * DEGREE, time * 0.1 * PI));
        assert_eq!(classify(&curve), FlightClass::CleanGlide, "a gentle curve is no spiral");
        // Stalled and falling, swaying round as a leaf does.
        let leaf = flight(2.0, Obstacle::Floor, |time| {
            let sway = DVec3::new((time * 4.0).cos(), 0.0, (time * 4.0).sin()) * 0.6;
            let mut state = moving(DVec3::new(0.0, -4.0, 0.0) + sway, 0.0, 0.0);
            state.orientation = DQuat::IDENTITY;
            state
        });
        assert_eq!(classify(&leaf), FlightClass::Stalled, "a falling plane that sways is no spiral");
    }

    #[test]
    fn a_wall_or_the_ceiling_names_the_flight_whatever_came_before() {
        let tumbling = |time: f64| moving(GLIDE, time * 2.0 * TAU, 0.0);
        assert_eq!(classify(&flight(2.0, Obstacle::Ceiling, tumbling)), FlightClass::Hit(Barrier::Ceiling));
        assert_eq!(classify(&flight(2.0, Obstacle::Wall, tumbling)), FlightClass::Hit(Barrier::Wall));
    }

    #[test]
    fn a_plane_that_stops_in_the_air_is_not_misread() {
        // Up, a stop, and down again along the same line: the direction of
        // flight flips, which is neither a turn nor a somersault.
        let stop = flight(2.0, Obstacle::Floor, |time| {
            let speed = 4.0 * (1.0 - time);
            let mut state = moving(DVec3::new(speed, 0.0, 0.0), 5.0 * DEGREE, 0.0);
            state.orientation = DQuat::from_rotation_z(5.0 * DEGREE);
            state
        });
        assert!(matches!(classify(&stop), FlightClass::Stalled | FlightClass::StallRecovered), "{:?}", classify(&stop));

        let mut cut = flight(3.0, Obstacle::Floor, |_| moving(GLIDE, 5.0 * DEGREE, 0.0));
        cut.end = End::CutOff;
        assert_eq!(classify(&cut), FlightClass::CleanGlide, "a flight that was cut off is still classified");
        cut.end = End::FoldedUp;
        assert_eq!(classify(&cut), FlightClass::FoldedUp, "the stiffness check names its own end");
    }
}
