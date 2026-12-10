//! A throw before it happens: the settings both ways to throw produce (D18
//! "Throwing"), how a held press becomes a speed, how a pointer position
//! becomes an aim, and the small random errors of a real arm.
//!
//! Everything here is a pure function of its input and a seed.

use egui::{Pos2, Rect};
use paper_flight::ThrowParams;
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
    /// What the player throws by aim and hold with `charge`, before the
    /// error of the arm: this direction at the speed of the charge, the
    /// nose as far above the path as the flight model's own throw has it,
    /// the wings level. The tilt and bank of the exact fields are for the
    /// exact values only.
    pub fn with(self, charge: Charge) -> ThrowSettings {
        let angles = ReleaseAngles { elevation: self.elevation, heading: self.heading, ..ReleaseAngles::default() };
        ThrowSettings { speed: charge.speed(), angles }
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

/// The ranges of the exact fields. Speed and angle are the proposal of
/// research note 08 ("Throw parameter ranges and defaults": 2 to 35 m/s,
/// -10° to 90°); the note has no range for the other three, so they are wide
/// enough to cover a sloppy release and no wider.
pub mod range {
    use std::ops::RangeInclusive;

    pub const SPEED: RangeInclusive<f64> = 2.0..=35.0;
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
    /// - hard throw: Blackburn's record throw, about 26.8 m/s, the fastest
    ///   release the note has a source for.
    pub fn speed(self) -> f64 {
        match self {
            Strength::Toss => 5.0,
            Strength::Firm => 9.0,
            Strength::Hard => 27.0,
        }
    }

    /// Where the mark stands on the gauge.
    pub fn charge(self) -> Charge {
        Charge::for_speed(self.speed())
    }
}

/// The slowest throw of the gauge, in m/s: the low end of ordinary flights
/// in research note 08 ("the range over all flights is 3 to 6 m/s").
pub const GENTLEST: f64 = 3.0;
/// Seconds a press is held until the gauge is full (D18).
pub const CHARGE_TIME: f64 = 1.2;

/// How full the charge gauge is: 0 is the gentlest toss, 1 a hard throw.
///
/// The speed grows by the same factor for every tenth of the gauge, not by
/// the same amount: the speeds a plane flies well at lie between 4 and 10
/// m/s, and on an even scale from 3 to 27 m/s they would pass in the first
/// third of a second. This way a firm throw is the middle of the gauge.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Charge(f64);

impl Charge {
    pub const EMPTY: Charge = Charge(0.0);
    pub const FULL: Charge = Charge(1.0);

    /// After holding for `seconds`. It fills in [`CHARGE_TIME`] and stays full.
    pub fn after(seconds: f64) -> Charge {
        Charge((seconds / CHARGE_TIME).clamp(0.0, 1.0))
    }

    /// The charge that throws at `speed`, cut to the gauge.
    pub fn for_speed(speed: f64) -> Charge {
        let fraction = (speed / GENTLEST).ln() / (Strength::Hard.speed() / GENTLEST).ln();
        Charge(if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 })
    }

    /// From 0 to 1.
    pub fn fraction(self) -> f64 {
        self.0
    }

    /// Metres per second.
    pub fn speed(self) -> f64 {
        GENTLEST * (Strength::Hard.speed() / GENTLEST).powf(self.0)
    }

    /// The strongest mark the charge has reached, if any.
    pub fn reached(self) -> Option<Strength> {
        Strength::ALL.into_iter().rev().find(|mark| mark.charge() <= self)
    }
}

/// The aim of the pointer in the 3D view (D18 "Aim and hold"): up and down
/// set the angle above the horizon, left and right the direction.
pub mod aim {
    use super::*;

    /// The angle above the horizon at the bottom, in the middle and at the
    /// top of the view. The middle is the throw a paper plane likes, and
    /// the lower half of the view spreads the flat throws around it, where
    /// a degree matters (research note 08). Steeper throws than the top are
    /// for the exact fields.
    pub const LOWEST: f64 = -10.0;
    pub const MIDDLE: f64 = 10.0;
    pub const HIGHEST: f64 = 60.0;
    /// The direction at the left and right edges of the view, in degrees.
    pub const WIDEST: f64 = 30.0;
    /// Within this many degrees of straight, the aim is straight: no hand
    /// holds a pointer on one exact column of pixels.
    pub const STRAIGHT_WITHIN: f64 = 1.0;
    /// Degrees per press of an arrow key.
    pub const KEY_STEP: f64 = 1.0;

