//! What the force model says about a plane before it is thrown: where it
//! balances in pitch, how fast it glides, when it stalls, and whether it
//! turns back into the wind. See `docs/flight/README.md`, decision D20.
//!
//! Every value is read off the same force model that flies the plane, in
//! steady, straight air without rotation. Nothing here names a kind of
//! plane or a part of one (D10, D11).

use paper_geom::{Angle, DVec3};
use serde::Serialize;

use crate::aero::{Flow, air_load};
use crate::{AeroParams, Environment, FlightModel};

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

/// How often the trim is worked out again at the glide speed it gives. The
/// speed changes by less than a thousandth after the second time.
const TRIM_PASSES: usize = 4;

/// A level throw at the release speed `v` of a plane that keeps its trim
/// angle of attack swings up or down by at most 30° if
/// `0.62 ≤ v / v₁ ≤ 1.34`, with `v₁` the speed at which the lift at trim
/// equals the weight.
///
/// This is Lanchester's phugoid without drag: along the path
/// `cos θ = z / (3 z₁) + C / √z`, with `θ` the path angle, `z` the height
/// below the level where the plane would stand still and `z₁ = v₁² / 2g`.
/// The steepest point of the path has `cos θ = (3C / 2 √z₁)^(2/3)`. For a
/// level release at `x = (v / v₁)²` the constant is
/// `C = √(x z₁) · (1 − x/3)`, so the steepest path angle is 30° where
/// `√x · (1 − x/3) = (2/3) · cos(30°)^(3/2) = 0.537`, which holds at
/// `x = 0.38` and `x = 1.80`. At `x = 3` the path goes vertical and the
/// plane loops.
const GENTLE_SPEEDS: (f64, f64) = (0.62, 1.34);

/// Above this multiple of `v₁` a level throw loops (see [`GENTLE_SPEEDS`]):
/// `√3`.
const LOOPING_SPEED: f64 = 1.732_050_807_568_877_2;

/// A plane is lopsided if the air force of straight flight acts more than
/// this share of its width beside its centre, or turns it with that share
/// of its length as the arm. A plane with two equal sides has less than a
/// millionth from rounding; the least uneven plane of the corpus, a dart
/// with one wing folded wider than the other, has a hundredth.
const LOPSIDED: f64 = 0.002;

/// A steady glide: the plane moves straight at constant speed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Glide {
    /// Air speed, m/s.
    pub speed: f64,
    /// Angle of the flight path below the horizon, 0° to 90°.
    pub descent: Angle,
}

impl Glide {
    /// Distance covered per height lost.
    pub fn ratio(&self) -> f64 {
        self.descent.cos() / self.descent.sin()
    }

    /// How fast the plane loses height, m/s.
    pub fn sink(&self) -> f64 {
        self.speed * self.descent.sin()
    }

    /// The speed at which the lift at the angle of attack of this glide
    /// equals the weight, m/s. On a flat glide it is the glide speed; a
    /// plane that comes down steeply is carried by its drag and would have
    /// to fly faster to be carried by its lift.
    pub fn level_speed(&self) -> f64 {
        self.speed / self.descent.cos().sqrt()
    }
}

/// The angle of attack at which a plane balances in pitch.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Trim {
    /// The pitching moment about the centre of mass is zero here, and a
    /// small change of the angle is pushed back.
    pub angle_of_attack: Angle,
    /// The steady glide at this angle. `None` if the air does not lift the
    /// plane there (or there is no gravity): it balances at zero lift and
    /// falls like a thrown stone.
    pub glide: Option<Glide>,
    /// Where the extra lift of a small change around the trim angle acts:
    /// `x` in the plane frame of the geometry. It lies behind the centre of
    /// mass, or the plane would not balance here. `None` if a small change
    /// of the angle changes no lift.
    pub neutral_point: Option<f64>,
}

/// What the balance of a plane means for its flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum BalanceVerdict {
    /// The plane balances at an angle of attack where the air carries it
    /// badly or not at all: its glide is steeper than 45°. It will dive.
    NoseHeavy,
    /// The plane balances below its stall angle and glides further than it
    /// sinks. It should glide.
    Balanced,
    /// The plane has no balance below its stall angle. It will stall or
    /// tumble.
    TailHeavy,
}

