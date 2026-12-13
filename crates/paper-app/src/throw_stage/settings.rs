//! A throw before it happens: the settings both ways to throw produce (D18
//! "Throwing"), how a held press becomes a speed, the limits of the aim,
//! and the small random errors of a real arm.
//!
//! Everything here is a pure function of its input and a seed.

use paper_flight::{SpeedRange, ThrowParams};
use paper_geom::Angle;

/// The two ways to throw (D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThrowMode {
    /// The pointer aims, holding charges, letting go throws.
    #[default]
    AimAndHold,
    /// Sliders and a button.
    Exact,
}

/// How the paper behaves in the air: the switch "Paper bends" (D73). It is
/// `paper-flight`'s own type, which chooses how a throw flies
/// (`PaperFlight::new`, D68), so the screen hands the switch over as it
/// stands. The screen calls it `Paper`, the word of the switch.
pub use paper_flight::PaperMode as Paper;

/// How stiff the paper is, as a multiple of the stiffness of copy paper of
/// 80 g/m², the defaults of `StiffnessParams`: the slider "Stiffness" of the
/// section "Simulation" (request 186). It scales the bending of the sheet
/// and of its creases alike, so the plane's bending model, the mark "can
/// fold up" and every throw follow it. Kept in memory only, as "Paper
/// bends" is (D73).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaperStiffness {
    /// The factor as a power of two, within [`PaperStiffness::DOUBLINGS`]:
    /// the slider moves evenly between halving and doubling.
    doublings: f64,
}

impl PaperStiffness {
    /// The paper the model is made for.
    pub const COPY_PAPER: PaperStiffness = PaperStiffness { doublings: 0.0 };
    /// From a quarter of copy paper's stiffness to four times it: the
    /// thinnest and the stiffest papers a plane is folded of differ by
    /// about that much (bending stiffness grows with the cube of the
    /// thickness).
    pub const DOUBLINGS: std::ops::RangeInclusive<f64> = -2.0..=2.0;

    /// The stiffness `doublings` powers of two from copy paper, held to
    /// [`PaperStiffness::DOUBLINGS`].
    pub fn from_doublings(doublings: f64) -> PaperStiffness {
        let (low, high) = (*Self::DOUBLINGS.start(), *Self::DOUBLINGS.end());
        PaperStiffness { doublings: if doublings.is_finite() { doublings.clamp(low, high) } else { 0.0 } }
    }

    pub fn doublings(self) -> f64 {
        self.doublings
    }

    /// The factor on copy paper's stiffness.
    pub fn times(self) -> f64 {
        self.doublings.exp2()
    }

    /// The stiffness values of `paper-flight` for this paper: the bending
    /// moduli and the creases scaled by [`PaperStiffness::times`].
    pub fn params(self) -> paper_flight::structure::StiffnessParams {
        let copy = paper_flight::structure::StiffnessParams::default();
        let times = self.times();
        paper_flight::structure::StiffnessParams {
            modulus_machine: copy.modulus_machine * times,
            modulus_cross: copy.modulus_cross * times,
            crease_stiffness: copy.crease_stiffness * times,
            ..copy
        }
    }
}

/// The angles of a throw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReleaseAngles {
    /// Of the velocity above the horizon.
    pub elevation: Angle,
    /// Of the velocity across the hall: positive to the thrower's right.
    pub heading: Angle,
    /// Of the nose above the velocity: the angle of attack at release.
    pub tilt: Angle,
    /// Roll to the right.
    pub bank: Angle,
}

impl Default for ReleaseAngles {
    /// A casual throw: 10° up (research note 08, "Throw parameter ranges and
    /// defaults"), straight down the hall, the nose a little above the
    /// flight direction as in `ThrowParams::default`.
    fn default() -> Self {
        ReleaseAngles {
            elevation: Angle::from_degrees(10.0),
            heading: Angle::ZERO,
            tilt: ThrowParams::default().pitch_offset,
            bank: Angle::ZERO,
        }
    }
}

/// Where a throw by aim and hold points: what the pointer or the arrow keys
/// set. It is the player's and stays as they set it; the values that were
/// really thrown, with the error of the arm, are another thing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    /// Of the velocity above the horizon.
    pub elevation: Angle,
    /// Of the velocity across the hall: positive to the thrower's right.
    pub heading: Angle,
}

