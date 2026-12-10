//! `paper-cli`: throws a fixture plane or a folded one without graphics and
//! reports the flight.

mod words;

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, ValueEnum};
use paper_flight::flex::{FlexModel, Layers};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{
    AeroParams, BalanceVerdict, Ending, Environment, FlightModel, FlightReport, FoldUp, Handling, Landing,
    MAX_FLIGHT_TIME, PHYSICS_DT, Quantity, Simulation, SimulationError, SpeedRange, ThrowParams, Trajectory,
    YawStability, simulate, simulate_with_structure,
};
use paper_fold::{PlaneGeometry, fixtures, fold, parse_program, shape};
use paper_geom::{Angle, DVec3};
use serde::Serialize;

/// Throw a plane in the simulated hall and print what happened.
#[derive(Debug, Parser)]
#[command(version)]
struct Args {
    /// The hand-made plane to throw.
    #[arg(long, value_enum, default_value_t = Plane::Dart)]
    plane: Plane,
    /// Fold the plane from this fold program (a RON file) instead of taking a hand-made one.
    #[arg(long, conflicts_with_all = ["plane", "folds"])]
    program: Option<PathBuf>,
    /// How often the leading edge of the weighted plate is folded over, 0 to 100.
    #[arg(long, default_value_t = 12, value_parser = clap::value_parser!(u32).range(0..=100))]
    folds: u32,
    /// Speed at release, m/s.
    #[arg(long, default_value_t = ThrowParams::default().speed)]
    speed: f64,
    /// Horizontal direction of the throw, degrees: 0 along the hall, positive to the right.
    #[arg(long, default_value_t = ThrowParams::default().heading.degrees(), allow_negative_numbers = true)]
    heading: f64,
    /// Angle of the velocity above the horizon, degrees.
    #[arg(long, default_value_t = ThrowParams::default().elevation.degrees(), allow_negative_numbers = true)]
    elevation: f64,
    /// Angle of the nose above the velocity at release, degrees.
    #[arg(long, default_value_t = ThrowParams::default().pitch_offset.degrees(), allow_negative_numbers = true)]
    pitch: f64,
    /// Roll to the right at release, degrees.
    #[arg(long, default_value_t = ThrowParams::default().bank.degrees(), allow_negative_numbers = true)]
    bank: f64,
    /// Angle of the nose to the right of the velocity at release, degrees.
    #[arg(long, default_value_t = ThrowParams::default().yaw_offset.degrees(), allow_negative_numbers = true)]
    yaw: f64,
    /// Height of the centre of mass at release, metres.
    #[arg(long, default_value_t = ThrowParams::default().release_height, allow_negative_numbers = true)]
    height: f64,
    /// Stop the flight after this many seconds, at most 600.
    #[arg(long, default_value_t = 60.0)]
    max_time: f64,
    /// Fly the plane as a stiff body: do not check whether the air folds it up.
    #[arg(long)]
    stiff: bool,
    /// Let the paper bend in the air (the flexible plane, loose layers). The
    /// plane folds up where a part turns more than 45° against its fold line
    /// for 40 ms.
    /// The throw screen's switch "Paper bends" flies this.
    #[arg(long, conflicts_with = "stiff")]
    bending: bool,
    /// Write the trajectory to this CSV file.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Write the plane's handling values and the flight report to this JSON file.
    #[arg(long)]
    report: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Plane {
    /// An unfolded A4 sheet.
    FlatSheet,
    /// A 5 cm × 15 cm plate with its leading edge folded over `--folds` times.
    WeightedPlate,
    /// The classic dart from an A4 sheet.
    Dart,
}

fn main() -> ExitCode {
    let args = Args::parse();
    match geometry(&args).and_then(|geometry| run(&args, &geometry)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The plane that the arguments name: folded from the program, or a fixture.
fn geometry(args: &Args) -> Result<PlaneGeometry, String> {
    let Some(path) = &args.program else {
        return Ok(match args.plane {
            Plane::FlatSheet => fixtures::flat_sheet(),
            Plane::WeightedPlate => fixtures::weighted_plate(args.folds),
            Plane::Dart => fixtures::dart(),
        });
    };
    let refused = |reason: String| format!("{}: {reason}", path.display());
    let text = fs::read_to_string(path).map_err(|e| refused(format!("cannot read the file: {e}")))?;
    let program = parse_program(&text).map_err(|e| refused(e.to_string()))?;
    let packet = fold(&program).map_err(|e| refused(e.to_string()))?;
    shape(&packet, &program.shape).map_err(|e| refused(e.to_string()))
}

fn run(args: &Args, geometry: &PlaneGeometry) -> Result<(), String> {
    let model = FlightModel::new(geometry).map_err(|e| e.to_string())?;
    let throw = ThrowParams {
        speed: args.speed,
        heading: Angle::from_degrees(args.heading),
        elevation: Angle::from_degrees(args.elevation),
        pitch_offset: Angle::from_degrees(args.pitch),
        bank: Angle::from_degrees(args.bank),
        yaw_offset: Angle::from_degrees(args.yaw),
        spin: DVec3::ZERO,
        release_height: args.height,
    };
    let com = model.center_of_mass();
    println!(
        "plane:     {}, {:.2} g, centre of mass at x = {:+.1} mm",
        describe(args),
        model.mass() * 1e3,
        com.x * 1e3
    );
    println!(
        "throw:     {:.1} m/s, heading {:.1}°, elevation {:.1}°, pitch {:.1}°, bank {:.1}°, yaw {:.1}°, from {:.2} m",
        args.speed, args.heading, args.elevation, args.pitch, args.bank, args.yaw, args.height
    );
    let (environment, params) = (Environment::default(), AeroParams::default());
    let handling = model.handling(&environment, &params);
    let (trajectory, bent) = if args.stiff {
        (simulate(model, throw, environment, params, args.max_time).map_err(|e| e.to_string())?, None)
    } else if args.bending {
        let flex = FlexModel::new(geometry, structure(geometry, &model)?, Layers::Loose)
            .map_err(|e| format!("the paper's bending cannot be worked out ({e}); leave out --bending"))?;
        let (trajectory, bent) = simulate_bending(flex, throw, environment, params, args.max_time)?;
        (trajectory, Some(bent))
    } else {
        let structure = Arc::new(structure(geometry, &model)?);
        (
            simulate_with_structure(structure, throw, environment, params, args.max_time).map_err(|e| e.to_string())?,
            None,
        )
    };
    println!("{}", summary(&trajectory));
    if let Some(bent) = bent {
        println!("bending:   a part turned up to {:.1}° against its fold line", bent.degrees());
    }
    let report = FlightReport::new(&trajectory, &handling, &params).expect("a trajectory starts with the release");
    print!("{}", words::report(&report));
    print!("{}", words::handling(&handling));
    if let Some(path) = &args.csv {
        write_csv(path, &trajectory).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        println!("trajectory: {} samples written to {}", trajectory.samples.len(), path.display());
    }
    if let Some(path) = &args.report {
        let document = Document::new(describe(args), throw, &handling, &report);
        write_report(path, &document).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        println!("report:    written to {}", path.display());
    }
    Ok(())
}

/// How stiff the plane is, for the stiffness check and for bending paper.
fn structure(geometry: &PlaneGeometry, model: &FlightModel) -> Result<Structure, String> {
    Structure::new(geometry, model, StiffnessParams::default())
        .map_err(|e| format!("the stiffness check cannot be set up ({e}); --stiff flies the plane without it"))
}

/// Flies the bending plane `flex` until it lands, folds up or `max_time`
/// seconds have passed, as `simulate` does a stiff one. Also returns the
/// largest turn of a part against its fold line over the flight.
fn simulate_bending(
    flex: FlexModel,
    throw: ThrowParams,
    environment: Environment,
    params: AeroParams,
    max_time: f64,
) -> Result<(Trajectory, Angle), String> {
    if !(0.0..=MAX_FLIGHT_TIME).contains(&max_time) {
        let error = SimulationError::OutOfRange { quantity: Quantity::MaxTime, value: max_time };
        return Err(error.to_string());
    }
    let flex = Arc::new(flex);
    let mut simulation =
        Simulation::flexible(Arc::clone(&flex), throw, environment, params).map_err(|e| e.to_string())?;
    let turn = |simulation: &Simulation| {
        simulation
            .shape()
            .map_or(0.0, |shape| flex.part_turns(shape).iter().map(|turn| turn.length()).fold(0.0, f64::max))
    };
    let mut samples = vec![*simulation.state()];
    let mut most = turn(&simulation);
    let mut ending = None;
    // Counting steps, as `simulate` does: no step too many or too few.
    for _ in 0..(max_time / PHYSICS_DT).round() as usize {
        ending = simulation.advance();
        samples.push(*simulation.state());
        most = most.max(turn(&simulation));
        if ending.is_some() {
            break;
        }
    }
    let trajectory = Trajectory { sample_interval: PHYSICS_DT, samples, ending, strains: Vec::new() };
    Ok((trajectory, Angle::from_radians(most)))
}

/// What `--report` writes. Lengths are in metres, speeds in m/s, times in
/// seconds, angles in degrees; positions along the plane are `x` in the plane
/// frame of the geometry.
#[derive(Debug, Serialize)]
struct Document<'a> {
    plane: String,
    throw: ThrowParams,
    handling: &'a Handling,
    /// The values that `Handling` derives, for a reader without the library.
    derived: Derived,
    report: &'a FlightReport,
}

#[derive(Debug, Serialize)]
struct Derived {
    balance: BalanceVerdict,
    static_margin: Option<f64>,
    lift_in_use: Option<f64>,
    throw_speeds: Option<SpeedRange>,
    yaw: YawStability,
    lopsided: bool,
}

impl<'a> Document<'a> {
    fn new(plane: String, throw: ThrowParams, handling: &'a Handling, report: &'a FlightReport) -> Self {
        let derived = Derived {
            balance: handling.balance.verdict(),
            static_margin: handling.balance.static_margin(),
            lift_in_use: handling.lift_in_use(),
            throw_speeds: handling.throw_speeds(),
            yaw: handling.yaw_stability(),
            lopsided: handling.lopsided(),
        };
        Document { plane, throw, handling, derived, report }
    }
}

fn write_report(path: &Path, document: &Document) -> io::Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    serde_json::to_writer_pretty(&mut out, document)?;
    writeln!(out)?;
    out.flush()
}

fn describe(args: &Args) -> String {
    if let Some(path) = &args.program {
        return path.file_stem().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
    }
    match args.plane {
        Plane::FlatSheet => "flat sheet".to_owned(),
        Plane::WeightedPlate => format!("weighted plate with {} folds", args.folds),
        Plane::Dart => "dart".to_owned(),
    }
}

fn summary(trajectory: &Trajectory) -> String {
    match trajectory.ending {
        Some(Ending::Landed(Landing { time, point, distance, obstacle })) => {
            format!(
                "landing:   {obstacle} after {time:.2} s, {distance:.2} m from the throw line \
                 (x {:.2}, y {:.2}, z {:+.2} m)",
                point.x, point.y, point.z
            )
        }
        Some(Ending::FoldedUp(FoldUp { time, position, member, load_factor })) => {
            format!(
                "folded up: {} gave way after {time:.2} s under {load_factor:.1} times the weight \
                 (x {:.2}, y {:.2}, z {:+.2} m)",
                words::member(member),
                position.x,
                position.y,
                position.z
            )
        }
        None => {
            let last = trajectory.samples.last().map_or(DVec3::ZERO, |s| s.position);
            let time = (trajectory.samples.len() - 1) as f64 * trajectory.sample_interval;
            format!("no landing within {time:.2} s; last position x {:.2}, y {:.2}, z {:+.2} m", last.x, last.y, last.z)
        }
    }
}

fn write_csv(path: &Path, trajectory: &Trajectory) -> io::Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    writeln!(out, "t,x,y,z,vx,vy,vz,qw,qx,qy,qz,wx,wy,wz")?;
    for (i, s) in trajectory.samples.iter().enumerate() {
        let (p, v, q, w) = (s.position, s.velocity, s.orientation, s.angular_velocity);
        writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            i as f64 * trajectory.sample_interval,
            p.x,
            p.y,
            p.z,
            v.x,
            v.y,
            v.z,
            q.w,
            q.x,
            q.y,
            q.z,
            w.x,
            w.y,
            w.z
        )?;
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_arguments_are_consistent() {
        Args::command().debug_assert();
    }

