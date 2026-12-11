//! What the force model says about a plane before it is thrown: where it
//! balances in pitch, how fast it glides, when it stalls, and whether it
//! turns back into the wind. See `docs/flight/README.md`, decision D20.
//!
//! Every value is read off the same force model that flies the plane, in
//! steady, straight air without rotation. Nothing here names a kind of
//! plane or a part of one (D10, D11).
//!
//! This file holds [`Handling`] and the types it is made of.
//!
//! - [`steady`]: the plane in steady, straight air, and
//!   [`FlightModel::handling`](crate::FlightModel::handling), which reads
//!   every value of [`Handling`] off it.
//! - [`phugoid`]: Lanchester's phugoid with drag, for the speeds a plane
//!   takes ([`Handling::throw_speeds`]) and how far a throw carries
//!   ([`Handling::reach`]).

mod phugoid;
mod steady;

use paper_geom::Angle;
use serde::Serialize;

use phugoid::{Response, reach};

/// A path is steep if it points more than this far above or below the
/// horizon, radians (30°). One bound for three rules that must agree: a
/// throw is gentle while its path swings by no more ([`SpeedRange`]); a
/// plane is balanced only if it glides flatter ([`BalanceVerdict`]); and a
/// flight can only have dived if it ended steeper (D36). Our choice: at 30°
/// half as much lift pulls sideways as carries the plane in a turn, and the
/// path of a glide ratio of 1.73 still covers more ground than height.
pub(crate) const STEEP: f64 = std::f64::consts::FRAC_PI_6;

/// The largest bank in the 1.5 s after a release with a small error (see
/// [`Handling::bank_after_error`]), or that no such flight was flown.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum BankAfterError {
    /// The flight was flown: its largest bank, counted up to 30°.
    Flown(Angle),
    /// The simulation refused the release, for example because the speed
    /// the plane takes is above [`crate::MAX_THROW_SPEED`]: no flight says
    /// what a small error does.
    NotFlown,
}

/// The error of the release that [`Handling::bank_after_error`] starts
/// from: the nose this far beside the path and the wings banked as much. A
/// careful hand is this far off.
const RELEASE_ERROR: Angle = Angle::from_degrees(3.0);

/// A plane that banks by more than this after a release with
/// [`RELEASE_ERROR`] has rolled off: ten times the error. At 30° half as
/// much lift pulls sideways as carries the plane.
const ROLLED_OFF: Angle = Angle::from_degrees(30.0);

/// A plane is lopsided if the air force of straight flight acts more than
/// this share of its width beside its centre, or turns it with that share
/// of its length as the arm. A plane with two equal sides has less than a
/// millionth from rounding; the least uneven plane of the corpus, a dart
/// with one wing folded wider than the other, has a hundredth.
///
/// A side that lies one paper thickness beside its mirror image stays below
/// it: two flaps that overlap lie on each other, in the fold engine as with
/// real paper. A whole wing half set off by one thickness has 1e-4 on a
/// dart of 28 cm and 6e-4 on one of 5.6 cm (a test holds both).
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
    /// The plane balances at an angle of attack below that of its flattest
    /// glide, where the air carries it badly or not at all: its glide is
    /// steeper than 30°, or it has none. It comes down like a thrown dart.
    /// A plane that has no lift at any angle gets this verdict too: nothing
    /// carries it.
    NoseHeavy,
    /// The plane balances below its stall angle and glides on a path
    /// flatter than 30°. It glides.
    Balanced,
    /// The plane has no balance below its stall angle, or it balances above
    /// the angle of its flattest glide on a path steeper than 30°: so close
    /// to its stall that the air carries it badly. It will stall or tumble.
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
    /// angles, as a share of the length. Negative if it lies behind. `None`
    /// if no surface lifts or the plane has no length.
    pub fn static_margin(&self) -> Option<f64> {
        let length = self.length();
        self.neutral_point.filter(|_| length > 0.0).map(|neutral_point| (self.center_of_mass - neutral_point) / length)
    }

    /// See [`BalanceVerdict`] and the doc, D36. The 30° are the bound of a
    /// gentle throw ([`Handling::throw_speeds`]): the steady glide of a
    /// plane that is not balanced is steeper than any gentle throw.
    ///
    /// Which way a plane with a steep glide is out of balance follows from
    /// the side of its flattest glide on which it balances. A thin plate
    /// with its force along its normal (D11) has the drag `L · tan α` that
    /// comes with its lift `L`; the rest of the drag is friction. The glide
    /// is flattest where the two are equal, the textbook condition for the
    /// most lift per drag (`D₀ = k L²`). At the trim the glide angle `γ`
    /// gives the whole drag as `L · tan γ`, so the plane balances above its
    /// flattest glide if `tan α > tan γ / 2`. A test holds this against the
    /// angle of the most lift per drag from a scan of the polar, for every
    /// plane of the corpus.
    pub fn verdict(&self) -> BalanceVerdict {
        if self.stall_angle.is_none() {
            return BalanceVerdict::NoseHeavy;
        }
        let Some(trim) = self.trim else { return BalanceVerdict::TailHeavy };
        let Some(glide) = trim.glide else { return BalanceVerdict::NoseHeavy };
        let (angle, descent) = (trim.angle_of_attack.radians(), glide.descent.radians());
        if descent < STEEP {
            BalanceVerdict::Balanced
        } else if angle.tan() > descent.tan() / 2.0 {
            BalanceVerdict::TailHeavy
        } else {
            BalanceVerdict::NoseHeavy
        }
    }
}