impl Default for Aim {
    /// The aim of a casual throw, as in [`ReleaseAngles::default`].
    fn default() -> Self {
        let ReleaseAngles { elevation, heading, .. } = ReleaseAngles::default();
        Aim { elevation, heading }
    }
}

impl Aim {
    /// What the player throws by aim and hold at `speed` (the speed of the
    /// charge, [`Gauge::speed`]), before the error of the arm: this
    /// direction, the nose as far above the path as the flight model's own
    /// throw has it, the wings level. The tilt and bank of the exact fields
    /// are for the exact values only.
    pub fn with(self, speed: f64) -> ThrowSettings {
        let angles = ReleaseAngles { elevation: self.elevation, heading: self.heading, ..ReleaseAngles::default() };
        ThrowSettings { speed, angles }
    }
}

/// Everything the player sets about a throw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThrowSettings {
    /// Metres per second.
    pub speed: f64,
    pub angles: ReleaseAngles,
}

impl ThrowSettings {
    /// The throw as `paper-flight` takes it.
    pub fn params(&self) -> ThrowParams {
        ThrowParams {
            speed: self.speed,
            elevation: self.angles.elevation,
            heading: self.angles.heading,
            pitch_offset: self.angles.tilt,
            bank: self.angles.bank,
            ..ThrowParams::default()
        }
    }
}

/// The fastest throw the screen offers, in m/s: the top of the speed slider
/// and of the charge gauge ([`Strength::Hard`]).
///
/// A temporary limit (request 80, round "hall", 2026-12-11). Bending paper's
/// model does not converge from 27 m/s on: thrown at 30.5 m/s the Classic
/// dart bent 85°, 75° and 71° at the full, half and quarter step and flew a
/// different chaotic path at each. Up to 25 m/s its flight is the same at
/// every step size. Research note 08 proposed 35 m/s and names Blackburn's
/// record throw, about 26.8 m/s, as the fastest release it has a source
/// for, so 25 m/s takes from a player only the throws of a record holder.
/// Stiff paper flies faster throws well, but one top for both papers keeps
/// the switch "Paper bends" a comparison of the paper alone (D73).
pub const FASTEST: f64 = 25.0;

/// The ranges of the exact fields. Speed and angle are the proposal of
/// research note 08 ("Throw parameter ranges and defaults": 2 to 35 m/s,
/// -10° to 90°), with the speed cut to [`FASTEST`]; the note has no range
/// for the other three, so they are wide enough to cover a sloppy release
/// and no wider.
pub mod range {
    use std::ops::RangeInclusive;

    pub const SPEED: RangeInclusive<f64> = 2.0..=super::FASTEST;
    pub const ELEVATION: RangeInclusive<f64> = -10.0..=90.0;
    pub const HEADING: RangeInclusive<f64> = -30.0..=30.0;
    pub const TILT: RangeInclusive<f64> = -10.0..=20.0;
    pub const BANK: RangeInclusive<f64> = -45.0..=45.0;
}

/// A named strength on the charge gauge (D18: toss, firm throw, hard throw).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    Toss,
    Firm,
    Hard,
}

impl Strength {
    pub const ALL: [Strength; 3] = [Strength::Toss, Strength::Firm, Strength::Hard];

    /// Metres per second, from research note 08, "Release speeds":
    /// - toss: a casual glider is thrown at 5 to 6 m/s, and darts fly at 4.1
    ///   to 6.0 m/s on average;
    /// - firm throw: a Basic Dart thrown in a gym flew at 8.4 to 9.5 m/s
    ///   (video analysis);
    /// - hard throw: the fastest throw the screen offers, [`FASTEST`]; the
    ///   note's fastest release, Blackburn's record throw of about 26.8 m/s,
    ///   lies above that temporary limit.
    pub fn speed(self) -> f64 {
        match self {
            Strength::Toss => 5.0,
            Strength::Firm => 9.0,
            Strength::Hard => FASTEST,
        }
    }
}

