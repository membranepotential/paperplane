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
use crate::{AeroParams, Environment, FlightModel, Hall, Simulation, ThrowParams};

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

/// A path is steep if it points more than this far above or below the
/// horizon, radians (30°). One bound for three rules that must agree: a
/// throw is gentle while its path swings by no more ([`SpeedRange`]); a
/// plane is balanced only if it glides flatter ([`BalanceVerdict`]); and a
/// flight can only have dived if it ended steeper (D36). Our choice: at 30°
/// half as much lift pulls sideways as carries the plane in a turn, and the
/// path of a glide ratio of 1.73 still covers more ground than height.
pub(crate) const STEEP: f64 = std::f64::consts::FRAC_PI_6;

/// A path that has turned this far above the horizon has gone over the top,
/// radians (120°): the plane loops.
const OVER_THE_TOP: f64 = 2.0 * std::f64::consts::FRAC_PI_3;

/// The speed range is looked for between these multiples of the level
/// speed. Below a fifth of it the plane has a twenty-fifth of the lift it
/// needs; eight times it is beyond any throw of a plane that glides at
/// walking pace or faster.
const SPEED_MULTIPLES: (f64, f64) = (0.2, 8.0);

/// Steps of the bisections for the ends of the speed range: the range is
/// then exact to a millionth of the level speed.
const BISECTIONS: usize = 24;

/// Time step of [`swing`], in units of level speed over gravity. One swing
/// of the phugoid lasts `π√2 ≈ 4.4` of them; halving the step moves the
/// ends of the speed range by less than a thousandth.
const SWING_STEP: f64 = 0.01;

/// A swing is followed for this long, in the same units: one and a half
/// periods of the phugoid, in which the path has both climbed and dived.
const SWING_TIME: f64 = 6.7;

/// Slower than this share of its level speed the point of [`swing`] has
/// stopped: it has a four-hundredth of the lift it needs.
const STOPPED: f64 = 0.05;

/// The steepest climb and the steepest descent, radians, of the path of a
/// plane thrown level at `multiple` times its level speed.
///
/// This is Lanchester's phugoid with what a real plane adds to it: a point
/// with the plane's weight and the glide ratio `ratio` whose lift is `λ`
/// times the lift of the trim at the same speed. A plane that keeps its
/// angle of attack has `λ = 1` (Lanchester 1908). A real one gives way
/// while its path curves and reaches the share `pull_up` of the turn
/// ([`Handling::pull_up`]); the share `drag_from_lift` of its drag grows
/// with the square of its lift ([`Handling::drag_from_lift`]). With the speed `v` in
/// units of the level speed, the path angle `θ` and the time in units of
/// level speed over gravity:
///
/// ```text
/// λ     = pull_up + (1 − pull_up) · cos θ / v²
/// dv/dt = −sin θ − v² / ratio · (1 − drag_from_lift + drag_from_lift · λ²)
/// dθ/dt = (λ · v² − cos θ) / v
/// ```
///
/// Without drag and with `pull_up = 1` the path swings by 30° for a throw
/// at 0.62 or 1.34 times the level speed and loops from √3 times on. Drag
/// makes a slow throw dip further, because the plane settles on its glide
/// path below the horizon, and takes the speed off a fast throw before it
/// is over the top.
fn swing(multiple: f64, trim: &Response) -> (f64, f64) {
    let mut point = Point { v: multiple, theta: 0.0, x: 0.0, y: 0.0 };
    let (mut up, mut down) = (0.0_f64, 0.0_f64);
    let mut time = 0.0;
    while time < SWING_TIME && point.theta < OVER_THE_TOP {
        // A point that has lost its speed is carried by nothing: it falls.
        if point.v < STOPPED {
            return (up, std::f64::consts::FRAC_PI_2);
        }
        point = point.step(trim);
        time += SWING_STEP;
        up = up.max(point.theta);
        down = down.min(point.theta);
    }
    (up, -down)
}

/// The point of [`swing`] is followed at most this long when it is thrown
/// toward the floor ([`reach`]), in units of level speed over gravity: two
/// hundred swings of the phugoid. A paper plane released at head height is
/// down after a few.
const REACH_TIME: f64 = 1000.0;

