//! `paper-cli`: throws a fixture plane or a folded one without graphics and
//! reports the flight.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use paper_flight::{AeroParams, Environment, FlightModel, Landing, ThrowParams, Trajectory, simulate};
use paper_fold::{PlaneGeometry, fixtures, fold, parse_program, shape};
use paper_geom::{Angle, DVec3};

/// Throw a plane in the simulated hall and print where it lands.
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
    /// Write the trajectory to this CSV file.
    #[arg(long)]
    csv: Option<PathBuf>,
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
    let trajectory = simulate(model, throw, Environment::default(), AeroParams::default(), args.max_time)
        .map_err(|e| e.to_string())?;
    println!("{}", summary(&trajectory));
    if let Some(path) = &args.csv {
        write_csv(path, &trajectory).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        println!("trajectory: {} samples written to {}", trajectory.samples.len(), path.display());
    }
    Ok(())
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
    match trajectory.landing() {
        Some(Landing { time, point, distance, obstacle }) => {
            format!(
                "landing:   {obstacle} after {time:.2} s, {distance:.2} m from the throw line \
                 (x {:.2}, y {:.2}, z {:+.2} m)",
                point.x, point.y, point.z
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
