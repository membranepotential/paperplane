//! What happened in a flight, as typed data for the result card of the
//! interface: one class, the events with their times, the numbers, and one
//! tip. See `docs/flight/README.md`, decision D20.
//!
//! Every rule reads the trajectory and the values that the force model
//! gives for the plane ([`Handling`]). No rule names a kind of plane or a
//! part of one (D10, D11).

use std::f64::consts::{PI, TAU};

use paper_geom::{Angle, DVec3};
use serde::Serialize;

use crate::flight::{Ending, Obstacle, Trajectory};
use crate::handling::{Balance, BalanceVerdict, Handling, STEEP, YawStability};
use crate::structure::Member;
use crate::{AeroParams, RigidState};

/// The rules look at a flight at moments this far apart, in seconds, and at
/// its last sample; samples in between are skipped. The class therefore
/// does not depend on how finely a flight was recorded, as long as the
/// record holds these moments. 5 ms is short enough to follow any turn: at
/// the fastest spin the simulation accepts, 100 rad/s, the plane turns by
/// half a radian in that time.
const LOOK_EVERY: f64 = 0.005;

/// Slower than this, in m/s, a plane has no direction of flight: a sheet of
/// paper that falls flat sinks at about 1 m/s, and at the top of a stall a
/// plane stands almost still.
const STILL: f64 = 0.5;

/// A direction is followed around an axis only while it stands at least 30°
/// away from that axis (the sine of 30°). Closer to the axis its angle
/// around it jumps with every small change.
const AWAY_FROM_AXIS: f64 = 0.5;

/// The plane has turned over for the first time once "up" has gone three
/// quarters of the way around its pitch axis in one direction: the nose has
/// gone over the top and points down the other side. A plane that loops and
/// then flies on level has pitched by one turn almost exactly, so a bound
/// of a whole turn would cut through every loop.
const TURNED_OVER: f64 = 0.75 * TAU;

/// The plane has rolled over once "up" has gone a quarter turn around its
/// roll axis: it stands on a wing tip, and its wings carry none of its
/// weight.
const ROLLED_OVER: f64 = TAU / 4.0;

/// A flight has turned away once its course has turned this far from the
/// line of the throw: from there on it flies more across the line than
/// along it.
const TURNED_AWAY: f64 = PI / 4.0;

/// A flight has also turned away if it ends more than this share of its
/// distance over the floor beside the line of the throw. A plane that holds
/// a bank of 3° drifts by a few per cent; one that turns lands beside the
/// thrower. The corpus test of the preset planes uses the same bound.
const DRIFT: f64 = 0.15;

/// The drift only counts if the flight ends at least this far beside the
/// line, in metres: an arm's length. A sheet that drops at the thrower's
/// feet has not turned away.
const SHORTEST_DRIFT: f64 = 1.0;

/// A stall that begins less than this long before the plane rolls over or
/// turns away, in seconds, is part of that swerve: the sideslip that turns
/// the plane also takes the air off its nose. A plane that stalls and then
/// falls off to one side takes longer than the tenth of a second in which
/// it flies a few of its own lengths.
const SAME_SWERVE: f64 = 0.1;

/// A flight that ends on a path steeper than [`STEEP`] dived if the air
/// carried less than this share of the plane's weight on average over the
/// flight ([`carried`]): it fell faster than it flew, with more than half
/// the acceleration of a stone. Our choice (D36), read off the preset
/// flights: thrown at 3 m/s, below the speeds they take, five presets
/// carry 31 % to 58 %; thrown within their speeds they carry 50 % and
/// more, the least on a lob 25° up. The bound lies where the two meet, so
/// such lobs are close calls. A plane that pitches straight into the floor
/// carries less than nothing.
const CARRIED: f64 = 0.5;

/// A flight whose path at the end is steeper than this dived whatever the
/// air did before: it went into the floor nose first, losing almost twice
/// as much height as it covered ground. Our choice (D36): the steepest end
/// of a glide of the presets is 45°; a plane that noses over out of a fast
/// throw ends at 70° to 90°.
const NOSE_DOWN: f64 = PI / 3.0;

/// To which side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Sideways {
    Left,
    Right,
}

impl Sideways {
    fn of(to_the_right: f64) -> Sideways {
        if to_the_right >= 0.0 { Sideways::Right } else { Sideways::Left }
    }
}

