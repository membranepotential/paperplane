//! The flight report over grids of simulated throws. Two rules that must
//! hold for every throw: the class follows from the path alone and does not
//! flip for a small change of the throw (decision D36), and no tip moves
//! the balance against the balance verdict (D26, D36).

mod common;

use common::corpus_planes;
use paper_flight::{
    AeroParams, Environment, FlightClass, FlightModel, FlightReport, Handling, ThrowParams, Tip, Trajectory, simulate,
};
use paper_geom::Angle;

/// A flight of the sweep is cut off after this many seconds; every throw
/// lands well before.
const MAX_TIME: f64 = 15.0;
/// A flight of the grid of [`no_tip_over_a_grid_of_throws_contradicts_the_balance_verdict`]
/// is cut off sooner: a flight cut off has a report and a tip all the same,
/// and the grid has more than 5000 throws.
const GRID_TIME: f64 = 3.0;

/// The throw speeds of the sweep of the presets, m/s: from a throw too slow
/// for every preset to one too fast for every preset, in steps of 0.05.
const SWEEP: (f64, f64, f64) = (3.0, 15.0, 0.05);
/// The sweep throws 10° above the horizon, as `tests/corpus_flights.rs`.
const SWEEP_ELEVATION: f64 = 10.0;

/// Two throws whose distance, time aloft and end angle agree within these
/// tolerances fly the same path for every purpose of the report: a
/// centimetre, ten physics steps, a tenth of a degree.
const SAME_DISTANCE: f64 = 0.01;
const SAME_TIME: f64 = 0.005;
const SAME_END: f64 = 0.1;

/// The bounds of D36, as the doc states them: the end of the path steeper
/// than 30° with less than half the weight carried, or steeper than 60°.
const STEEP: f64 = 30.0;
const CARRIED: f64 = 0.5;
const NOSE_DOWN: f64 = 60.0;

/// What the report and the path say about one throw.
struct Thrown {
    speed: f64,
    report: FlightReport,
    /// The share of the weight that the air carried, worked out here from
    /// the path as D36 defines it.
    carried: f64,
}

impl Thrown {
    /// Whether the path dived by the bounds of D36, read off the path.
    fn path_dived(&self) -> bool {
        let steepness = -self.report.numbers.end.climb.degrees();
        steepness > NOSE_DOWN || (steepness > STEEP && self.carried < CARRIED)
    }

    /// Whether `self` and `other` fly the same path within the tolerances.
    fn same_path(&self, other: &Thrown) -> bool {
        let (a, b) = (&self.report.numbers, &other.report.numbers);
        (a.flown - b.flown).abs() < SAME_DISTANCE
            && (a.time_aloft - b.time_aloft).abs() < SAME_TIME
            && (a.end.climb.degrees() - b.end.climb.degrees()).abs() < SAME_END
    }
}

/// The plane thrown, flown for at most `max_time` seconds.
fn throw(model: &FlightModel, handling: &Handling, throw: ThrowParams, max_time: f64) -> Thrown {
    let environment = Environment::default();
    let trajectory: Trajectory = simulate(model.clone(), throw, environment, AeroParams::default(), max_time)
        .unwrap_or_else(|error| panic!("{throw:?}: {error}"));
    let report = FlightReport::new(&trajectory, handling, &AeroParams::default()).expect("a flight with samples");
    let (first, last) = (trajectory.samples[0], *trajectory.samples.last().expect("a release"));
    let time = report.numbers.time_aloft;
    let fallen = first.position.y - last.position.y + first.velocity.y * time;
    let carried = 1.0 - 2.0 * fallen / (time * time * environment.gravity);
    Thrown { speed: throw.speed, report, carried }
}

/// Runs `each` for every corpus plane in parallel, with its model and
/// handling values.
fn per_plane<T: Send>(presets_only: bool, each: impl Fn(&str, &FlightModel, &Handling) -> T + Sync) -> Vec<T> {
    let planes: Vec<_> = corpus_planes().into_iter().filter(|plane| plane.preset || !presets_only).collect();
    std::thread::scope(|scope| {
        let each = &each;
        let handles: Vec<_> = planes
            .iter()
            .map(|plane| {
                scope.spawn(move || {
                    let model = FlightModel::new(&plane.geometry).expect("the corpus planes fly");
                    let handling = model.handling(&Environment::default(), &AeroParams::default());
                    each(&plane.name, &model, &handling)
                })
            })
            .collect();
        handles.into_iter().map(|handle| handle.join().expect("a flight panicked")).collect()
    })
}