/// The balance of a plane in pitch: the value behind the balance drawing of
/// the interface. All positions are `x` in the plane frame of the geometry,
/// metres, growing toward the nose.
///
/// **Limits of validity.** The neutral point is an idea of linear theory:
/// the point where the lift that a small change of the angle of attack adds
/// acts, wherever it is the same point for every angle. On a thin plate with
/// sharp edges it is not. [`Balance::neutral_point`] holds near zero angle
/// of attack, where the vortex lattice sets it. As the angle grows, a
/// separation bubble moves the lift back (D11, "Which part of the centre of
/// pressure is geometry"), by `3.5 · α²` chords, so a plane with its centre
/// of mass behind that neutral point can still balance and glide:
/// [`Trim::neutral_point`] is the same point taken at the trim angle, and it
/// lies behind the centre of mass. Beyond [`Balance::stall_angle`] the flow
/// separates and no neutral point describes the plane. The verdict
/// therefore follows from the trim, not from the sign of the static margin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Balance {
    /// The foremost point of the plane.
    pub nose: f64,
    /// The rearmost point of the plane.
    pub tail: f64,
    pub center_of_mass: f64,
    /// The neutral point near zero angle of attack. `None` if no surface of
    /// the plane lifts.
    pub neutral_point: Option<f64>,
    /// The angle of attack of the greatest lift before the flow separates.
    /// `None` if the plane has no lift at any angle.
    pub stall_angle: Option<Angle>,
    /// `None` if the plane balances nowhere between −15° and its stall
    /// angle.
    pub trim: Option<Trim>,
}

impl Balance {
    /// From nose to tail, metres.
    pub fn length(&self) -> f64 {
        self.nose - self.tail
    }

    /// How far the centre of mass lies ahead of the neutral point of small
    /// angles, as a share of the length. Negative if it lies behind.
    pub fn static_margin(&self) -> Option<f64> {
        self.neutral_point.map(|neutral_point| (self.center_of_mass - neutral_point) / self.length())
    }

    /// See [`BalanceVerdict`]. A glide is "steeper than 45°" if the plane
    /// loses more height than it covers ground.
    pub fn verdict(&self) -> BalanceVerdict {
        match self.trim.map(|trim| trim.glide) {
            None => BalanceVerdict::TailHeavy,
            Some(Some(glide)) if glide.ratio() >= 1.0 => BalanceVerdict::Balanced,
            Some(_) => BalanceVerdict::NoseHeavy,
        }
    }
}

/// What a sideslip does to the plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum YawStability {
    /// The sideslip dies down: the plane turns back into the wind.
    Restoring,
    /// The sideslip grows: the plane turns away from the wind, banks and
    /// leaves its course.
    Diverging,
}

/// The release speeds a plane takes, m/s.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SpeedRange {
    /// Thrown level and slower than this, the plane dips by more than 30°
    /// before it has its speed.
    pub slowest: f64,
    /// Thrown level and faster than this, it pulls up by more than 30°.
    pub fastest: f64,
    /// Thrown level and faster than this, it loops.
    pub loops_above: f64,
}

impl SpeedRange {
    pub fn contains(&self, speed: f64) -> bool {
        (self.slowest..=self.fastest).contains(&speed)
    }
}

/// How a plane handles, worked out once per plane from the force model.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Handling {
    pub balance: Balance,
    /// The slowest speed at which the lift can carry the weight, m/s: the
    /// speed of level flight at the stall angle. `None` without lift or
    /// without gravity.
    pub stall_speed: Option<f64>,
    /// The yaw torque that turns the nose back into the wind, per radian of
    /// sideslip and per pascal of dynamic pressure, m³. Negative if the air
    /// turns the nose further away. Taken at the trim angle of attack and
    /// the glide speed, or at zero and 5 m/s for a plane without them.
    pub yaw_stiffness: f64,
    /// The same, counting the roll: a plane at an angle of attack `α` that
    /// rolls also changes its sideslip, so the sideslip `β` follows
    /// `β̈ = −q β · (N cos α − (I_yy / I_xx) · L sin α) / I_yy` with `q` the
    /// dynamic pressure, `N` [`Handling::yaw_stiffness`], `L` the roll
    /// torque per radian of sideslip and pascal (positive if it lowers the
    /// wing the plane slips toward) and `I` the moments of inertia about
    /// the roll axis `x` and the yaw axis `y`. This is the bracket, m³: the
    /// sideslip dies down if it is positive. A slender plane has a small
    /// `I_xx`, so a little roll torque counts for much.
    pub sideslip_stiffness: f64,
    /// The roll torque that the plane feels in straight flight without
    /// sideslip, divided by the air force times the width of the plane: how
    /// far beside the centre the air force acts, as a share of the width.
    /// Positive if it rolls the plane to the right. Zero for a plane with
    /// two equal sides.
    pub roll_offset: f64,
    /// The same for the yaw torque, as a share of the length. Positive if
    /// it turns the nose to the right.
    pub yaw_offset: f64,
    /// How far beside the centre the extra lift of a small change of the
    /// angle of attack acts, as a share of the width. Positive if more lift
    /// rolls the plane to the right: the left side lifts more. A plane that
    /// balances at zero lift shows the difference between its sides only
    /// here.
    pub lift_offset: f64,
}

impl Handling {
    /// From the sign of [`Handling::sideslip_stiffness`]. It says what the
    /// first half second after a sideslip does; a slow turn that builds up
    /// over seconds (the spiral of a banked plane) is not in it.
    pub fn yaw_stability(&self) -> YawStability {
        if self.sideslip_stiffness > 0.0 { YawStability::Restoring } else { YawStability::Diverging }
    }