/// What happened in a flight. Every flight has exactly one class: the first
/// one in the order of this list whose rule holds, with one exception:
/// [`FlightClass::HitWall`] is tested after the stalls, the swerves and the
/// drift beside the line, just before [`FlightClass::Dive`]. A plane that
/// does something on its way to a wall is named after that.
///
/// Words used by the rules:
///
/// - The plane is **stalled** from the moment its angle of attack leaves
///   the range between plus and minus its stall angle
///   ([`crate::Balance::stall_angle`]: the angle of its greatest lift). It
///   **flies nose first** again once the angle is back inside that range by
///   the width of the stall transition (`AeroParams::stall_width`, 6°).
/// - The plane has **turned over** once when the direction "up", seen from
///   the plane, has gone three quarters of the way around its pitch axis
///   (the axis from wing tip to wing tip) in one direction: the nose has
///   gone over the top and points down the other side. Every further whole
///   turn in the same direction is one more turn-over. A turn-over is a
///   **tumble** if the plane flew tail first (its angle of attack was
///   beyond 90°) for more than a quarter of the way round, and a **loop**
///   otherwise: a plane that turns over in a steady stream of air flies
///   tail first for half of the turn, one that follows its path around
///   never does.
/// - The plane has **rolled over** when "up" has gone a quarter turn around
///   its roll axis (from tail to nose): it stands on a wing tip.
/// - The **line of the throw** runs over the floor from the release point in
///   the horizontal direction of the throw. The **course** is the direction
///   of the flight over the floor. The flight has **turned away** when the
///   course has turned 45° from the line of the throw.
/// - The flight **swerved** if the plane rolled over or turned away, unless
///   it had stalled more than 0.1 s before the first of the two.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum FlightClass {
    /// The air load folded the plane up ([`Ending::FoldedUp`]).
    FoldedUp { member: Member },
    /// The flight ended at the roof or a beam under it.
    HitCeiling,
    /// The flight ended at a wall, and the plane did none of the things of
    /// the classes from [`FlightClass::Tumble`] to
    /// [`FlightClass::StallAndDrop`] on its way.
    HitWall,
    /// The plane tumbled at least once, and at least as often as it looped.
    Tumble { turns: u32 },
    /// The plane looped at least once.
    Loop { loops: u32 },
    /// The flight swerved, and the plane rolled over.
    RolledOver { direction: Sideways },
    /// The flight swerved without a roll-over; or the plane never stalled,
    /// and the flight ended more than 15 % of its distance, and more than
    /// 1 m, beside the line of the throw. `turn` is the furthest the course
    /// turned; a full circle or more is a spiral.
    TurnedAway { direction: Sideways, turn: Angle },
    /// The plane stalled twice or more.
    RepeatedStalls { stalls: u32 },
    /// The plane stalled once and flew nose first again.
    StallAndRecovery,
    /// The plane stalled once and was still stalled at the end.
    StallAndDrop,
    /// The plane came down nose first and fast: its path at the end was
    /// steeper than 30° below the horizon, and on average over the flight
    /// the air carried less than half of its weight, so it fell with more
    /// than half the acceleration of a stone thrown the same way. Or its
    /// path at the end was steeper than 60°, whatever came before. The
    /// rule reads the path alone, not the speeds the plane takes (D36).
    Dive,
    /// None of the above: a steady flight to the floor, the glide of a
    /// glider or the arc of a thrown dart, however steep its end.
    Glide,
}

/// Something that happened at one moment of a flight. `time` is in seconds
/// since release.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum FlightEvent {
    /// The plane stalled.
    Stalled { time: f64 },
    /// The plane flew nose first again after a stall.
    Recovered { time: f64 },
    /// The plane completed a loop.
    Looped { time: f64 },
    /// The plane completed a tumble.
    TumbledOver { time: f64 },
    /// The plane rolled over. At most once per flight.
    RolledOver { time: f64, direction: Sideways },
    /// The plane turned away. At most once per flight.
    TurnedAway { time: f64, direction: Sideways },
    /// The stiffness check stopped being sure that the plane keeps its
    /// shape (see [`crate::Strain`]); the flight went on.
    Strained { time: f64, member: Member, load_factor: f64 },
    /// The plane touched the hall. Always the last event.
    Touched { time: f64, obstacle: Obstacle },
    /// The plane folded up. Always the last event.
    FoldedUp { time: f64, member: Member, load_factor: f64 },
}