/// The slowest throw of the gauge for a plane that takes ordinary throws,
/// in m/s: the low end of ordinary flights in research note 08 ("the range
/// over all flights is 3 to 6 m/s").
pub const GENTLEST: f64 = 3.0;
/// The slowest throw any gauge starts at, in m/s: the low end of the exact
/// speed (research note 08 proposes 2 m/s). Slower, the paper drops out of
/// the hand more than it is thrown.
pub const SLOWEST_HAND: f64 = *range::SPEED.start();
/// Seconds a press is held until the gauge is full (D18).
pub const CHARGE_TIME: f64 = 1.2;
/// A press on the plane, or of the space key, that is up within this many
/// seconds throws with the arrow's strength; a longer one charges the
/// gauge on from the arrow's strength, from this moment on (D117).
pub const SHORT_PRESS: f64 = 0.25;

/// How full the charge gauge is: 0 is the gentlest toss, 1 a hard throw.
/// Which speed that is, the plane's [`Gauge`] says.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Charge(f64);

impl Charge {
    pub const EMPTY: Charge = Charge(0.0);
    /// Half the gauge: about a firm throw ([`Gauge`]).
    pub const MIDDLE: Charge = Charge(0.5);
    pub const FULL: Charge = Charge(1.0);

    /// After holding for `seconds`. It fills in [`CHARGE_TIME`] and stays full.
    pub fn after(seconds: f64) -> Charge {
        Charge::EMPTY.raised(seconds)
    }

    /// This charge held on for `seconds` more: it rises at the pace of
    /// [`Charge::after`] and stays full.
    pub fn raised(self, seconds: f64) -> Charge {
        Charge((self.0 + seconds / CHARGE_TIME).clamp(0.0, 1.0))
    }

    /// From 0 to 1.
    pub fn fraction(self) -> f64 {
        self.0
    }
}

/// The speeds of the charge gauge for one plane: from its gentlest toss at
/// the bottom to a hard throw ([`Strength::Hard`]) at the top.
///
/// The gentlest toss follows the plane. Most planes take [`GENTLEST`]; a
/// plane that glides slower than that starts at the slowest speed it
/// glides at, so that holding briefly throws what the plane takes; and no
/// gauge starts below [`SLOWEST_HAND`].
///
/// The speed grows by the same factor for every tenth of the gauge, not by
/// the same amount: the speeds a plane flies well at lie between 4 and 10
/// m/s, and on an even scale from 3 to 25 m/s they would pass in the first
/// third of a second. This way a firm throw is about the middle of the gauge
/// that starts at 3 m/s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gauge {
    gentlest: f64,
}

impl Default for Gauge {
    /// The gauge of a plane that takes ordinary throws.
    fn default() -> Self {
        Gauge { gentlest: GENTLEST }
    }
}

impl Gauge {
    /// The gauge for a plane that takes the release speeds `speeds`
    /// (`Handling::throw_speeds`), or none.
    pub fn for_plane(speeds: Option<&SpeedRange>) -> Gauge {
        let slowest = speeds.map_or(GENTLEST, |speeds| speeds.slowest);
        // `clamp` keeps a NaN; a gauge must not.
        Gauge { gentlest: if slowest.is_finite() { slowest.clamp(SLOWEST_HAND, GENTLEST) } else { GENTLEST } }
    }

    /// The speed of the gentlest toss, in m/s.
    pub fn gentlest(self) -> f64 {
        self.gentlest
    }

    fn span(self) -> f64 {
        Strength::Hard.speed() / self.gentlest
    }

    /// What `charge` throws at, in m/s.
    pub fn speed(self, charge: Charge) -> f64 {
        self.gentlest * self.span().powf(charge.0)
    }

    /// The charge that throws at `speed`, cut to the gauge.
    pub fn charge(self, speed: f64) -> Charge {
        let fraction = (speed / self.gentlest).ln() / self.span().ln();
        Charge(if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 })
    }

    /// Where the mark of `strength` stands.
    pub fn mark(self, strength: Strength) -> Charge {
        self.charge(strength.speed())
    }

    /// The strongest mark `charge` has reached, if any.
    pub fn reached(self, charge: Charge) -> Option<Strength> {
        Strength::ALL.into_iter().rev().find(|mark| self.mark(*mark) <= charge)
    }
}

