//! The plane in steady, straight air, and [`FlightModel::handling`], which
//! reads every value of [`Handling`] off it.

use paper_geom::{Angle, DVec3};

use super::phugoid::Response;
use super::{Balance, BankAfterError, Glide, Handling, RELEASE_ERROR, ROLLED_OFF, Trim};
use crate::aero::{Flow, Terms, air_load};
use crate::{AeroParams, Environment, FlightModel, Simulation, ThrowParams};

/// The speed, m/s, at which the scans start. The air force grows with the
/// square of the speed but for the friction, whose coefficient falls slowly
/// with the Reynolds number; the trim is therefore worked out again at the
/// glide speed it gives.
const REFERENCE_SPEED: f64 = 5.0;

/// The scans over the angle of attack go in steps of this size, degrees.
/// The force changes over the 6° of the stall transition, so half a degree
/// resolves it; roots are then narrowed down by bisection.
const SCAN_STEP: f64 = 0.5;

/// The stall is looked for up to this angle of attack, degrees. Beyond 45° a
/// flat surface has more drag than lift, whatever its flow.
const LARGEST_STALL_ANGLE: f64 = 45.0;

/// The trim is looked for from this angle of attack on, degrees. A plane
/// that balances further below zero than this flies on its back.
const LOWEST_TRIM_ANGLE: f64 = -15.0;

/// Slopes are taken over this angle to each side, radians (one degree):
/// small enough for the linear range, large enough that rounding does not
/// show.
const SLOPE_ANGLE: f64 = 0.017_453_292_519_943_295;

/// A trim within this angle of zero counts as zero, radians.
const SAME_ANGLE: f64 = 1e-9;

/// A force smaller than this share of the dynamic pressure times the square
/// of the plane's size ([`FlightModel::reach`]) is rounding, not lift. The
/// loads of a plane with two equal sides are equal to about 1e-15 of the air
/// force (D25); a surface that stands upright has a lift of that order and
/// no more. Every test of this module for "the plane lifts" uses this one
/// share.
const ROUNDING: f64 = 1e-9;

/// How often the trim is worked out again at the glide speed it gives. The
/// speed changes by less than a thousandth after the second time.
const TRIM_PASSES: usize = 4;

/// How long the flight after that release is followed, seconds. The planes
/// of the corpus that roll off pass 30° of bank within 0.2 s to 0.7 s at the
/// fastest speed they take; those that come back have less than half their
/// largest bank left after one second.
const ERROR_TIME: f64 = 1.5;

/// A plane in steady, straight air.
#[derive(Clone, Copy)]
struct Steady<'a> {
    model: &'a FlightModel,
    environment: &'a Environment,
    params: &'a AeroParams,
}