impl FlightEvent {
    /// Seconds since release.
    pub fn time(&self) -> f64 {
        match *self {
            FlightEvent::Stalled { time }
            | FlightEvent::Recovered { time }
            | FlightEvent::Looped { time }
            | FlightEvent::TumbledOver { time }
            | FlightEvent::RolledOver { time, .. }
            | FlightEvent::TurnedAway { time, .. }
            | FlightEvent::Strained { time, .. }
            | FlightEvent::Touched { time, .. }
            | FlightEvent::FoldedUp { time, .. } => time,
        }
    }
}

/// The one change that would help most, for the interface to word.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Tip {
    /// The release was slower than the plane flies. `above` is the slowest
    /// release speed the plane takes ([`crate::SpeedRange::slowest`]), m/s.
    ThrowFaster { above: f64 },
    /// The release was faster than the plane takes. `below` is the fastest
    /// speed it takes ([`crate::SpeedRange::fastest`]), m/s; `None` if the
    /// model gives none or the release was already below it.
    ThrowSlower { below: Option<f64> },
    /// The throw pointed more than 30° up or down: throw closer to level.
    ThrowFlatter,
    /// The plane has no balance below its stall angle, or one so close to
    /// it that a throw it should take stalls it: put more weight into the
    /// nose, for example with more layers folded there.
    MoveWeightForward,
    /// The plane balances where the air carries it badly: bend the trailing
    /// edge up a little.
    BendTrailingEdgeUp,
    /// The plane turns back into the wind by itself, and it is thrown at a
    /// speed it takes: the release was off.
    ThrowStraighter,
    /// A sideslip of this plane grows: it needs more fin at the tail, area
    /// that stands upright behind the centre of mass.
    AddFinAtTail,
    /// The two sides of the plane are not alike.
    EvenOutTheSides,
}

impl Tip {
    /// Whether this tip moves the balance of a plane with `verdict` the
    /// wrong way: weight forward for a nose-heavy plane, or the trailing
    /// edge up for a tail-heavy one. The report never gives such a tip
    /// (D26, D36); the tests count them with this same function.
    pub fn contradicts(self, verdict: BalanceVerdict) -> bool {
        matches!(
            (self, verdict),
            (Tip::MoveWeightForward, BalanceVerdict::NoseHeavy) | (Tip::BendTrailingEdgeUp, BalanceVerdict::TailHeavy)
        )
    }
}

/// Speed and attitude at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Moment {
    /// m/s.
    pub speed: f64,
    /// Angle of the nose above the direction of flight, −180° to 180°.
    /// Zero for a plane that stands still.
    pub angle_of_attack: Angle,
    /// Angle of the direction of flight above the horizon.
    pub climb: Angle,
}

impl Moment {
    fn of(state: &RigidState) -> Moment {
        let speed = state.velocity.length();
        let climb = if speed > 0.0 { (state.velocity.y / speed).asin() } else { 0.0 };
        Moment {
            speed,
            angle_of_attack: Angle::from_radians(angle_of_attack(state)),
            climb: Angle::from_radians(climb),
        }
    }
}

/// Radians. Zero for a plane that stands still.
fn angle_of_attack(state: &RigidState) -> f64 {
    let in_body = state.orientation.inverse() * state.velocity;
    if in_body == DVec3::ZERO { 0.0 } else { (-in_body.y).atan2(in_body.x) }
}

/// The numbers of a flight that the interface shows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct FlightNumbers {
    /// Seconds from release to the end.
    pub time_aloft: f64,
    /// Where the flight ended, as the distance along the hall from the
    /// throw line, metres: [`crate::Landing::distance`] for a landing.
    pub distance: f64,
    /// How far the centre of mass ended to the right of the line of the
    /// throw, metres. Negative to the left.
    pub beside: f64,
    /// The straight distance over the floor from the release to where the
    /// centre of mass ended, metres.
    pub flown: f64,
    /// The greatest height of the centre of mass above the floor, metres.
    pub greatest_height: f64,
    pub release: Moment,
    /// The last moment in the air.
    pub end: Moment,
    /// The distance over the floor per height lost, from the highest point
    /// to the end. `None` for a flight that ends at its highest point.
    pub glide_ratio: Option<f64>,
}