/// The aim of a throw by aim and hold (D18 "Aim and hold"), set with the
/// throw arrow (D118) or the arrow keys.
pub mod aim {
    use super::*;

    /// The lowest and the highest angle above the horizon. Steeper throws
    /// are for the exact fields.
    pub const LOWEST: f64 = -10.0;
    pub const HIGHEST: f64 = 60.0;
    /// The widest direction to either side, in degrees.
    pub const WIDEST: f64 = 30.0;
    /// Degrees per press of an arrow key.
    pub const KEY_STEP: f64 = 1.0;

    /// `aim` held to the aim's limits: what aim and hold shows and throws
    /// of an angle set steeper or wider by numbers (D118).
    pub fn held(aim: Aim) -> Aim {
        let elevation = aim.elevation.degrees().clamp(LOWEST, HIGHEST);
        let heading = aim.heading.degrees().clamp(-WIDEST, WIDEST);
        if (elevation, heading) == (aim.elevation.degrees(), aim.heading.degrees()) {
            return aim;
        }
        Aim { elevation: Angle::from_degrees(elevation), heading: Angle::from_degrees(heading) }
    }

    /// The aim moved by arrow keys: `right` and `up` count presses, negative
    /// for the other way. It stays inside the aim's limits.
    pub fn nudged(aim: Aim, right: i32, up: i32) -> Aim {
        let elevation = (aim.elevation.degrees() + f64::from(up) * KEY_STEP).clamp(LOWEST, HIGHEST);
        let heading = (aim.heading.degrees() + f64::from(right) * KEY_STEP).clamp(-WIDEST, WIDEST);
        Aim { elevation: Angle::from_degrees(elevation), heading: Angle::from_degrees(heading) }
    }
}

/// A source of random numbers that gives the same numbers for the same
/// seed (SplitMix64), so every throw can be repeated in a test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dice(u64);

