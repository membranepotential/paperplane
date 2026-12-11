//! The force of the turning air (D103, `docs/flight/model.md`, section 8)
//! against the cases that were held back when it was chosen: drops of a
//! blank sheet with drawn release errors, plates without ends at several
//! moments of inertia, and the preset that sits beside a cliff.
//!
//! Every test prints what it measured; run with `--nocapture` to see it.

mod common;

use std::f64::consts::{PI, TAU};

use common::{energy, open_air, preset};
use paper_flight::{
    AeroParams, Environment, FlightClass, FlightModel, FlightReport, RigidState, ThrowParams, Trajectory, simulate,
};
use paper_fold::{PlaneGeometry, fold, parse_program, shape};
use paper_geom::{Angle, DVec3};

/// A blank sheet `length` metres along the flight and `width` across it, of
/// `grammage` g/m² and 0.1 mm thick: a fold program without a fold, laid
/// as the gallery's blank sheet.
fn sheet(length: f64, width: f64, grammage: f64) -> PlaneGeometry {
    let text = format!(
        "(paper: (size: (width: {width}, height: {length}), grammage: {grammage}, thickness: 0.1), steps: [], \
         shape: (hinges: [], bends: [], orientation: (axis: Free(point: (0.0, 0.0), direction: 90.0), \
         up: TowardViewer)))"
    );
    let program = parse_program(&text).expect("a blank sheet is a fold program");
    shape(&fold(&program).expect("it folds"), &program.shape).expect("it shapes")
}

fn fly(plane: &PlaneGeometry, throw: ThrowParams, environment: Environment, max_time: f64) -> Trajectory {
    let model = FlightModel::new(plane).expect("a sheet can fly");
    simulate(model, throw, environment, AeroParams::default(), max_time).expect("the throws of these tests are valid")
}