/// What happened in a flight.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FlightReport {
    pub class: FlightClass,
    /// In the order of their times.
    pub events: Vec<FlightEvent>,
    pub numbers: FlightNumbers,
    /// `None` if nothing needs to change.
    pub tip: Option<Tip>,
}

/// A direction as an angle around an axis, followed around the circle: the
/// sum of its small changes.
#[derive(Debug, Clone, Copy, Default)]
struct Winding {
    last: Option<f64>,
    /// Radians, signed.
    total: f64,
}

impl Winding {
    /// Takes the next direction, given by its two parts across the axis. A
    /// stretch in which the direction stands too close to the axis adds
    /// nothing: what the angle did meanwhile is not known.
    fn follow(&mut self, sine: f64, cosine: f64) {
        let angle = (sine.hypot(cosine) >= AWAY_FROM_AXIS).then(|| sine.atan2(cosine));
        if let (Some(angle), Some(last)) = (angle, self.last) {
            self.total += (angle - last + PI).rem_euclid(TAU) - PI;
        }
        self.last = angle;
    }
}

/// The furthest a winding has come to either side, signed.
#[derive(Debug, Clone, Copy, Default)]
struct Widest(f64);

impl Widest {
    /// Takes the winding now. Returns the side to which it has just passed
    /// `bound` for the first time.
    fn follow(&mut self, now: f64, bound: f64) -> Option<Sideways> {
        let was_inside = self.0.abs() < bound;
        if now.abs() > self.0.abs() {
            self.0 = now;
        }
        (was_inside && self.0.abs() >= bound).then(|| Sideways::of(self.0))
    }
}

/// How far "up" has gone around the pitch axis in one direction, radians.
#[derive(Debug, Clone, Copy, Default)]
struct Run {
    /// The winding where the run began: the furthest it has been the other
    /// way.
    start: f64,
    /// The furthest the run has come from its start.
    reached: f64,
    /// The turn-overs completed in this run.
    completed: u32,
    /// What `reached` was at the last of them.
    reached_then: f64,
    /// How much of the way since then the plane flew tail first.
    tail_first: f64,
}

impl Run {
    /// Takes the winding now, counted in the direction of the run, and
    /// whether the plane flies tail first.
    fn follow(&mut self, winding: f64, tail_first: bool) -> Option<TurnOver> {
        if winding < self.start {
            // Back before the start: rocking back and forth is no run.
            *self = Run { start: winding, ..Run::default() };
        }
        let further = winding - self.start - self.reached;
        if further > 0.0 {
            self.reached += further;
            if tail_first {
                self.tail_first += further;
            }
        }
        if self.reached < TURNED_OVER + f64::from(self.completed) * TAU {
            return None;
        }
        let tumbled = self.tail_first > (self.reached - self.reached_then) / 4.0;
        *self = Run { completed: self.completed + 1, reached_then: self.reached, tail_first: 0.0, ..*self };
        Some(if tumbled { TurnOver::Tumble } else { TurnOver::Loop })
    }
}

/// Counts the turn-overs.
#[derive(Debug, Clone, Copy, Default)]
struct TurnOvers {
    up: Winding,
    nose_up: Run,
    nose_down: Run,
}

/// One completed turn-over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TurnOver {
    /// The nose led for at least three quarters of the way round.
    Loop,
    /// The plane flew tail first for more than a quarter of it.
    Tumble,
}

impl TurnOvers {
    /// Takes the direction "up" in the body frame, and whether the plane
    /// flies tail first.
    fn follow(&mut self, up: DVec3, tail_first: bool) -> Option<TurnOver> {
        self.up.follow(up.x, up.y);
        let up = self.nose_up.follow(self.up.total, tail_first);
        let down = self.nose_down.follow(-self.up.total, tail_first);
        up.or(down)
    }
}

/// What went wrong in a flight that neither looped nor tumbled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trouble {
    RolledOver(Sideways),
    TurnedAway(Sideways),
    Stalled,
}

/// What the samples of a flight add up to.
#[derive(Debug, Clone, Default)]
struct Motion {
    events: Vec<FlightEvent>,
    /// When the plane first stalled.
    first_stall: Option<f64>,
    /// When and to which side the plane rolled over.
    rolled_over: Option<(f64, Sideways)>,
    /// When and to which side the flight turned away.
    turned_away: Option<(f64, Sideways)>,
    stalls: u32,
    stalled_at_end: bool,
    loops: u32,
    tumbles: u32,
    /// The furthest the course turned to either side, radians, positive to
    /// the right.
    widest_turn: f64,
}