impl Dice {
    pub fn seeded(seed: u64) -> Dice {
        Dice(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// From 0 up to, not including, 1.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// From -1 to 1, small values more often than large ones.
    pub fn spread(&mut self) -> f64 {
        self.unit() - self.unit()
    }
}

/// The largest release errors of a throw by aim and hold, in degrees, for
/// the gentlest toss and for a hard throw; between them they grow evenly
/// with the charge (D18: "a harder throw is less exact"). The interface
/// doc quotes these constants; they are stated nowhere else.
///
/// Research note 08 has no measured scatter of a release. It has two
/// figures that bound one: Blackburn threw his record throw, with full
/// force, "within 10° of vertical"; and tuning advice treats a change of 1°
/// as one that matters. The flight tests of `paper-flight` take a release 3°
/// off in yaw and roll as the sloppy case. So the hard bounds stay well
/// inside Blackburn's 10°, and the gentle ones are about the degree that
/// matters.
///
/// [`DIRECTION`](release_error::DIRECTION) bounds the whole error of the direction: the angle between
/// the path the player aimed and the path thrown, whichever way it points.
///
/// No throw has its wings exactly level: the bank is at least the share
/// [`LEAST`](release_error::LEAST) of its bound. A plane whose error grows
/// (`YawStability::Diverging`) shows that from the release on. Released
/// exactly level it flies straight for seconds, until the rounding of the
/// arithmetic tips it to one side, which no hand can do and no player can
/// read.
pub mod release_error {
    pub const DIRECTION: (f64, f64) = (0.5, 4.0);
    pub const BANK: (f64, f64) = (1.0, 6.0);
    /// The smallest bank error, as a share of the largest at the same
    /// charge.
    pub const LEAST: f64 = 0.25;

    /// The largest error at a charge of `fraction`.
    pub fn bound((gentle, hard): (f64, f64), fraction: f64) -> f64 {
        gentle + (hard - gentle) * fraction.clamp(0.0, 1.0)
    }
}

/// What the arm really throws when the player aims at `aim` and holds the
/// press to `charge` on `gauge`: the speed of the charge and the throw of
/// [`Aim::with`], with a small error in direction and bank that grows with
/// the charge. The bank is never zero (see [`release_error`]).
///
/// The error of the direction has a random size up to its bound and points
/// any way, so the path is off by no more than the bound in all. The
/// direction thrown stays inside the ranges of the exact fields, which then
/// show it as it was ([`range::ELEVATION`], [`range::HEADING`]).
///
/// It takes an [`Aim`], never the values of an earlier throw: an error is
/// always added to what the player aimed, so errors cannot add up.
///
/// The error follows from `seed`, the number of throws made so far, and
/// from the aim and the charge themselves. The same actions therefore give
/// the same throw, which tests need; and a person, who never holds the
/// pointer on the same point for the same time twice, gets another error in
/// every session, although each session starts to count at zero.
pub fn released(aim: Aim, charge: Charge, gauge: Gauge, seed: u64) -> ThrowSettings {
    let intended = aim.with(gauge.speed(charge));
    let of_the_hand = [aim.elevation.radians(), aim.heading.radians(), charge.fraction()]
        .into_iter()
        .fold(seed, |mixed, part| mixed.rotate_left(21) ^ part.to_bits());
    let mut dice = Dice::seeded(of_the_hand);
    let direction = release_error::bound(release_error::DIRECTION, charge.fraction());
    let bank = release_error::bound(release_error::BANK, charge.fraction());
    let off = direction * dice.spread().abs();
    let (across, up) = (std::f64::consts::TAU * dice.unit()).sin_cos();
    let within = |degrees: f64, range: std::ops::RangeInclusive<f64>| {
        Angle::from_degrees(degrees.clamp(*range.start(), *range.end()))
    };
    let elevation = within(aim.elevation.degrees() + off * up, range::ELEVATION);
    let heading = within(aim.heading.degrees() + off * across, range::HEADING);
    let lean = dice.spread();
    let lean = (release_error::LEAST + (1.0 - release_error::LEAST) * lean.abs()).copysign(lean);
    let bank = Angle::from_degrees(intended.angles.bank.degrees() + bank * lean);
    ThrowSettings {
        speed: intended.speed,
        angles: ReleaseAngles { elevation, heading, tilt: intended.angles.tilt, bank },
    }
}

/// Which way an error of the arm points: the path to the thrower's left
/// and the wings banked left, or both to the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// The share of its bound that the arm's error has in a usual throw (D77).
/// The bank of [`released`] lies between a quarter of its bound and the
/// whole, half of the throws within 0.47 of it; half the bound is about
/// that.
pub const USUAL_ERROR: f64 = 0.5;

/// `thrown` as a hand usually throws it, off to `side` (D77): the path
/// turned sideways and the wings banked, each by [`USUAL_ERROR`] of the
/// bound of [`release_error`] at the charge of that speed on `gauge`. The
/// test throws of the mark "can fold up" fly it. The error goes sideways,
/// because a path off sideways and banked loads one wing more than the
/// other, which is what folds a plane up; up or down it changes little.
pub fn usually_off(thrown: ThrowSettings, gauge: Gauge, side: Side) -> ThrowSettings {
    let fraction = gauge.charge(thrown.speed).fraction();
    let sign = match side {
        Side::Left => -1.0,
        Side::Right => 1.0,
    };
    let off = |angle: Angle, bound: (f64, f64)| {
        Angle::from_degrees(angle.degrees() + sign * USUAL_ERROR * release_error::bound(bound, fraction))
    };
    let heading = off(thrown.angles.heading, release_error::DIRECTION).degrees();
    let heading = Angle::from_degrees(heading.clamp(*range::HEADING.start(), *range::HEADING.end()));
    let bank = off(thrown.angles.bank, release_error::BANK);
    ThrowSettings { angles: ReleaseAngles { heading, bank, ..thrown.angles }, ..thrown }
}

/// How much the throws of "Throw it 20 times" differ from the one they
/// repeat (D18: "small random changes in speed and angles"): the largest
/// change of the speed as a fraction, and of each angle in degrees. About
/// what a person manages who tries to throw the same way again.
pub mod scatter {
    pub const SPEED: f64 = 0.05;
    pub const DIRECTION: f64 = 3.0;
    pub const TILT: f64 = 2.0;
    pub const BANK: f64 = 4.0;
}

/// Throw number `index` of a series that repeats `base`.
pub fn scattered(base: ThrowSettings, seed: u64, index: usize) -> ThrowSettings {
    let mut dice = Dice::seeded(seed ^ (index as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let off = |angle: Angle, bound: f64, dice: &mut Dice| Angle::from_degrees(angle.degrees() + bound * dice.spread());
    ThrowSettings {
        speed: (base.speed * (1.0 + scatter::SPEED * dice.spread())).max(0.0),
        angles: ReleaseAngles {
            elevation: off(base.angles.elevation, scatter::DIRECTION, &mut dice),
            heading: off(base.angles.heading, scatter::DIRECTION, &mut dice),
            tilt: off(base.angles.tilt, scatter::TILT, &mut dice),
            bank: off(base.angles.bank, scatter::BANK, &mut dice),
        },
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    fn settings(speed: f64) -> ThrowSettings {
        ThrowSettings { speed, angles: ReleaseAngles::default() }
    }

    #[test]
    fn the_gauge_fills_in_its_time_from_a_toss_to_a_hard_throw_and_stays_full() {
        let gauge = Gauge::default();
        assert_eq!(gauge.speed(Charge::after(0.0)), GENTLEST);
        assert!((gauge.speed(Charge::after(CHARGE_TIME)) - Strength::Hard.speed()).abs() < 1e-9);
        assert_eq!(Charge::after(10.0), Charge::FULL, "it stays full");
        assert_eq!(Charge::after(-1.0), Charge::EMPTY);
        let speeds: Vec<f64> = (0..=12).map(|tenth| gauge.speed(Charge::after(f64::from(tenth) * 0.1))).collect();
        assert!(speeds.windows(2).all(|pair| pair[1] > pair[0]), "holding longer throws harder: {speeds:?}");
    }

    /// The gauge starts where the plane starts to glide, within what a
    /// hand throws: never above the ordinary gentlest toss, never below
    /// the slowest release. Its top is a hard throw for every plane.
    #[test]
    fn the_gauge_starts_at_the_slowest_speed_the_plane_glides_at_within_hand_speeds() {
        let takes = |slowest: f64| SpeedRange { slowest, fastest: slowest + 3.0, loops_above: slowest + 6.0 };
        assert_eq!(Gauge::for_plane(None), Gauge::default());
        assert_eq!(Gauge::for_plane(Some(&takes(6.8))).gentlest(), GENTLEST, "a dart: the ordinary toss");
        assert_eq!(Gauge::for_plane(Some(&takes(2.4))).gentlest(), 2.4, "a slow glider: its own slowest speed");
        assert_eq!(Gauge::for_plane(Some(&takes(0.7))).gentlest(), SLOWEST_HAND, "no hand throws slower");
        assert_eq!(Gauge::for_plane(Some(&takes(f64::NAN))), Gauge::default());
        for slowest in [0.7, 2.4, 6.8] {
            let gauge = Gauge::for_plane(Some(&takes(slowest)));
            assert_eq!(gauge.speed(Charge::EMPTY), gauge.gentlest());
            assert!((gauge.speed(Charge::FULL) - Strength::Hard.speed()).abs() < 1e-9);
            let marks = Strength::ALL.map(|mark| gauge.mark(mark));
            assert!(marks.windows(2).all(|pair| pair[0] < pair[1]) && marks[0] > Charge::EMPTY, "{marks:?}");
            for speed in [2.0, 3.0, 5.0, 12.0, 25.0] {
                let back = gauge.speed(gauge.charge(speed));
                assert!((back - speed.max(gauge.gentlest())).abs() < 1e-9, "{speed} m/s on the gauge from {slowest}");
            }
        }
    }

    #[test]
    fn the_three_marks_stand_in_order_and_a_firm_throw_is_about_the_middle() {
        let gauge = Gauge::default();
        let [toss, firm, hard] = Strength::ALL.map(|mark| gauge.mark(mark).fraction());
        assert!(0.0 < toss && toss < firm && firm < hard, "{toss} {firm} {hard}");
        assert!((firm - 0.5).abs() < 0.03 && hard == 1.0, "a firm throw is about the middle: {firm}");
        for mark in Strength::ALL {
            assert!((gauge.speed(gauge.mark(mark)) - mark.speed()).abs() < 1e-9, "a mark stands at its own speed");
        }
        assert_eq!(gauge.reached(Charge::EMPTY), None);
        assert_eq!(gauge.reached(Charge::after(0.55 * CHARGE_TIME)), Some(Strength::Firm));
        assert_eq!(gauge.reached(Charge::FULL), Some(Strength::Hard));
        assert_eq!(gauge.charge(f64::NAN), Charge::EMPTY);
        assert_eq!(gauge.charge(1000.0), Charge::FULL);
    }

    #[test]
    fn arrow_keys_move_the_aim_and_stop_at_its_limits() {
        let start = Aim::default();
        let moved = aim::nudged(start, -3, 2);
        assert!((moved.heading.degrees() + 3.0 * aim::KEY_STEP).abs() < 1e-9);
        assert!((moved.elevation.degrees() - start.elevation.degrees() - 2.0 * aim::KEY_STEP).abs() < 1e-9);
        let far = aim::nudged(start, 1000, -1000);
        assert!(
            (far.heading.degrees() - aim::WIDEST).abs() < 1e-9 && (far.elevation.degrees() - aim::LOWEST).abs() < 1e-9
        );
    }

    #[test]
    fn the_release_error_is_the_same_for_the_same_seed_and_stays_in_its_bounds() {
        let (aim, gauge) = (Aim::default(), Gauge::default());
        assert_eq!(released(aim, Charge::FULL, gauge, 7), released(aim, Charge::FULL, gauge, 7));
        assert_ne!(released(aim, Charge::FULL, gauge, 7), released(aim, Charge::FULL, gauge, 8));
        for (charge, direction, bank) in [(Charge::EMPTY, 0.5, 1.0), (Charge::FULL, 4.0, 6.0)] {
            let mut widest: f64 = 0.0;
            let mut sides = [false; 4];
            for seed in 0..2000 {
                let thrown = released(aim, charge, gauge, seed);
                let intended = aim.with(gauge.speed(charge));
                assert_eq!((thrown.speed, thrown.angles.tilt), (intended.speed, intended.angles.tilt));
                let up = thrown.angles.elevation.degrees() - aim.elevation.degrees();
                let across = thrown.angles.heading.degrees() - aim.heading.degrees();
                // One error in all, whichever way it points.
                let off = up.hypot(across);
                assert!(off <= direction + 1e-9, "seed {seed}: {off}° off");
                sides =
                    [sides[0] || up > 0.0, sides[1] || up < 0.0, sides[2] || across > 0.0, sides[3] || across < 0.0];
                let lean = thrown.angles.bank.degrees().abs();
                assert!((release_error::LEAST * bank..=bank).contains(&lean), "seed {seed}: banked {lean}");
                widest = widest.max(off);
            }
            assert!(widest > 0.9 * direction, "the errors use their range: {widest} of {direction}");
            assert_eq!(sides, [true; 4], "and point every way");
        }
    }

    /// The hand can take a throw a little beyond the edge of the aim, but
    /// the direction thrown stays inside the exact fields' ranges.
    #[test]
    fn the_direction_thrown_stays_inside_the_ranges_of_the_exact_fields() {
        let gauge = Gauge::default();
        let low_right = aim::nudged(Aim::default(), 1000, -1000);
        let low_left = aim::nudged(Aim::default(), -1000, -1000);
        for aim in [low_right, low_left] {
            for seed in 0..500 {
                let thrown = released(aim, Charge::FULL, gauge, seed);
                assert!(range::HEADING.contains(&thrown.angles.heading.degrees()), "{thrown:?}");
                assert!(range::ELEVATION.contains(&thrown.angles.elevation.degrees()), "{thrown:?}");
            }
        }
    }

    /// Every session counts its throws from zero. The error of the first
    /// throw still differs between sessions, because no hand aims and holds
    /// twice in exactly the same way.
    #[test]
    fn the_release_error_differs_with_the_aim_and_the_hold() {
        let (aim, gauge) = (Aim::default(), Gauge::default());
        let first = released(aim, Charge::after(0.6), gauge, 0);
        let held_longer = released(aim, Charge::after(0.61), gauge, 0);
        let a_pixel_aside = Aim { heading: Angle::from_degrees(aim.heading.degrees() + 0.08), ..aim };
        let aimed_aside = released(a_pixel_aside, Charge::after(0.6), gauge, 0);
        let error = |thrown: ThrowSettings, aim: Aim| {
            (thrown.angles.elevation.degrees() - aim.elevation.degrees(), thrown.angles.bank.degrees())
        };
        assert_ne!(error(first, aim), error(held_longer, aim));
        assert_ne!(error(first, aim), error(aimed_aside, a_pixel_aside));
        let again = released(aim, Charge::after(0.6), gauge, 0);
        assert_eq!(first, again, "the same actions, the same");
    }

    /// Two throws with the same aim and the same hold, one after the other,
    /// differ a little: the count of throws is part of the seed. Also the
    /// gentlest toss, and to both sides.
    #[test]
    fn two_throws_with_the_same_aim_differ_slightly_and_none_is_exactly_level() {
        let aim = Aim::default();
        let toss = |throws: u64| released(aim, Charge::EMPTY, Gauge::default(), throws);
        let (first, second) = (toss(0), toss(1));
        assert_ne!(first.angles, second.angles);
        assert_eq!(first.speed, second.speed, "the speed is the charge's");
        assert_eq!(first.speed, GENTLEST);
        let apart = (first.angles.heading.degrees() - second.angles.heading.degrees()).abs();
        assert!(apart <= 2.0 * release_error::DIRECTION.0, "slightly: {apart}° apart");
        let banks: Vec<f64> = (0..200).map(|throws| toss(throws).angles.bank.degrees()).collect();
        assert!(banks.iter().all(|bank| bank.abs() >= release_error::LEAST * release_error::BANK.0), "{banks:?}");
        assert!(banks.iter().any(|bank| *bank > 0.0) && banks.iter().any(|bank| *bank < 0.0), "to both sides");
    }

    #[test]
    fn aim_and_hold_throws_the_aim_at_the_charge_with_the_model_s_tilt_and_level_wings() {
        let aim = Aim { elevation: Angle::from_degrees(22.0), heading: Angle::from_degrees(-4.0) };
        let thrown = aim.with(Strength::Firm.speed());
        assert!((thrown.speed - Strength::Firm.speed()).abs() < 1e-9);
        assert_eq!((thrown.angles.elevation, thrown.angles.heading), (aim.elevation, aim.heading));
        assert_eq!((thrown.angles.tilt, thrown.angles.bank), (ThrowParams::default().pitch_offset, Angle::ZERO));
    }

    #[test]
    fn a_series_scatters_each_throw_a_little_and_the_same_way_every_time() {
        let base = settings(9.0);
        let throws: Vec<ThrowSettings> = (0..20).map(|index| scattered(base, 3, index)).collect();
        assert_eq!(throws, (0..20).map(|index| scattered(base, 3, index)).collect::<Vec<_>>());
        assert_ne!(throws[0], throws[1], "each throw differs");
        for thrown in &throws {
            assert!((thrown.speed / base.speed - 1.0).abs() <= scatter::SPEED);
            assert!((thrown.angles.elevation.degrees() - base.angles.elevation.degrees()).abs() <= scatter::DIRECTION);
            assert!(thrown.angles.heading.degrees().abs() <= scatter::DIRECTION);
            assert!((thrown.angles.tilt.degrees() - base.angles.tilt.degrees()).abs() <= scatter::TILT);
            assert!(thrown.angles.bank.degrees().abs() <= scatter::BANK);
        }
    }

    #[test]
    fn the_settings_become_the_throw_of_the_flight_model() {
        let thrown = ThrowSettings {
            speed: 12.0,
            angles: ReleaseAngles {
                elevation: Angle::from_degrees(30.0),
                heading: Angle::from_degrees(4.0),
                tilt: Angle::from_degrees(3.0),
                bank: Angle::from_degrees(-2.0),
            },
        };
        let params = thrown.params();
        let angles = thrown.angles;
        assert_eq!((params.speed, params.elevation, params.heading), (12.0, angles.elevation, angles.heading));
        assert_eq!((params.pitch_offset, params.bank), (angles.tilt, angles.bank));
        assert_eq!(params.release_height, ThrowParams::default().release_height);
    }
}