impl Steady<'_> {
    /// The air force and its torque about the centre of mass, body frame,
    /// at an angle of attack and a sideslip in radians. The sideslip is
    /// positive while the plane moves toward its right wing.
    fn load(&self, speed: f64, angle_of_attack: f64, sideslip: f64) -> (DVec3, DVec3) {
        self.load_turning(speed, angle_of_attack, sideslip, 0.0)
    }

    /// The same for a plane that pitches up at `pitch_rate`, rad/s.
    fn load_turning(&self, speed: f64, angle_of_attack: f64, sideslip: f64, pitch_rate: f64) -> (DVec3, DVec3) {
        let direction =
            DVec3::new(angle_of_attack.cos() * sideslip.cos(), -angle_of_attack.sin() * sideslip.cos(), sideslip.sin());
        let flow = Flow {
            air: direction * -speed,
            // The span axis `z` points to the right: turning about it lifts
            // the nose.
            omega: DVec3::Z * pitch_rate,
            density: self.environment.air_density,
            viscosity: self.environment.kinematic_viscosity,
            params: self.params,
            terms: Terms::ALL,
        };
        // Experiment E4, in tests only (`aero/probe.rs`): the balance must
        // see the same moment as the flight.
        #[cfg(test)]
        if let Some(added) = crate::aero::probe::moment().plane_torque(self.model, &flow, self.environment.gravity) {
            let (force, torque) = air_load(self.model.lattices(), &flow);
            return (force, torque + added);
        }
        air_load(self.model.lattices(), &flow)
    }

    /// Lift and drag without sideslip, newtons. The lift is the part of the
    /// force across the air stream, toward the upper side of the plane.
    fn lift_and_drag(&self, speed: f64, angle_of_attack: f64) -> (f64, f64) {
        let (force, _) = self.load(speed, angle_of_attack, 0.0);
        let (sin, cos) = angle_of_attack.sin_cos();
        (force.dot(DVec3::new(sin, cos, 0.0)), force.dot(DVec3::new(-cos, sin, 0.0)))
    }

    /// The dynamic pressure, Pa.
    fn pressure(&self, speed: f64) -> f64 {
        0.5 * self.environment.air_density * speed * speed
    }

    fn weight(&self) -> f64 {
        self.model.mass() * self.environment.gravity
    }

    /// The largest force at `speed` that is still rounding, newtons: see
    /// [`ROUNDING`].
    fn rounding(&self, speed: f64) -> f64 {
        ROUNDING * self.pressure(speed) * self.model.reach().powi(2)
    }

    /// The angle of attack of the first peak of the lift, radians, and the
    /// lift there at [`REFERENCE_SPEED`]. `None` if the plane has no lift
    /// beyond rounding at any angle up to [`LARGEST_STALL_ANGLE`].
    fn stall(&self) -> Option<(f64, f64)> {
        let step = SCAN_STEP.to_radians();
        let steps = (LARGEST_STALL_ANGLE / SCAN_STEP).round() as usize;
        let rounding = self.rounding(REFERENCE_SPEED);
        let lift = |k: usize| self.lift_and_drag(REFERENCE_SPEED, k as f64 * step).0;
        let mut peak = (0, lift(0));
        for k in 1..=steps {
            let next = lift(k);
            if next < peak.1 && peak.1 > rounding {
                break;
            }
            peak = (k, next);
        }
        (peak.1 > rounding).then_some((peak.0 as f64 * step, peak.1))
    }

    /// The angle of attack below `stall` at which the plane balances at
    /// `speed`, radians: the pitching moment falls through zero there. Of
    /// several such angles the smallest one at or above zero, else the one
    /// closest below zero.
    fn trim_angle(&self, speed: f64, stall: f64) -> Option<f64> {
        let step = SCAN_STEP.to_radians();
        let torque = |angle: f64| self.load(speed, angle, 0.0).1.z;
        let (first, last) = ((LOWEST_TRIM_ANGLE / SCAN_STEP).round() as i64, (stall / step).ceil() as i64);
        let mut balances = Vec::new();
        let mut before = torque(first as f64 * step);
        for k in first + 1..=last {
            let (low, high) = ((k - 1) as f64 * step, k as f64 * step);
            let after = torque(high);
            if before > 0.0 && after <= 0.0 {
                balances.push(falling_root(torque, low, high));
            }
            before = after;
        }
        balances.iter().copied().find(|&angle| angle >= -SAME_ANGLE).or(balances.last().copied())
    }

    /// The point where the lift of a small change of the angle of attack
    /// acts, as `x` in the body frame (ahead of the centre of mass if
    /// positive).
    fn neutral_point(&self, speed: f64, angle_of_attack: f64) -> Option<f64> {
        let (above, below) = (
            self.load(speed, angle_of_attack + SLOPE_ANGLE, 0.0),
            self.load(speed, angle_of_attack - SLOPE_ANGLE, 0.0),
        );
        let (force, torque) = (above.0.y - below.0.y, above.1.z - below.1.z);
        (force.abs() > self.rounding(speed)).then(|| torque / force)
    }

    /// The steady glide at `angle_of_attack`, from the forces at `speed`.
    /// `None` if the air does not lift the plane there, or there is no
    /// gravity.
    fn glide(&self, speed: f64, angle_of_attack: f64) -> Option<Glide> {
        let (lift, drag) = self.lift_and_drag(speed, angle_of_attack);
        let balanced = speed * (self.weight() / lift.hypot(drag)).sqrt();
        (lift > self.rounding(speed) && balanced.is_finite() && balanced > 0.0)
            .then(|| Glide { speed: balanced, descent: Angle::from_radians(drag.atan2(lift)) })
    }

    fn trim(&self, stall: f64) -> Option<Trim> {
        let mut speed = REFERENCE_SPEED;
        let mut angle = self.trim_angle(speed, stall)?;
        for _ in 0..TRIM_PASSES {
            let Some(glide) = self.glide(speed, angle) else { break };
            speed = glide.speed;
            // The friction changes a little with the speed, and the balance
            // with it.
            angle = self.trim_angle(speed, stall).unwrap_or(angle);
        }
        // The glide that belongs to the last angle.
        let glide = self.glide(speed, angle);
        let neutral_point = self.neutral_point(speed, angle).map(|ahead| self.model.center_of_mass().x + ahead);
        Some(Trim { angle_of_attack: Angle::from_radians(angle), glide, neutral_point })
    }

    /// [`Handling::pull_up`] and [`Handling::drag_from_lift`] of the glide
    /// at the trim `angle`.
    ///
    /// A plane that follows a path curving up at the rate `q` pitches at
    /// that rate. It balances where the pitching moment of the rate is
    /// undone by a smaller angle of attack, `Δα = −M_q · q / M_α`, and its
    /// lift changes by `L_q · q + L_α · Δα = −b · q · W` for a `b` in
    /// seconds. The path of a point turns at `q = g · (n − cos θ) / v` with
    /// the load factor `n`; with `n` lowered by `b · q` this is the same
    /// rate divided by `1 + g · b / v`. The air forces grow with the square
    /// of the speed and the terms of the rate with the speed, so `b / v` is
    /// the same at every speed.
    ///
    /// The drag is taken as `D = D₀ + k · L²` near the trim, the polar of a
    /// thin plate without suction at its leading edge.
    fn response(&self, glide: Glide, angle: f64) -> (f64, f64) {
        let speed = glide.speed;
        let gravity = self.environment.gravity;
        let weight = self.model.mass() * gravity;
        // The pitch rate of a pull-up with a fifth of the weight to spare.
        let rate = 0.2 * gravity / speed;
        // Lift, drag and pitching moment of the strips alone (`air_load`),
        // without the force of the turning air (D103) that the flight adds
        // (`aero::plane_air_load`). In straight air that force is zero, since
        // `ω` is; at the pitch `rate` it is `−ω × p`, with `p` the momentum
        // of the air that moves with the plane, mostly along the normals of
        // the wings. It then lies mostly along the body's `x` axis, has no
        // torque, and changes the lift by about its share `sin α`:
        // `lift_rate` below differs from the flight's by that much. Round RF-B kept this value as it
        // was; whether the handling should take the flight's whole load is
        // open (docs/research/19-flight-code-structure.md).
        let forces = |angle: f64, rate: f64| {
            let (force, torque) = self.load_turning(speed, angle, 0.0, rate);
            let lift = force.dot(DVec3::new(angle.sin(), angle.cos(), 0.0));
            let drag = -force.dot(DVec3::new(angle.cos(), -angle.sin(), 0.0));
            (lift, drag, torque.z)
        };
        let (above, below) = (forces(angle + SLOPE_ANGLE, 0.0), forces(angle - SLOPE_ANGLE, 0.0));
        let (faster, slower) = (forces(angle, rate), forces(angle, -rate));
        let (lift_angle, moment_angle) =
            ((above.0 - below.0) / (2.0 * SLOPE_ANGLE), (above.2 - below.2) / (2.0 * SLOPE_ANGLE));
        let (lift_rate, moment_rate) = ((faster.0 - slower.0) / (2.0 * rate), (faster.2 - slower.2) / (2.0 * rate));
        let pull_up = if moment_angle < 0.0 && weight > 0.0 {
            let lost = -(lift_rate - lift_angle * moment_rate / moment_angle) / weight;
            // A plane whose lift grows with the pitch rate turns its path
            // no faster than the point.
            1.0 / (1.0 + (gravity * lost / speed).max(0.0))
        } else {
            1.0
        };
        let (lift, drag, _) = forces(angle, 0.0);
        let per_lift_squared = (above.1 - below.1) / (above.0 * above.0 - below.0 * below.0);
        let drag_from_lift = if drag > 0.0 && per_lift_squared.is_finite() {
            (per_lift_squared * lift * lift / drag).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (pull_up, drag_from_lift)
    }
}