impl Motion {
    fn of(trajectory: &Trajectory, stall_angle: f64, recovery_angle: f64) -> Motion {
        let mut motion = Motion::default();
        let mut stalled = false;
        let mut pitch = TurnOvers::default();
        let (mut roll, mut course) = (Winding::default(), Winding::default());
        let (mut widest_roll, mut widest_turn) = (Widest::default(), Widest::default());
        let stride = (LOOK_EVERY / trajectory.sample_interval).round().max(1.0) as usize;
        let last = trajectory.samples.len().saturating_sub(1);
        let looked_at = (0..=last).step_by(stride).chain((!last.is_multiple_of(stride)).then_some(last));
        for (index, state) in looked_at.filter_map(|index| Some((index, trajectory.samples.get(index)?))) {
            // The last sample is the end of the flight, wherever it falls
            // between two moments.
            let end = trajectory.ending.filter(|_| index == last).map(|ending| ending.time());
            let time = end.unwrap_or(index as f64 * trajectory.sample_interval);
            let speed = state.velocity.length();
            let mut tail_first = false;
            if speed > STILL {
                let angle = angle_of_attack(state).abs();
                tail_first = angle > PI / 2.0;
                if !stalled && angle > stall_angle {
                    stalled = true;
                    motion.stalls += 1;
                    motion.first_stall.get_or_insert(time);
                    motion.events.push(FlightEvent::Stalled { time });
                } else if stalled && angle < recovery_angle {
                    stalled = false;
                    motion.events.push(FlightEvent::Recovered { time });
                }
            }
            let up = state.orientation.inverse() * DVec3::Y;
            match pitch.follow(up, tail_first) {
                Some(TurnOver::Loop) => {
                    motion.loops += 1;
                    motion.events.push(FlightEvent::Looped { time });
                }
                Some(TurnOver::Tumble) => {
                    motion.tumbles += 1;
                    motion.events.push(FlightEvent::TumbledOver { time });
                }
                None => {}
            }
            // With the right wing going down, "up" turns toward the left
            // wing, `−z`.
            roll.follow(-up.z, up.y);
            if let Some(direction) = widest_roll.follow(roll.total, ROLLED_OVER) {
                motion.rolled_over = Some((time, direction));
                motion.events.push(FlightEvent::RolledOver { time, direction });
            }
            // The course turns to the right when it turns from `+X` toward
            // `+Z`. A plane that falls slowly or almost straight down has
            // none.
            if state.velocity.with_y(0.0).length() > STILL {
                let direction = state.velocity / speed;
                course.follow(direction.z, direction.x);
            } else {
                course.last = None;
            }
            if let Some(direction) = widest_turn.follow(course.total, TURNED_AWAY) {
                motion.turned_away = Some((time, direction));
                motion.events.push(FlightEvent::TurnedAway { time, direction });
            }
        }
        motion.stalled_at_end = stalled;
        motion.widest_turn = widest_turn.0;
        motion
    }

    /// See "swerved" at [`FlightClass`].
    fn trouble(&self) -> Option<Trouble> {
        let swerve = [self.rolled_over, self.turned_away].into_iter().flatten().map(|(time, _)| time);
        let swerved_at = swerve.min_by(f64::total_cmp);
        let stalled_before = |swerve: f64| self.first_stall.is_some_and(|stall| stall < swerve - SAME_SWERVE);
        match (swerved_at, self.rolled_over, self.turned_away) {
            (Some(swerve), _, _) if stalled_before(swerve) => Some(Trouble::Stalled),
            (_, Some((_, direction)), _) => Some(Trouble::RolledOver(direction)),
            (_, None, Some((_, direction))) => Some(Trouble::TurnedAway(direction)),
            (_, None, None) => self.first_stall.map(|_| Trouble::Stalled),
        }
    }
}