    fn run_with(arguments: &[&str]) -> Result<(), String> {
        let args = Args::try_parse_from([&["paper-cli"], arguments].concat()).map_err(|e| e.to_string())?;
        run(&args, &fixtures::dart())
    }

    #[test]
    fn numbers_that_cannot_be_flown_give_a_message() {
        assert!(run_with(&["--speed", "nan"]).unwrap_err().contains("the speed is NaN"));
        assert!(run_with(&["--speed", "inf"]).unwrap_err().contains("the speed is inf"));
        assert!(run_with(&["--max-time", "inf"]).unwrap_err().contains("the longest flight time"));
        assert!(run_with(&["--height", "-1"]).unwrap_err().contains("beyond the floor"));
        assert!(run_with(&["--height", "100"]).unwrap_err().contains("beyond the ceiling"));
        assert!(run_with(&["--folds", "4000000000"]).is_err());
        assert_eq!(run_with(&["--max-time", "0.01"]), Ok(()));
    }

    /// The README repeats what `--help` prints. Spaces at the ends of lines do
    /// not count: `clap` writes them, an editor removes them.
    #[test]
    fn the_readme_shows_the_help_text() {
        let without_trailing_spaces = |text: &str| text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n");
        let help = without_trailing_spaces(&Args::command().render_long_help().to_string());
        let readme = without_trailing_spaces(include_str!("../README.md"));
        assert!(readme.contains(help.trim_end()), "README.md must contain the output of --help:\n{help}");
    }