/// What a small error of the release does to the plane: the nose a little
/// beside the path, the wings a little banked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum YawStability {
    /// The error dies down: the plane turns back into the wind and keeps
    /// its wings near level.
    Restoring,
    /// The error grows: the plane turns away from the wind or banks
    /// further, and leaves its course.
    Diverging,
}

/// The release speeds a plane takes, m/s.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SpeedRange {
    /// Thrown level and slower than this, the plane dips by more than 30°
    /// before it has its speed.
    pub slowest: f64,
    /// Thrown level and faster than this, its path swings by more than 30°:
    /// it pulls up and then dives.
    pub fastest: f64,
    /// Thrown level and faster than this, its path goes over the top: the
    /// plane loops, or it stands on its tail and falls back. At most 8
    /// times the level speed of the glide, where the search ends; a plane
    /// whose drag stops it before the top at every speed below that gets
    /// this value.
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
    /// The largest bank in the 1.5 s after a release with a small error:
    /// the nose 3° beside the path and the wings banked by 3°. The plane is
    /// released along its glide path at its trim angle of attack, at the
    /// fastest speed it takes ([`Handling::throw_speeds`]); a plane without
    /// such speeds at its glide speed, one without a glide level at 5 m/s.
    /// A flight in open air with the full model, so the roll, the yaw and
    /// the turn that follows count as they do in a throw. A plane whose
    /// error dies down stays near the 3° it started with.
    /// [`BankAfterError::NotFlown`] if the simulation refused that release.
    pub bank_after_error: BankAfterError,
    /// The share of the turn of its path that the plane reaches when it
    /// flies faster than its level speed and its lift pulls it up, against
    /// a point that keeps the angle of attack of the trim: 1 for a plane
    /// that holds its angle, less for one that gives way. While the path
    /// curves up the plane turns with it, the air meets its tail from
    /// above and its nose from below, and the plane balances at a smaller
    /// angle of attack with less lift. The effect is large for a plane
    /// whose centre of mass lies close to its neutral point. From the
    /// pitching moment and the lift per pitch rate and per angle of attack
    /// at the trim; 1 for a plane without a glide.
    pub pull_up: f64,
    /// The share of the drag of the glide that grows with the square of the
    /// lift, 0 to 1; the rest is the same at every lift. A plane that flies
    /// faster than its glide needs less of its lift and loses that much of
    /// this drag; one that flies slower pays more. From the lift and the
    /// drag a little above and below the trim angle; 0 for a plane without
    /// a glide.
    pub drag_from_lift: f64,
    /// The gravity of the air in which these values were worked out, m/s²
    /// ([`Environment::gravity`](crate::Environment::gravity)). The flight
    /// report compares a flight with a stone thrown the same way (D36).
    pub gravity: f64,
}

impl Handling {
    /// [`YawStability::Restoring`] if the air turns the plane back into a
    /// sideslip ([`Handling::sideslip_stiffness`] is positive) and a release
    /// with a small error does not roll it off
    /// ([`Handling::bank_after_error`] stays below 30°). The stiffness alone
    /// says what the first tenths of a second do. A plane can pass that and
    /// still bank further and further in the turn that follows, so the
    /// flight is asked too. A slow turn that builds up over many seconds is
    /// in neither.
    ///
    /// `Restoring` is a promise that a flight kept. If the simulation
    /// refused that flight ([`BankAfterError::NotFlown`]) nothing kept it,
    /// and the answer is `Diverging`.
    pub fn yaw_stability(&self) -> YawStability {
        let kept_level = match self.bank_after_error {
            BankAfterError::Flown(bank) => bank.radians() < ROLLED_OFF.radians(),
            BankAfterError::NotFlown => false,
        };
        if self.sideslip_stiffness > 0.0 && kept_level { YawStability::Restoring } else { YawStability::Diverging }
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

    /// The release speeds at which the path of a level throw, released at
    /// the trim angle, stays within 30° of the horizon: it climbs by no
    /// more and dips by no more. From the glide at the trim by Lanchester's
    /// phugoid with drag (see the doc, D24). `None` for a plane without a
    /// glide, and for one whose path dips by more than 30° even from its
    /// level speed: a nose-heavy plane, or one that holds its angle of
    /// attack so weakly that it swings far around its glide.
    pub fn throw_speeds(&self) -> Option<SpeedRange> {
        let glide = self.balance.trim?.glide?;
        let level = glide.level_speed();
        let response = Response { ratio: glide.ratio(), pull_up: self.pull_up, drag_from_lift: self.drag_from_lift };
        let (slowest, fastest, loops_above) = response.speed_multiples()?;
        Some(SpeedRange { slowest: slowest * level, fastest: fastest * level, loops_above: loops_above * level })
    }

    /// How far, in metres over the floor, the point of Lanchester's phugoid
    /// with drag that stands for this plane in [`Handling::throw_speeds`]
    /// carries a throw at `speed` m/s whose path starts `elevation` above
    /// the horizon, `height` metres above the floor. The plane's own
    /// numbers for "a faster or slower throw flies further": the flight
    /// report gives a speed tip only where they say so (D36). `None` for a
    /// plane without a glide, without gravity, or whose path goes over the
    /// top before the point reaches the floor.
    pub fn reach(&self, speed: f64, elevation: Angle, height: f64) -> Option<f64> {
        let glide = self.balance.trim?.glide?;
        let level = glide.level_speed();
        let unit = level * level / self.gravity;
        if !(unit.is_finite() && unit > 0.0) {
            return None;
        }
        let response = Response { ratio: glide.ratio(), pull_up: self.pull_up, drag_from_lift: self.drag_from_lift };
        reach(speed / level, elevation.radians(), height / unit, &response).map(|distance| distance * unit)
    }
}