impl FlightReport {
    /// The report of a recorded flight of the plane with this `handling`.
    /// `params` are the force parameters of the flight. `None` for a
    /// trajectory without samples.
    ///
    /// The rules look at the flight every 5 ms and at its last sample, so
    /// a record that keeps one state in ten and the last one gets the same
    /// class, events and tip as the full record. The last sample counts as
    /// the end of the flight even if it comes sooner after the one before
    /// than `sample_interval`.
    pub fn new(trajectory: &Trajectory, handling: &Handling, params: &AeroParams) -> Option<FlightReport> {
        let (first, last) = (trajectory.samples.first()?, trajectory.samples.last()?);
        // A plane without lift has no stall of its own; a wide flat plate
        // stands in.
        let stall_angle = handling.balance.stall_angle.unwrap_or(params.stall_angle).radians();
        let recovery_angle = (stall_angle - params.stall_width.radians()).max(stall_angle / 2.0);
        let mut motion = Motion::of(trajectory, stall_angle, recovery_angle);
        motion.events.extend(trajectory.strains.iter().map(|s| FlightEvent::Strained {
            time: s.time,
            member: s.member,
            load_factor: s.load_factor,
        }));
        motion.events.sort_by(|a, b| a.time().total_cmp(&b.time()));
        motion.events.extend(trajectory.ending.map(|ending| match ending {
            Ending::Landed(landing) => FlightEvent::Touched { time: landing.time, obstacle: landing.obstacle },
            Ending::FoldedUp(fold_up) => {
                FlightEvent::FoldedUp { time: fold_up.time, member: fold_up.member, load_factor: fold_up.load_factor }
            }
        }));

        let numbers = numbers(trajectory, first, last);
        let carried = carried(first, last, numbers.time_aloft, handling.gravity);
        let class = class(trajectory.ending, &motion, &numbers, carried);
        let tip = tip(class, &motion, &numbers, handling, first.position.y);
        debug_assert!(
            !tip.is_some_and(|tip| tip.contradicts(handling.balance.verdict())),
            "{tip:?} for a plane that is {:?}",
            handling.balance.verdict()
        );
        Some(FlightReport { class, events: motion.events, numbers, tip })
    }
}

/// The share of its weight that the air carried on average over a flight of
/// `time` seconds from `first` to `last`: one less the steady downward
/// acceleration, over `gravity`, that takes a stone thrown with the same
/// upward speed from the same height to the same height in the same time.
/// 1 for a steady glide, 0 for a stone without drag, below 0 for a plane
/// that the air pushed down. `None` for a flight without time or gravity.
fn carried(first: &RigidState, last: &RigidState, time: f64, gravity: f64) -> Option<f64> {
    let fallen = first.position.y - last.position.y + first.velocity.y * time;
    (time > 0.0 && gravity > 0.0).then(|| 1.0 - 2.0 * fallen / (time * time * gravity))
}

fn numbers(trajectory: &Trajectory, first: &RigidState, last: &RigidState) -> FlightNumbers {
    // A plane touches with a corner, often a wing tip. Where the flight
    // ended along the hall is where it touched; how far it went sideways is
    // read off its centre of mass.
    let end = trajectory.ending.map_or(last.position, |ending| ending.point());
    let over_floor = |v: DVec3| v.with_y(0.0);
    // The line of the throw: the horizontal direction of the release, or
    // the axis of the hall for a throw straight up or down.
    let along = over_floor(first.velocity);
    let along = if along.length() > STILL { along.normalize() } else { DVec3::X };
    let to_the_right = along.cross(DVec3::Y);
    let path = over_floor(last.position - first.position);
    let top = trajectory
        .samples
        .iter()
        .max_by(|a, b| a.position.y.total_cmp(&b.position.y))
        .map_or(first.position, |state| state.position);
    let lost = top.y - end.y;
    FlightNumbers {
        time_aloft: trajectory.ending.map_or(trajectory.duration(), |ending| ending.time()),
        distance: end.x,
        beside: path.dot(to_the_right),
        flown: path.length(),
        greatest_height: top.y,
        release: Moment::of(first),
        end: Moment::of(last),
        glide_ratio: (lost > 0.0).then(|| over_floor(end - top).length() / lost),
    }
}