    fn preset(name: &str) -> String {
        format!("{}/../paper-fold/presets/{name}.ron", env!("CARGO_MANIFEST_DIR"))
    }

    /// The report file of a throw of a preset, parsed.
    fn report_of(name: &str, arguments: &[&str]) -> serde_json::Value {
        let (program, file) = (preset(name), std::env::temp_dir().join(format!("paper-cli-{name}.json")));
        let fixed = ["paper-cli", "--program", &program, "--report", file.to_str().unwrap()];
        let args = Args::try_parse_from([&fixed, arguments].concat()).unwrap();
        assert_eq!(run(&args, &geometry(&args).unwrap()), Ok(()));
        let text = fs::read_to_string(&file).unwrap();
        fs::remove_file(&file).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn the_report_file_holds_the_throw_the_handling_and_the_flight() {
        let report = report_of("nakamura_lock", &["--speed", "6", "--elevation", "10"]);
        assert_eq!(report["plane"], "nakamura_lock");
        assert_eq!(report["throw"]["speed"], 6.0);
        assert_eq!(report["throw"]["elevation"], 10.0);
        assert_eq!(report["derived"]["balance"], "Balanced");
        assert_eq!(report["derived"]["yaw"], "Restoring");
        assert!(report["handling"]["balance"]["center_of_mass"].is_f64());
        assert!(report["derived"]["throw_speeds"]["fastest"].as_f64().unwrap() > 5.0);
        assert_eq!(report["report"]["class"], "Glide");
        assert_eq!(report["report"]["tip"], serde_json::Value::Null);
        let events = report["report"]["events"].as_array().unwrap();
        assert_eq!(events.last().unwrap()["Touched"]["obstacle"], "Floor");
        assert!(report["report"]["numbers"]["distance"].as_f64().unwrap() > 6.0);
    }

    #[test]
    fn a_plane_that_folds_up_ends_its_flight_unless_it_is_flown_stiff() {
        let hard = ["--speed", "22", "--elevation", "10"];
        let folded = report_of("heavy_nosed", &hard);
        assert!(folded["report"]["class"]["FoldedUp"].is_object(), "{}", folded["report"]["class"]);
        assert!(folded["report"]["tip"]["ThrowSlower"]["below"].as_f64().unwrap() < 22.0);
        let stiff = report_of("heavy_nosed", &[&hard[..], &["--stiff"]].concat());
        assert!(stiff["report"]["class"]["FoldedUp"].is_null(), "{}", stiff["report"]["class"]);
    }

    /// `--bending` flies the flexible plane: The Basic, which bends most,
    /// folds up at 15 m/s, and the dart bends without folding up. It cannot
    /// be asked for together with `--stiff`.
    #[test]
    fn bending_paper_bends_and_can_fold_up() {
        let fast = ["--speed", "15", "--elevation", "10", "--max-time", "2", "--bending"];
        let bending = report_of("the_basic", &fast);
        assert!(bending["report"]["class"]["FoldedUp"].is_object(), "{}", bending["report"]["class"]);
        let dart = report_of("classic_dart", &["--speed", "8", "--max-time", "2", "--bending"]);
        assert!(dart["report"]["class"]["FoldedUp"].is_null(), "{}", dart["report"]["class"]);
        assert!(Args::try_parse_from(["paper-cli", "--stiff", "--bending"]).is_err());
        assert!(run_with(&["--bending", "--max-time", "inf"]).unwrap_err().contains("the longest flight time"));
    }

    #[test]
    fn a_fold_program_is_folded_and_thrown() {
        let preset = concat!(env!("CARGO_MANIFEST_DIR"), "/../paper-fold/presets/classic_dart.ron");
        let args = Args::try_parse_from(["paper-cli", "--program", preset, "--max-time", "0.01"]).unwrap();
        assert_eq!(describe(&args), "classic_dart");
        let folded = geometry(&args).unwrap();
        assert!(folded.panels().len() > 3);
        assert_eq!(run(&args, &folded), Ok(()));
    }

    #[test]
    fn a_program_that_cannot_be_used_gives_a_message() {
        let with = |path: &str| geometry(&Args::try_parse_from(["paper-cli", "--program", path]).unwrap());
        assert!(with("no/such/file.ron").unwrap_err().contains("no/such/file.ron: cannot read the file"));
        // A file that is not a fold program.
        let readme = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md");
        assert!(with(readme).unwrap_err().starts_with(readme));
        // A program and a hand-made plane exclude each other.
        assert!(Args::try_parse_from(["paper-cli", "--program", "a.ron", "--plane", "dart"]).is_err());
        assert!(Args::try_parse_from(["paper-cli", "--program", "a.ron", "--folds", "3"]).is_err());
    }

    #[test]
    fn negative_angles_parse() {
        let args = Args::try_parse_from(["paper-cli", "--plane", "weighted-plate", "--elevation", "-10"]).unwrap();
        assert_eq!((args.plane, args.elevation), (Plane::WeightedPlate, -10.0));
    }
}