    /// Whether the two sides of the plane differ enough to turn it: one of
    /// the three offsets is larger than 0.002.
    pub fn lopsided(&self) -> bool {
        [self.roll_offset, self.yaw_offset, self.lift_offset].iter().any(|offset| offset.abs() > LOPSIDED)
    }

    /// The share of its greatest lift that the plane uses in its glide: the
    /// square of the stall speed over the speed at which the lift at trim
    /// carries the weight. A glider uses half or more; a plane that uses a
    /// tenth is a dart that has to be thrown fast. `None` for a plane
    /// without a glide.
    pub fn lift_in_use(&self) -> Option<f64> {
        let level = self.balance.trim?.glide?.level_speed();
        Some((self.stall_speed? / level).powi(2))
    }

    /// The release speeds at which a level throw swings by less than 30°,
    /// from the glide at trim (Lanchester's phugoid, see the doc, D20).
    /// `None` unless the plane is [`BalanceVerdict::Balanced`]: the range
    /// rests on the lift carrying the weight. A nose-heavy plane comes down
    /// on its drag like a thrown dart, at any speed; a tail-heavy one flies
    /// at none.
    pub fn throw_speeds(&self) -> Option<SpeedRange> {
        let level = self.balance.trim?.glide?.level_speed();
        (self.balance.verdict() == BalanceVerdict::Balanced).then_some(SpeedRange {
            slowest: GENTLE_SPEEDS.0 * level,
            fastest: GENTLE_SPEEDS.1 * level,
            loops_above: LOOPING_SPEED * level,
        })
    }
}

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
        let direction =
            DVec3::new(angle_of_attack.cos() * sideslip.cos(), -angle_of_attack.sin() * sideslip.cos(), sideslip.sin());
        let flow = Flow {
            air: direction * -speed,
            omega: DVec3::ZERO,
            density: self.environment.air_density,
            viscosity: self.environment.kinematic_viscosity,
            params: self.params,
        };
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

    /// The angle of attack of the first peak of the lift, radians, and the
    /// lift there at [`REFERENCE_SPEED`]. `None` if the plane has no lift.
    fn stall(&self) -> Option<(f64, f64)> {
        let step = SCAN_STEP.to_radians();
        let steps = (LARGEST_STALL_ANGLE / SCAN_STEP).round() as usize;
        let lift = |k: usize| self.lift_and_drag(REFERENCE_SPEED, k as f64 * step).0;
        let mut peak = (0, lift(0));
        for k in 1..=steps {
            let next = lift(k);
            if next < peak.1 && peak.1 > 0.0 {
                break;
            }
            peak = (k, next);
        }
        (peak.1 > 0.0).then_some((peak.0 as f64 * step, peak.1))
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
        // A force this small against the dynamic pressure on the plane's
        // own size is rounding, not lift.
        let rounding = 1e-9 * self.pressure(speed) * self.model.reach().powi(2);
        (force.abs() > rounding).then(|| torque / force)
    }

    fn trim(&self, stall: f64) -> Option<Trim> {
        let mut speed = REFERENCE_SPEED;
        let mut angle = self.trim_angle(speed, stall)?;
        let mut glide = None;
        for _ in 0..TRIM_PASSES {
            let (lift, drag) = self.lift_and_drag(speed, angle);
            let balanced = speed * (self.weight() / lift.hypot(drag)).sqrt();
            if !(lift > 0.0 && balanced.is_finite() && balanced > 0.0) {
                glide = None;
                break;
            }
            glide = Some(Glide { speed: balanced, descent: Angle::from_radians(drag.atan2(lift)) });
            speed = balanced;
            // The friction changes a little with the speed, and the balance
            // with it.
            angle = self.trim_angle(speed, stall).unwrap_or(angle);
        }
        let neutral_point = self.neutral_point(speed, angle).map(|ahead| self.model.center_of_mass().x + ahead);
        Some(Trim { angle_of_attack: Angle::from_radians(angle), glide, neutral_point })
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
            neutral_point: steady.neutral_point(REFERENCE_SPEED, 0.0).map(|ahead| center + ahead),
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
        let (force, torque) = steady.load(speed, angle, 0.0);
        let share = |torque: f64, force: f64, arm: f64| {
            let scale = force * arm;
            if scale.abs() > 0.0 { torque / scale } else { 0.0 }
        };
        let (above, below) =
            (steady.load(speed, angle + SLOPE_ANGLE, 0.0), steady.load(speed, angle - SLOPE_ANGLE, 0.0));
        let more_lift = above.0.y - below.0.y;
        // A force this small against the dynamic pressure on the plane's
        // own size is rounding, not lift.
        let lifts = more_lift.abs() > 1e-9 * pressure * self.reach().powi(2);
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
        }
    }
}