/// The order of the rules: what ended the plane or stopped its climb; then
/// what the plane did, the gravest first; then where it ended. A plane that
/// loops, swerves or stalls and then meets a wall is named after what it
/// did: the wall is where that took it, and it is in the events. A dive is
/// read off the path alone ([`FlightClass::Dive`]); `carried` is the share
/// of the weight the air carried ([`carried`]).
fn class(ending: Option<Ending>, motion: &Motion, numbers: &FlightNumbers, carried: Option<f64>) -> FlightClass {
    let surface = match ending {
        Some(Ending::FoldedUp(fold_up)) => return FlightClass::FoldedUp { member: fold_up.member },
        Some(Ending::Landed(landing)) => Some(Surface::of(landing.obstacle)),
        None => None,
    };
    // The roof stops a climb before it becomes anything else.
    if surface == Some(Surface::Roof) {
        return FlightClass::HitCeiling;
    }
    if motion.tumbles > 0 && motion.tumbles >= motion.loops {
        return FlightClass::Tumble { turns: motion.tumbles };
    }
    if motion.loops > 0 {
        return FlightClass::Loop { loops: motion.loops };
    }
    let turn = Angle::from_radians(motion.widest_turn.abs());
    let steepness = -numbers.end.climb.radians();
    let dived = steepness > NOSE_DOWN || (steepness > STEEP && carried.is_some_and(|carried| carried < CARRIED));
    match motion.trouble() {
        Some(Trouble::RolledOver(direction)) => FlightClass::RolledOver { direction },
        Some(Trouble::TurnedAway(direction)) => FlightClass::TurnedAway { direction, turn },
        Some(Trouble::Stalled) => match (motion.stalls, motion.stalled_at_end) {
            (1, false) => FlightClass::StallAndRecovery,
            (1, true) => FlightClass::StallAndDrop,
            (stalls, _) => FlightClass::RepeatedStalls { stalls },
        },
        None => match drifted(numbers) {
            Some(direction) => FlightClass::TurnedAway { direction, turn },
            None if surface == Some(Surface::Wall) => FlightClass::HitWall,
            None if dived => FlightClass::Dive,
            None => FlightClass::Glide,
        },
    }
}

/// What a flight ended on, as far as its class tells it apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Surface {
    Floor,
    Wall,
    Roof,
}

impl Surface {
    /// The surface `obstacle` belongs to. The match names every obstacle,
    /// so a new one does not compile until it has its class (review R16).
    fn of(obstacle: Obstacle) -> Surface {
        match obstacle {
            Obstacle::Floor => Surface::Floor,
            Obstacle::BackWall | Obstacle::FarWall | Obstacle::SideWall => Surface::Wall,
            Obstacle::Roof | Obstacle::RoofBeam => Surface::Roof,
        }
    }
}

/// To which side the flight ended beside the line of the throw, if it ended
/// far beside it.
fn drifted(numbers: &FlightNumbers) -> Option<Sideways> {
    let beside = numbers.beside.abs();
    (beside > DRIFT * numbers.flown && beside > SHORTEST_DRIFT).then(|| Sideways::of(numbers.beside))
}

/// What mends the balance of a plane, if its verdict blames the plane (D26).
/// `None` for a balanced plane, and for one without lift: no weight and no
/// bend of a trailing edge makes a plane glide that nothing lifts.
fn mend(balance: &Balance) -> Option<Tip> {
    balance.stall_angle?;
    match balance.verdict() {
        BalanceVerdict::TailHeavy => Some(Tip::MoveWeightForward),
        BalanceVerdict::NoseHeavy => Some(Tip::BendTrailingEdgeUp),
        BalanceVerdict::Balanced => None,
    }
}