/// How far the point of [`swing`] carries a throw at `multiple` times the
/// level speed whose path starts `elevation` radians above the horizon,
/// `height` above the floor; lengths in units of the square of the level
/// speed over gravity. `None` if the path goes over the top before the
/// point reaches the floor, or if it is still in the air after
/// [`REACH_TIME`]. A point that has lost its speed falls where it is.
fn reach(multiple: f64, elevation: f64, height: f64, trim: &Response) -> Option<f64> {
    let mut point = Point { v: multiple, theta: elevation, x: 0.0, y: height };
    let mut time = 0.0;
    loop {
        if point.theta >= OVER_THE_TOP || time > REACH_TIME {
            return None;
        }
        if point.v < STOPPED {
            return Some(point.x);
        }
        let next = point.step(trim);
        if next.y <= 0.0 {
            // The floor lies between the two points.
            let share = point.y / (point.y - next.y);
            return Some(point.x + share * (next.x - point.x));
        }
        point = next;
        time += SWING_STEP;
    }
}

/// The state of the point of [`swing`]: its speed `v` and path angle
/// `theta`, and where it is, `x` along the ground and `y` up.
#[derive(Debug, Clone, Copy)]
struct Point {
    v: f64,
    theta: f64,
    x: f64,
    y: f64,
}

impl Point {
    /// The rates of the speed, the path angle and the position.
    fn rate(&self, trim: &Response) -> [f64; 4] {
        let Response { ratio, pull_up, drag_from_lift } = *trim;
        let (v, theta) = (self.v, self.theta);
        let lift = pull_up + (1.0 - pull_up) * theta.cos() / (v * v);
        let drag = v * v / ratio * (1.0 - drag_from_lift + drag_from_lift * lift * lift);
        [-theta.sin() - drag, (lift * v * v - theta.cos()) / v, v * theta.cos(), v * theta.sin()]
    }

    fn moved(&self, rate: [f64; 4], time: f64) -> Point {
        let [v, theta, x, y] = rate;
        Point { v: self.v + v * time, theta: self.theta + theta * time, x: self.x + x * time, y: self.y + y * time }
    }

    /// One step of [`SWING_STEP`] by the midpoint rule.
    fn step(&self, trim: &Response) -> Point {
        let middle = self.moved(self.rate(trim), SWING_STEP / 2.0);
        self.moved(middle.rate(trim), SWING_STEP)
    }
}

/// What [`swing`] needs to know of a plane.
#[derive(Debug, Clone, Copy)]
struct Response {
    /// The glide ratio at the trim.
    ratio: f64,
    pull_up: f64,
    drag_from_lift: f64,
}

/// Whether a level throw at `multiple` times the level speed stays gentle.
fn gentle(multiple: f64, trim: &Response) -> bool {
    let (up, down) = swing(multiple, trim);
    up <= STEEP && down <= STEEP
}

/// The number between `inside` and `outside` at which `holds` stops to hold,
/// where it holds at `inside`.
fn boundary(mut inside: f64, mut outside: f64, holds: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..BISECTIONS {
        let middle = (inside + outside) / 2.0;
        if holds(middle) { inside = middle } else { outside = middle }
    }
    inside
}

/// The error of the release that [`Handling::bank_after_error`] starts
/// from: the nose this far beside the path and the wings banked as much. A
/// careful hand is this far off.
const RELEASE_ERROR: Angle = Angle::from_degrees(3.0);

/// How long the flight after that release is followed, seconds. The planes
/// of the corpus that roll off pass 30° of bank within 0.2 s to 0.7 s at the
/// fastest speed they take; those that come back have less than half their
/// largest bank left after one second.
const ERROR_TIME: f64 = 1.5;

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

impl Response {
    /// The slowest and the fastest gentle throw and the slowest throw that
    /// loops, as multiples of the level speed of the glide. `None` if the
    /// throw at the level speed is not gentle:
    /// the dip that leads into its glide is steeper than 30°. The level
    /// speed is tried because the dip is smallest near it: a slower throw
    /// has further to fall, a faster one dives out of its climb.
    fn speed_multiples(&self) -> Option<(f64, f64, f64)> {
        let gentle = |multiple: f64| gentle(multiple, self);
        if !gentle(1.0) {
            return None;
        }
        let slowest = boundary(1.0, SPEED_MULTIPLES.0, gentle);
        let fastest = boundary(1.0, SPEED_MULTIPLES.1, gentle);
        let stays_below = |multiple: f64| swing(multiple, self).0 < OVER_THE_TOP;
        // A plane that does not go over the top below the end of the search
        // gets that end: `boundary` returns it.
        let loops_above = boundary(fastest, SPEED_MULTIPLES.1, stays_below);
        Some((slowest, fastest, loops_above))
    }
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
    /// ([`Environment::gravity`]). The flight report compares a flight
    /// with a stone thrown the same way (D36).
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
        // Lift, drag and pitching moment.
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
        let hall = Hall { length: 2.0 * far, width: 2.0 * far, height: 2.0 * far, throw_line: far };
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