/// D36. Each preset thrown at every speed of [`SWEEP`]. Between neighbours
/// the class may change from glide to dive or back only where the path
/// crosses a bound of D36 (its end angle, the share of the weight carried),
/// and no class changes between two throws that fly the same path. Before
/// D36 the classic dart flipped from glide to dive between 8.70 and 8.75
/// m/s, where the speeds it takes end and the path changes by nothing.
#[test]
fn the_class_of_a_preset_flight_changes_only_where_its_path_does() {
    let (from, to, step) = SWEEP;
    let speeds: Vec<f64> = (0..=((to - from) / step).round() as usize).map(|k| from + step * k as f64).collect();
    let flips = per_plane(true, |name, model, handling| {
        let at = |speed: f64| {
            let params =
                ThrowParams { speed, elevation: Angle::from_degrees(SWEEP_ELEVATION), ..ThrowParams::default() };
            throw(model, handling, params, MAX_TIME)
        };
        // A few threads per plane: eight presets alone keep few cores busy.
        let thrown: Vec<Thrown> = std::thread::scope(|scope| {
            let handles: Vec<_> = speeds
                .chunks(speeds.len().div_ceil(4))
                .map(|chunk| scope.spawn(|| chunk.iter().map(|&speed| at(speed)).collect::<Vec<_>>()))
                .collect();
            handles.into_iter().flat_map(|handle| handle.join().expect("a flight panicked")).collect()
        });
        let mut flips = 0;
        for pair in thrown.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let (from, to) = (a.report.class, b.report.class);
            if from == to {
                continue;
            }
            let at = format!("{name} {:.2} to {:.2} m/s: {from:?} to {to:?}", a.speed, b.speed);
            assert!(!a.same_path(b), "{at} on the same path");
            let glide_or_dive = |class| matches!(class, FlightClass::Glide | FlightClass::Dive);
            if glide_or_dive(from) && glide_or_dive(to) {
                assert_ne!(a.path_dived(), b.path_dived(), "{at} where the path crosses no bound of D36");
                flips += 1;
            }
        }
        flips
    });
    eprintln!("{} flips between glide and dive over the sweep, each at a bound of D36", flips.iter().sum::<usize>());
}

/// D26 and D36: the verdict decides. Every corpus plane thrown at 8 speeds,
/// 5 elevations and 3 angles of the nose to the path: no tip moves weight
/// forward on a nose-heavy plane or bends the trailing edge up on a
/// tail-heavy one ([`Tip::contradicts`] says which tip contradicts which
/// verdict).
#[test]
fn no_tip_over_a_grid_of_throws_contradicts_the_balance_verdict() {
    const SPEEDS: [f64; 8] = [2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 15.0, 20.0];
    const ELEVATIONS: [f64; 5] = [-20.0, 0.0, 10.0, 25.0, 45.0];
    const PITCHES: [f64; 3] = [0.0, 5.0, 15.0];
    let found = per_plane(false, |name, model, handling| {
        let verdict = handling.balance.verdict();
        let mut contradictions = Vec::new();
        for speed in SPEEDS {
            for elevation in ELEVATIONS {
                for pitch in PITCHES {
                    let params = ThrowParams {
                        speed,
                        elevation: Angle::from_degrees(elevation),
                        pitch_offset: Angle::from_degrees(pitch),
                        ..ThrowParams::default()
                    };
                    let report = throw(model, handling, params, GRID_TIME).report;
                    if report.tip.is_some_and(|tip: Tip| tip.contradicts(verdict)) {
                        contradictions.push(format!(
                            "{name} {speed} m/s {elevation}° pitch {pitch}°: {:?} for a {verdict:?} plane",
                            report.tip
                        ));
                    }
                }
            }
        }
        contradictions
    });
    let found: Vec<String> = found.into_iter().flatten().collect();
    assert!(found.is_empty(), "{} tips contradict the verdict:\n{}", found.len(), found.join("\n"));
}