/// The order of the tips is that of D26: the plane before the throw, the
/// speed of the throw before its direction, and last the tip that mends the
/// class in general. Two rules of D36 sit on top:
///
/// - The balance verdict decides for every class. The plane's fault comes
///   first where it explains the class (tail-heavy for a nose that went up,
///   nose-heavy for a dive). A general tip that would move the balance the
///   wrong way ([`Tip::contradicts`]) gives way to the verdict's own mend.
/// - A glide or a dive gets a speed tip only where the plane's own numbers
///   ([`Handling::reach`]) carry a throw at the named speed further than
///   the throw it had: a flight that went far from a throw outside the
///   speeds the plane takes is not sent to fly shorter.
fn tip(class: FlightClass, motion: &Motion, numbers: &FlightNumbers, handling: &Handling, height: f64) -> Option<Tip> {
    let speeds = handling.throw_speeds();
    let release = numbers.release;
    let too_fast = speeds.filter(|speeds| release.speed > speeds.fastest).map(|speeds| speeds.fastest);
    let too_slow = speeds.filter(|speeds| release.speed < speeds.slowest).map(|speeds| speeds.slowest);
    let slower = too_fast.map(|below| Tip::ThrowSlower { below: Some(below) });
    let faster = too_slow.map(|above| Tip::ThrowFaster { above });
    // Further than the flight went, and further than the same numbers carry
    // the throw it had: the point that stands for the plane misses a flight
    // by a few per cent within the speeds the plane takes, and by much more
    // far outside them (D36). A throw whose point goes over the top has no
    // reach of its own.
    let reached =
        handling.reach(release.speed, release.climb, height).map_or(numbers.flown, |reach| reach.max(numbers.flown));
    let further = |speed: &f64| handling.reach(*speed, release.climb, height).is_some_and(|reach| reach > reached);
    let slower_and_further = too_fast.filter(further).map(|below| Tip::ThrowSlower { below: Some(below) });
    let faster_and_further = too_slow.filter(further).map(|above| Tip::ThrowFaster { above });
    let flatter = (release.climb.radians().abs() > STEEP).then_some(Tip::ThrowFlatter);

    let balance = &handling.balance;
    let verdict = balance.verdict();
    let mend = mend(balance);
    let tail_heavy = mend.filter(|tip| *tip == Tip::MoveWeightForward);
    // The tip that mends a class in general: never one against the verdict,
    // and none about the balance of a plane without lift.
    let general = |tip: Tip| match tip {
        Tip::MoveWeightForward | Tip::BendTrailingEdgeUp if balance.stall_angle.is_none() => None,
        tip if tip.contradicts(verdict) => mend,
        tip => Some(tip),
    };
    // Why a flight left the line of the throw: the plane first, then the
    // throw.
    let sideways = || {
        if handling.lopsided() {
            Tip::EvenOutTheSides
        } else if handling.yaw_stability() == YawStability::Diverging {
            Tip::AddFinAtTail
        } else {
            slower.unwrap_or(Tip::ThrowStraighter)
        }
    };
    // Why the nose went up: the plane first, then the throw.
    let nose_up = tail_heavy.or(slower).or(flatter);
    let left_the_line = match motion.trouble() {
        Some(Trouble::RolledOver(_) | Trouble::TurnedAway(_)) => true,
        Some(Trouble::Stalled) => false,
        None => drifted(numbers).is_some(),
    };
    match class {
        // A glide needs no tip unless the plane cannot glide well from any
        // throw, or a throw at another speed carries it further. A glide
        // out of a throw that was too slow began with a fall.
        FlightClass::Glide => mend.or(faster_and_further).or(slower_and_further),
        FlightClass::FoldedUp { .. } => Some(Tip::ThrowSlower { below: too_fast }),
        FlightClass::HitCeiling => Some(flatter.or(slower).unwrap_or(Tip::ThrowFlatter)),
        // A flight that reaches the far wall needs no tip.
        FlightClass::HitWall if left_the_line => Some(sideways()),
        FlightClass::HitWall if numbers.distance < 0.0 => nose_up.or_else(|| general(Tip::ThrowSlower { below: None })),
        FlightClass::HitWall => None,
        FlightClass::Tumble { .. } => nose_up.or_else(|| general(Tip::MoveWeightForward)),
        FlightClass::Loop { .. } => nose_up.or_else(|| general(Tip::ThrowSlower { below: None })),
        FlightClass::RolledOver { .. } | FlightClass::TurnedAway { .. } => Some(sideways()),
        // A plane that stalls from a throw it should take balances too
        // close to its stall angle.
        FlightClass::RepeatedStalls { .. } | FlightClass::StallAndRecovery | FlightClass::StallAndDrop => {
            nose_up.or(faster).or_else(|| general(Tip::MoveWeightForward))
        }
        // The plane first: the verdict's own mend (a nose-heavy plane dives
        // from any throw), and a balanced one that takes no speed gently
        // holds its angle of attack too weakly, which weight in front
        // mends. Then the throw, its speed before its direction: too slow
        // and the plane falls, too fast and it dives out of its climb. A
        // plane that dives from a throw it should take needs more lift.
        FlightClass::Dive => {
            let swings = (verdict == BalanceVerdict::Balanced && speeds.is_none()).then_some(Tip::MoveWeightForward);
            mend.or(swings)
                .or(faster_and_further)
                .or(slower_and_further)
                .or(flatter)
                .or_else(|| general(Tip::BendTrailingEdgeUp))
        }
    }
}