/// How often `values` changes its sign, counting only values beyond
/// `threshold`, so that a value that only trembles about zero counts once.
fn reversals(values: impl Iterator<Item = f64>, threshold: f64) -> usize {
    let signs: Vec<bool> = values.filter(|value| value.abs() > threshold).map(|value| value > 0.0).collect();
    signs.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

/// How often the paper's upper face changed between up and down: its normal
/// against the vertical passes ±0.2. One turn-over is two.
fn flips(trajectory: &Trajectory) -> usize {
    reversals(trajectory.samples.iter().map(|state| (state.orientation * DVec3::Y).y), 0.2)
}

/// The generator of the throw screen's dice (SplitMix64), so that a drawn
/// release here is drawn as there.
struct Dice(u64);

impl Dice {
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
    fn spread(&mut self) -> f64 {
        self.unit() - self.unit()
    }
}

/// How a sheet is let go: the three series of the air experiments
/// (`docs/flight/model.md`, section 8). D25 draws errors for throws, not
/// for drops, so the drops take its bounds for the gentlest toss and for
/// the hardest throw.
#[derive(Debug, Clone, Copy)]
enum Series {
    /// At rest; a tilt of up to 0.5° and a bank of 0.25° to 1°.
    Gentle,
    /// At rest; a tilt of up to 4° and a bank of 1.5° to 6°.
    Hard,
    /// As `Hard`, and a hand that lets go: the nose up to 10° up or down
    /// and up to 0.3 m/s along the sheet. These two bounds are the
    /// experiment's assumption, not a measurement.
    Hand,
}

impl Series {
    /// The largest error of the direction and of the bank, degrees: those of
    /// the throw screen's `release_error` (`paper-app`, `throw_stage`).
    fn bounds(self) -> (f64, f64) {
        match self {
            Series::Gentle => (0.5, 1.0),
            Series::Hard | Series::Hand => (4.0, 6.0),
        }
    }

    /// A drop from 2 m with its errors drawn as the throw screen's
    /// `released` draws them: a tilt of random size up to its bound in a
    /// random direction, and a bank between a quarter of its bound and the
    /// whole, to a random side.
    fn drawn(self, dice: &mut Dice) -> ThrowParams {
        /// The smallest bank, as a share of its bound (the throw screen's
        /// `release_error::LEAST`).
        const LEAST: f64 = 0.25;
        let (direction, bank) = self.bounds();
        let off = direction * dice.spread().abs();
        let (across, up) = (TAU * dice.unit()).sin_cos();
        let lean = dice.spread();
        let bank = bank * (LEAST + (1.0 - LEAST) * lean.abs()).copysign(lean);
        let (pitch, speed, heading) = match self {
            Series::Gentle | Series::Hard => (off * up, 0.0, 0.0),
            Series::Hand => (off * up + 10.0 * dice.spread(), 0.3 * dice.unit(), off * across),
        };
        ThrowParams {
            speed,
            heading: Angle::from_degrees(heading),
            elevation: Angle::ZERO,
            pitch_offset: Angle::from_degrees(pitch),
            bank: Angle::from_degrees(bank),
            yaw_offset: Angle::ZERO,
            spin: DVec3::ZERO,
            release_height: 2.0,
        }
    }
}

/// What a drop did: the turn-overs, how far from the point below the
/// release the sheet came down, metres, and the largest rise of its energy
/// above the lowest value it had before, in metres of height. Only the force
/// of D103 can raise the energy (`tests/robustness.rs`): at its factor 1 the
/// energy of these drops never rises, at twice the force it rises by up to
/// 8 mm.
struct Dropped {
    flips: usize,
    away: f64,
    time: f64,
    rise: f64,
}

/// Metres of height: the most a drop's energy may rise above the lowest
/// value it had before. Rounding, against the 8 mm of a doubled force.
const ENERGY_RISE: f64 = 1e-4;

fn dropped(plane: &PlaneGeometry, throw: ThrowParams) -> Dropped {
    let environment = Environment::default();
    let trajectory = fly(plane, throw, environment, 30.0);
    let [first, last] = [trajectory.samples.first(), trajectory.samples.last()].map(|state| state.unwrap().position);
    let model = FlightModel::new(plane).unwrap();
    let weight = model.mass() * environment.gravity;
    let energies = trajectory.samples.iter().map(|state| energy(&model, &environment, state) / weight);
    let (rise, _) = energies
        .fold((0.0, f64::INFINITY), |(rise, lowest): (f64, f64), now| (rise.max(now - lowest), lowest.min(now)));
    Dropped { flips: flips(&trajectory), away: (last - first).with_y(0.0).length(), time: trajectory.duration(), rise }
}

/// The owner's question (request 74): a blank A4 sheet let go from 2 m swings
/// and does not turn over. Twenty drops in each series for the sheet along
/// each of its sides, 120 in all, with drawn errors and a fixed seed per
/// series. Before D103 the experiment's draw turned over in 24 drops and
/// landed beyond 1 m in 29; with it in none (`docs/flight/model.md`,
/// section 8). No drop may turn over. The drops with D25's errors must land
/// within 1 m; the hand's drops are not held to it, because their nose angle
/// and speed are an assumption, and with this seed two of them land at 1.01
/// and 1.04 m (the experiment's draw: at most 0.99 m). The energy of plane
/// and air may not rise by more than `ENERGY_RISE`.
#[test]
fn a_dropped_a4_sheet_swings_down_and_never_turns_over() {
    const DROPS: usize = 20;
    let ways = [("along 297 mm", sheet(0.297, 0.21, 80.0)), ("along 210 mm", sheet(0.21, 0.297, 80.0))];
    let series = [(Series::Gentle, 0xD103_0001), (Series::Hard, 0xD103_0002), (Series::Hand, 0xD103_0003)];
    let cases: Vec<(&str, &PlaneGeometry, Series, u64)> =
        ways.iter().flat_map(|(way, plane)| series.map(|(kind, seed)| (*way, plane, kind, seed))).collect();
    let results: Vec<Vec<Dropped>> = std::thread::scope(|scope| {
        let runs: Vec<_> = cases
            .iter()
            .map(|&(_, plane, kind, seed)| {
                scope.spawn(move || {
                    let mut dice = Dice(seed);
                    (0..DROPS).map(|_| dropped(plane, kind.drawn(&mut dice))).collect()
                })
            })
            .collect();
        runs.into_iter().map(|run| run.join().expect("a drop flies")).collect()
    });
    let failed: Vec<String> = cases
        .iter()
        .zip(&results)
        .filter_map(|((way, _, kind, _), drops)| {
            let turned = drops.iter().filter(|drop| drop.flips >= 2).count();
            let beyond = drops.iter().filter(|drop| drop.away > 1.0).count();
            let held_to_a_metre = !matches!(kind, Series::Hand);
            let mean = |of: fn(&Dropped) -> f64| drops.iter().map(of).sum::<f64>() / drops.len() as f64;
            let most = |of: fn(&Dropped) -> f64| drops.iter().map(of).fold(0.0, f64::max);
            let away: Vec<String> = drops.iter().map(|drop| format!("{:.2}", drop.away)).collect();
            eprintln!(
                "A4 {way}, {kind:?}: {turned} of {DROPS} turn over, mean {:.2} s, {:.2} m away (furthest {:.2} m), \
                 {beyond} beyond 1 m; energy rose by up to {:.2} mm of height; away {}",
                mean(|drop| drop.time),
                mean(|drop| drop.away),
                most(|drop| drop.away),
                1000.0 * most(|drop| drop.rise),
                away.join(" ")
            );
            let rise = most(|drop| drop.rise);
            (turned > 0 || held_to_a_metre && beyond > 0 || rise > ENERGY_RISE).then(|| {
                format!("A4 {way}, {kind:?}: {turned} turn over, {beyond} beyond 1 m, energy rose by {rise:.1e} m")
            })
        })
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

/// How a plate without ends falls after its first second.
#[derive(Debug, PartialEq)]
enum Fall {
    /// It turns over at least one and a half times about its span, mostly
    /// one way.
    Tumbles,
    /// It turns over less than once and swings back and forth at least
    /// twice.
    Flutters,
    /// Anything else.
    Other,
}

fn fall(trajectory: &Trajectory) -> Fall {
    let dt = trajectory.sample_interval;
    let after: Vec<&RigidState> = trajectory.samples.iter().skip((1.0 / dt).round() as usize).collect();
    let turns = after.iter().map(|state| state.angular_velocity.z * dt).sum::<f64>().abs() / TAU;
    let pitch_reversals = reversals(after.iter().map(|state| state.angular_velocity.z), 0.5);
    let swings = reversals(after.iter().map(|state| state.velocity.x), 0.05)
        .max(reversals(after.iter().map(|state| state.velocity.z), 0.05));
    if turns >= 1.5 && pitch_reversals as f64 <= (0.3 * turns).max(2.0) {
        Fall::Tumbles
    } else if turns < 1.0 && swings >= 2 {
        Fall::Flutters
    } else {
        Fall::Other
    }
}

/// A plate 50 mm by 1 m, aspect ratio 20, whose paper gives it the moment of
/// inertia `inertia` without dimension of Andersen, Pesavento and Wang
/// (2005): `I* = 8 σ / (3π ρ c)` with `σ` its mass per area and `c` its
/// chord.
fn plate_without_ends(inertia: f64) -> PlaneGeometry {
    const CHORD: f64 = 0.05;
    let grammage = inertia * 3.0 * PI * Environment::default().air_density * CHORD / 8.0 * 1000.0;
    sheet(CHORD, 1.0, grammage)
}

/// Li and others (2022): plates of a moment of inertia of about 0.2 flutter
/// (theirs in water), plates of about 2 tumble (paper in air). The model's
/// plates without ends, dropped at rest from 14 m with the nose 10° up,
/// flutter at 0.16 and 0.19 and tumble at 0.27, 0.30, 1.0 and 2.2, with
/// D103 as before it. At 0.48 the model's plate flutters over the top
/// without turning over, also before D103, so the test leaves it out (the
/// doc, D13, known limit 7).
#[test]
fn plates_without_ends_flutter_when_light_and_tumble_when_heavy() {
    let cases = [
        (0.16, Fall::Flutters),
        (0.19, Fall::Flutters),
        (0.27, Fall::Tumbles),
        (0.30, Fall::Tumbles),
        (1.0, Fall::Tumbles),
        (2.2, Fall::Tumbles),
    ];
    let drop = ThrowParams {
        speed: 0.0,
        pitch_offset: Angle::from_degrees(10.0),
        release_height: 14.0,
        ..ThrowParams::default()
    };
    std::thread::scope(|scope| {
        for (inertia, expected) in &cases {
            scope.spawn(move || {
                let trajectory = fly(&plate_without_ends(*inertia), drop, open_air(), 21.0);
                let fall = fall(&trajectory);
                eprintln!("plate without ends, I* {inertia}: {fall:?}, {} flips", flips(&trajectory));
                assert_eq!(&fall, expected, "I* {inertia}");
            });
        }
    });
}

/// `front_four` thrown 10° up at 6 m/s is three times faster than the
/// speeds it takes (2.2 to 2.7 m/s): it rears up and stalls. Where it then
/// lands jumps with the speed (before D103 from +2.4 m at 5.7 m/s to behind
/// the thrower at 6.2 m/s; with it from 6.1 m to 3.4 m between 5.9 and
/// 6.0 m/s), so a distance pinned at one speed guards nothing. What holds
/// over the whole band, and what the report's tip "throw slower" rests on:
/// every throw stalls, once or more, and the plane comes down in front of
/// the thrower. Before D103 the throws from 6.3 m/s on tumbled and landed
/// 2.6 to 3.1 m behind the thrower, which this test would have caught.
#[test]
fn front_four_stalls_and_lands_in_front_at_every_speed_from_5_5_to_6_5() {
    let plane = preset("front_four");
    let model = FlightModel::new(&plane).unwrap();
    let (environment, params) = (Environment::default(), AeroParams::default());
    let handling = model.handling(&environment, &params);
    for tenths in 55..=65 {
        let speed = f64::from(tenths) / 10.0;
        let throw = ThrowParams { speed, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() };
        let trajectory = simulate(model.clone(), throw, environment, params, 60.0).unwrap();
        let class = FlightReport::new(&trajectory, &handling, &params).expect("a report").class;
        let distance = trajectory.landing().expect("it lands").distance;
        eprintln!("front_four at {speed} m/s: {class:?}, lands at {distance:+.2} m");
        let stalled = matches!(class, FlightClass::StallAndRecovery | FlightClass::RepeatedStalls { .. });
        assert!(stalled && distance > 0.0, "{speed} m/s: {class:?} at {distance:+.2} m");
    }
}