    /// The aim of a pointer at `pos` in a view `view`. A pointer beside the
    /// view aims as at the view's edge.
    pub fn at(pos: Pos2, view: Rect) -> Aim {
        let across = f64::from(((pos.x - view.left()) / view.width().max(1.0)).clamp(0.0, 1.0));
        let up = f64::from(((view.bottom() - pos.y) / view.height().max(1.0)).clamp(0.0, 1.0));
        let heading = (across * 2.0 - 1.0) * WIDEST;
        let heading = if heading.abs() <= STRAIGHT_WITHIN { 0.0 } else { heading };
        let elevation = match up < 0.5 {
            true => LOWEST + up * 2.0 * (MIDDLE - LOWEST),
            false => MIDDLE + (up - 0.5) * 2.0 * (HIGHEST - MIDDLE),
        };
        Aim { elevation: Angle::from_degrees(elevation), heading: Angle::from_degrees(heading) }
    }

    /// The aim moved by arrow keys: `right` and `up` count presses, negative
    /// for the other way. It stays inside what the pointer can reach.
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
/// with the charge (D18: "a harder throw is less exact").
///
/// Research note 08 has no measured scatter of a release. It has two
/// figures that bound one: Blackburn threw his record throw, with full
/// force, "within 10° of vertical"; and tuning advice treats a change of 1°
/// as one that matters. The flight tests of `paper-flight` take a release 3°
/// off in yaw and roll as the sloppy case. So a hard throw errs by up to 4°
/// in direction and 6° in bank, well inside Blackburn's 10°, and a toss by
/// up to half a degree and one degree.
pub mod release_error {
    pub const DIRECTION: (f64, f64) = (0.5, 4.0);
    pub const BANK: (f64, f64) = (1.0, 6.0);