/// The root of `f` between `low` and `high`, where `f(low) > 0 ≥ f(high)`.
fn falling_root(f: impl Fn(f64) -> f64, mut low: f64, mut high: f64) -> f64 {
    // 40 halvings of half a degree leave nothing of the interval.
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if f(middle) > 0.0 { low = middle } else { high = middle }
    }
    high
}

impl FlightModel {
    /// How the plane handles in air of `environment`: its balance, its
    /// glide, its stall and how it answers a sideslip. Costs a few hundred
    /// evaluations of the force model, about as much as a tenth of a second
    /// of flight; work it out once per plane.
    pub fn handling(&self, environment: &Environment, params: &AeroParams) -> Handling {
        let steady = Steady { model: self, environment, params };
        let stall = steady.stall();
        let trim = stall.and_then(|(angle, _)| steady.trim(angle));
        let xs = self.corners().iter().map(|corner| corner.x);
        let zs = self.corners().iter().map(|corner| corner.z);
        let center = self.center_of_mass().x;
        let (nose, tail) = (xs.clone().fold(f64::MIN, f64::max), xs.fold(f64::MAX, f64::min));
        let width = zs.clone().fold(f64::MIN, f64::max) - zs.fold(f64::MAX, f64::min);
        let balance = Balance {
            nose: center + nose,
            tail: center + tail,
            center_of_mass: center,
            // A plane without lift has no point where its lift acts; the
            // friction of an upright surface turns with the air and would
            // make one up.
            neutral_point: stall.and_then(|_| steady.neutral_point(REFERENCE_SPEED, 0.0)).map(|ahead| center + ahead),
            stall_angle: stall.map(|(angle, _)| Angle::from_radians(angle)),
            trim,
        };
        let weight = steady.weight();
        let stall_speed = stall
            .map(|(_, lift)| REFERENCE_SPEED * (weight / lift).sqrt())
            .filter(|speed| speed.is_finite() && *speed > 0.0);

        // The answer to a sideslip, where the plane flies: at its trim.
        let angle = trim.map_or(0.0, |trim| trim.angle_of_attack.radians());
        let speed = trim.and_then(|trim| trim.glide).map_or(REFERENCE_SPEED, |glide| glide.speed);
        let pressure = steady.pressure(speed);
        let yaw = |sideslip: f64| steady.load(speed, angle, sideslip).1.y;
        // With the plane moving toward its right wing, a torque about `−y`
        // turns the nose to the right, into the wind.
        let yaw_stiffness =
            if pressure > 0.0 { -(yaw(SLOPE_ANGLE) - yaw(-SLOPE_ANGLE)) / (2.0 * SLOPE_ANGLE * pressure) } else { 0.0 };
        let roll = |sideslip: f64| steady.load(speed, angle, sideslip).1.x;
        // A torque about `+x` lowers the right wing, the one the plane
        // slips toward.
        let roll_slope = if pressure > 0.0 {
            (roll(SLOPE_ANGLE) - roll(-SLOPE_ANGLE)) / (2.0 * SLOPE_ANGLE * pressure)
        } else {
            0.0
        };
        let inertia = self.inertia();
        let sideslip_stiffness =
            yaw_stiffness * angle.cos() - inertia.y_axis.y / inertia.x_axis.x * roll_slope * angle.sin();
        let glide = trim.and_then(|trim| trim.glide);
        let (pull_up, drag_from_lift) = glide.map_or((1.0, 0.0), |glide| steady.response(glide, angle));
        let fastest = glide
            .and_then(|glide| Response { ratio: glide.ratio(), pull_up, drag_from_lift }.speed_multiples())
            .map(|(_, fastest, _)| fastest);
        let bank_after_error = self.bank_after_error(environment, params, trim, fastest);
        let (force, torque) = steady.load(speed, angle, 0.0);
        let share = |torque: f64, force: f64, arm: f64| {
            let scale = force * arm;
            if scale.abs() > 0.0 { torque / scale } else { 0.0 }
        };
        let (above, below) =
            (steady.load(speed, angle + SLOPE_ANGLE, 0.0), steady.load(speed, angle - SLOPE_ANGLE, 0.0));
        let more_lift = above.0.y - below.0.y;
        let lifts = more_lift.abs() > steady.rounding(speed);
        Handling {
            balance,
            stall_speed,
            yaw_stiffness,
            sideslip_stiffness,
            // A torque about `+x` lowers the right wing; one about `−y`
            // turns the nose to the right.
            roll_offset: share(torque.x, force.length(), width),
            yaw_offset: share(-torque.y, force.length(), nose - tail),
            lift_offset: if lifts { share(above.1.x - below.1.x, more_lift, width) } else { 0.0 },
            bank_after_error,
            pull_up,
            drag_from_lift,
            gravity: environment.gravity,
        }
    }