    /// The largest error at a charge of `fraction`.
    pub fn bound((gentle, hard): (f64, f64), fraction: f64) -> f64 {
        gentle + (hard - gentle) * fraction.clamp(0.0, 1.0)
    }
}

/// What the arm really throws when the player aims `intended` with `charge`:
/// the same speed and tilt, with a small error in direction and bank that
/// grows with the charge.
///
/// The error follows from `seed`, the number of throws made so far, and
/// from the aim and the charge themselves. The same actions therefore give
/// the same throw, which tests need; and a person, who never holds the
/// pointer on the same point for the same time twice, gets another error in
/// every session, although each session starts to count at zero.
pub fn released(intended: ThrowSettings, charge: Charge, seed: u64) -> ThrowSettings {
    let of_the_hand = [intended.angles.elevation.radians(), intended.angles.heading.radians(), charge.fraction()]
        .into_iter()
        .fold(seed, |mixed, part| mixed.rotate_left(21) ^ part.to_bits());
    let mut dice = Dice::seeded(of_the_hand);
    let direction = release_error::bound(release_error::DIRECTION, charge.fraction());
    let bank = release_error::bound(release_error::BANK, charge.fraction());
    let off = |angle: Angle, bound: f64, dice: &mut Dice| Angle::from_degrees(angle.degrees() + bound * dice.spread());
    ThrowSettings {
        speed: intended.speed,
        angles: ReleaseAngles {
            elevation: off(intended.angles.elevation, direction, &mut dice),
            heading: off(intended.angles.heading, direction, &mut dice),
            tilt: intended.angles.tilt,
            bank: off(intended.angles.bank, bank, &mut dice),
        },
    }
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
    use egui::pos2;

    use super::*;

    fn settings(speed: f64) -> ThrowSettings {
        ThrowSettings { speed, angles: ReleaseAngles::default() }
    }

    #[test]
    fn the_gauge_fills_in_its_time_from_a_toss_to_a_hard_throw_and_stays_full() {
        assert_eq!(Charge::after(0.0).speed(), GENTLEST);
        assert!((Charge::after(CHARGE_TIME).speed() - Strength::Hard.speed()).abs() < 1e-9);
        assert_eq!(Charge::after(10.0), Charge::FULL, "it stays full");
        assert_eq!(Charge::after(-1.0), Charge::EMPTY);
        let speeds: Vec<f64> = (0..=12).map(|tenth| Charge::after(f64::from(tenth) * 0.1).speed()).collect();
        assert!(speeds.windows(2).all(|pair| pair[1] > pair[0]), "holding longer throws harder: {speeds:?}");
    }

    #[test]
    fn the_three_marks_stand_in_order_and_a_firm_throw_is_the_middle() {
        let [toss, firm, hard] = Strength::ALL.map(|mark| mark.charge().fraction());
        assert!(0.0 < toss && toss < firm && firm < hard, "{toss} {firm} {hard}");
        assert!((firm - 0.5).abs() < 1e-9 && hard == 1.0);
        for mark in Strength::ALL {
            assert!((mark.charge().speed() - mark.speed()).abs() < 1e-9, "a mark stands at its own speed");
        }
        assert_eq!(Charge::EMPTY.reached(), None);
        assert_eq!(Charge::after(0.5 * CHARGE_TIME).reached(), Some(Strength::Firm));
        assert_eq!(Charge::FULL.reached(), Some(Strength::Hard));
        assert_eq!(Charge::for_speed(f64::NAN), Charge::EMPTY);
        assert_eq!(Charge::for_speed(1000.0), Charge::FULL);
    }

    #[test]
    fn the_pointer_aims_up_and_down_and_left_and_right() {
        let view = Rect::from_min_max(pos2(100.0, 50.0), pos2(900.0, 650.0));
        let at = |pos: Pos2, view: Rect| {
            let aim = aim::at(pos, view);
            (aim.elevation, aim.heading)
        };
        let (low, left) = at(view.left_bottom(), view);
        let (high, right) = at(view.right_top(), view);
        let near = |angle: Angle, degrees: f64| (angle.degrees() - degrees).abs() < 1e-9;
        assert!(near(low, aim::LOWEST) && near(high, aim::HIGHEST), "{low:?} {high:?}");
        assert!(near(left, -aim::WIDEST) && near(right, aim::WIDEST), "{left:?} {right:?}");
        let (middle, straight) = at(view.center() + egui::vec2(5.0, 0.0), view);
        assert_eq!(straight, Angle::ZERO, "near the middle the aim is straight");
        assert!(near(middle, aim::MIDDLE), "the middle of the view is a flat throw: {middle:?}");
        let (flat, _) = at(view.center() + egui::vec2(0.0, 75.0), view);
        let (steep, _) = at(view.center() - egui::vec2(0.0, 75.0), view);
        assert!(near(flat, 5.0) && near(steep, 22.5), "flat throws have more room: {flat:?} {steep:?}");
        let (beyond, _) = at(pos2(500.0, -400.0), view);
        assert!(near(beyond, aim::HIGHEST), "a pointer beside the view aims as at its edge");
        let (nan, _) = at(pos2(500.0, 300.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(0.0, 0.0)));
        assert!(nan.degrees().is_finite(), "a view without size still aims");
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
        let intended = settings(9.0);
        assert_eq!(released(intended, Charge::FULL, 7), released(intended, Charge::FULL, 7));
        assert_ne!(released(intended, Charge::FULL, 7), released(intended, Charge::FULL, 8));
        for (charge, direction, bank) in [(Charge::EMPTY, 0.5, 1.0), (Charge::FULL, 4.0, 6.0)] {
            let mut widest: f64 = 0.0;
            for seed in 0..2000 {
                let thrown = released(intended, charge, seed);
                assert_eq!((thrown.speed, thrown.angles.tilt), (intended.speed, intended.angles.tilt));
                let up = (thrown.angles.elevation.degrees() - intended.angles.elevation.degrees()).abs();
                let across = thrown.angles.heading.degrees().abs();
                assert!(up <= direction && across <= direction, "seed {seed}: {up} {across}");
                assert!(thrown.angles.bank.degrees().abs() <= bank, "seed {seed}");
                widest = widest.max(up);
            }
            assert!(widest > 0.7 * direction, "the errors use their range: {widest} of {direction}");
        }
    }

    /// Every session counts its throws from zero. The error of the first
    /// throw still differs between sessions, because no hand aims and holds
    /// twice in exactly the same way.
    #[test]
    fn the_release_error_differs_with_the_aim_and_the_hold() {
        let aim = Aim::default();
        let first = released(aim.with(Charge::after(0.6)), Charge::after(0.6), 0);
        let held_longer = released(aim.with(Charge::after(0.61)), Charge::after(0.61), 0);
        let a_pixel_aside = Aim { heading: Angle::from_degrees(aim.heading.degrees() + 0.08), ..aim };
        let aimed_aside = released(a_pixel_aside.with(Charge::after(0.6)), Charge::after(0.6), 0);
        let error = |thrown: ThrowSettings, aim: Aim| {
            (thrown.angles.elevation.degrees() - aim.elevation.degrees(), thrown.angles.bank.degrees())
        };
        assert_ne!(error(first, aim), error(held_longer, aim));
        assert_ne!(error(first, aim), error(aimed_aside, a_pixel_aside));
        assert_eq!(first, released(aim.with(Charge::after(0.6)), Charge::after(0.6), 0), "the same actions, the same");
    }

    #[test]
    fn aim_and_hold_throws_the_aim_at_the_charge_with_the_model_s_tilt_and_level_wings() {
        let aim = Aim { elevation: Angle::from_degrees(22.0), heading: Angle::from_degrees(-4.0) };
        let thrown = aim.with(Strength::Firm.charge());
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