    /// See [`Handling::bank_after_error`]. `fastest` is the fastest speed
    /// the plane takes, as a multiple of its level speed.
    fn bank_after_error(
        &self,
        environment: &Environment,
        params: &AeroParams,
        trim: Option<Trim>,
        fastest: Option<f64>,
    ) -> BankAfterError {
        let glide = trim.and_then(|trim| trim.glide);
        let speed = match (glide, fastest) {
            // The fastest speed of [`Handling::throw_speeds`].
            (Some(glide), Some(fastest)) => fastest * glide.level_speed(),
            (Some(glide), None) => glide.speed,
            (None, _) => REFERENCE_SPEED,
        };
        // Open air: no floor and no wall ends the flight.
        let far = (speed * ERROR_TIME).max(self.reach()) * 4.0;
        let hall =
            paper_geom::Hall { start: -far, end: far, half_width: far, wall_height: 2.0 * far, ..paper_geom::HALL };
        let release = ThrowParams {
            speed,
            heading: Angle::ZERO,
            elevation: glide.map_or(Angle::ZERO, |glide| Angle::from_radians(-glide.descent.radians())),
            pitch_offset: trim.map_or(Angle::ZERO, |trim| trim.angle_of_attack),
            bank: RELEASE_ERROR,
            yaw_offset: RELEASE_ERROR,
            spin: DVec3::ZERO,
            release_height: far,
        };
        let open = Environment { hall, ..*environment };
        // Air or a throw that the simulation refuses has no flight to ask.
        let Ok(mut simulation) = Simulation::new(self.clone(), release, open, *params) else {
            return BankAfterError::NotFlown;
        };
        let mut largest: f64 = 0.0;
        while simulation.time() < ERROR_TIME && largest < ROLLED_OFF.radians() {
            if simulation.step().is_some() {
                break;
            }
            // The right wing points along `z` of the body: how far it
            // points down or up is the bank.
            let right_wing = simulation.state().orientation * DVec3::Z;
            largest = largest.max(right_wing.y.clamp(-1.0, 1.0).asin().abs());
        }
        BankAfterError::Flown(Angle::from_radians(largest))
    }
}
