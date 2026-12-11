//! The command line, as `clap` parses it, and its translation into one
//! [`Request`]. `clap` refuses what cannot be combined (`--program` with
//! `--plane` or `--folds`, `--stiff` with `--bending`) and a fold count out
//! of range; everything else becomes a field of the request.
//!
//! The doc comments of [`Args`] are the text of `--help`, and the README
//! repeats it (a test compares them).

use std::path::PathBuf;

use clap::{Parser, ValueEnum};
use paper_flight::{PaperMode, ThrowParams};
use paper_geom::{Angle, DVec3};

use crate::request::{Fixture, Paper, PlaneSource, Request};

/// Throw a plane in the simulated hall and print what happened.
#[derive(Debug, Parser)]
#[command(version)]
pub struct Args {
    /// The hand-made plane to throw.
    #[arg(long, value_enum, default_value_t = Plane::Dart)]
    plane: Plane,
    /// Fold the plane from this fold program (a RON file) instead of taking a hand-made one.
    #[arg(long, conflicts_with_all = ["plane", "folds"])]
    program: Option<PathBuf>,
    /// How often the leading edge of the weighted plate is folded over, 0 to 100.
    #[arg(long, default_value_t = 12, value_parser = clap::value_parser!(u32).range(0..=100), allow_negative_numbers = true)]
    folds: u32,
    /// Speed at release, m/s.
    #[arg(long, default_value_t = ThrowParams::default().speed, allow_negative_numbers = true)]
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
    #[arg(long, default_value_t = 60.0, allow_negative_numbers = true)]
    max_time: f64,
    /// Fly the plane as a stiff body that never folds up. Without this option
    /// and without --bending the plane flies as the throw screen's stiff paper:
    /// a stiff body that folds up where a part of its bending model turns more
    /// than 45° against its fold line for 40 ms.
    #[arg(long)]
    stiff: bool,
    /// Let the paper bend in the air (the flexible plane, loose layers), as the
    /// throw screen's switch "Paper bends" does. The plane folds up where a part
    /// turns more than 45° against its fold line for 40 ms.
    #[arg(long, conflicts_with = "stiff")]
    bending: bool,
    /// Write the trajectory to this CSV file.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Write the plane's handling values and the flight report to this JSON file.
    #[arg(long)]
    report: Option<PathBuf>,
}

/// The values of `--plane`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Plane {
    /// An unfolded A4 sheet.
    FlatSheet,
    /// A 5 cm × 15 cm plate with its leading edge folded over `--folds` times.
    WeightedPlate,
    /// The classic dart from an A4 sheet.
    Dart,
}

impl From<Args> for Request {
    fn from(args: Args) -> Request {
        let plane = match (args.program, args.plane) {
            (Some(path), _) => PlaneSource::Program(path),
            (None, Plane::FlatSheet) => PlaneSource::Fixture(Fixture::FlatSheet),
            (None, Plane::WeightedPlate) => PlaneSource::Fixture(Fixture::WeightedPlate { folds: args.folds }),
            (None, Plane::Dart) => PlaneSource::Fixture(Fixture::Dart),
        };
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
        let paper = match (args.stiff, args.bending) {
            (true, _) => Paper::Rigid,
            (false, true) => Paper::Screen(PaperMode::Bending),
            (false, false) => Paper::Screen(PaperMode::Stiff),
        };
        Request { plane, throw, paper, max_time: args.max_time, csv: args.csv, report: args.report }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn request(arguments: &[&str]) -> Result<Request, clap::Error> {
        Args::try_parse_from([&["paper-cli"], arguments].concat()).map(Request::from)
    }

    #[test]
    fn the_arguments_are_consistent() {
        Args::command().debug_assert();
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

    /// Without options the tool throws the dart as `paper-flight` throws by
    /// default, on the throw screen's stiff paper, which can fold up, for at
    /// most 60 s, and writes no file.
    #[test]
    fn without_options_the_dart_is_thrown_by_default() {
        let request = request(&[]).unwrap();
        assert_eq!(request.plane, PlaneSource::Fixture(Fixture::Dart));
        assert_eq!(request.throw, ThrowParams::default());
        assert_eq!((request.paper, request.max_time), (Paper::Screen(PaperMode::Stiff), 60.0));
        assert_eq!((request.csv, request.report), (None, None));
    }

    /// `--speed`, `--heading`, `--elevation`, `--pitch`, `--bank`, `--yaw`,
    /// `--height` and `--max-time` each land in their own field, in the unit
    /// of the option. Negative numbers are numbers, not options.
    #[test]
    fn each_number_lands_in_its_field() {
        let options = [
            "--speed",
            "7.5",
            "--heading",
            "-2",
            "--elevation",
            "-10",
            "--pitch",
            "4",
            "--bank",
            "3",
            "--yaw",
            "-1.5",
            "--height",
            "2.5",
            "--max-time",
            "12",
        ];
        let request = request(&options).unwrap();
        let throw = request.throw;
        assert_eq!((throw.speed, throw.heading.degrees(), throw.elevation.degrees()), (7.5, -2.0, -10.0));
        assert_eq!((throw.pitch_offset.degrees(), throw.bank.degrees(), throw.yaw_offset.degrees()), (4.0, 3.0, -1.5));
        assert_eq!((throw.release_height, throw.spin, request.max_time), (2.5, DVec3::ZERO, 12.0));
        // A negative speed or time reaches `paper-flight`, which explains the range.
        assert_eq!(self::request(&["--speed", "-1"]).unwrap().throw.speed, -1.0);
        assert_eq!(self::request(&["--max-time", "-1"]).unwrap().max_time, -1.0);
    }

    /// `--plane` picks a fixture; `--folds` counts only for the weighted
    /// plate and must lie in 0 to 100; `--program` names the file instead.
    #[test]
    fn the_plane_comes_from_plane_folds_or_program() {
        let plane = |arguments: &[&str]| request(arguments).map(|request| request.plane);
        assert_eq!(plane(&["--plane", "flat-sheet"]).unwrap(), PlaneSource::Fixture(Fixture::FlatSheet));
        assert_eq!(
            plane(&["--plane", "weighted-plate"]).unwrap(),
            PlaneSource::Fixture(Fixture::WeightedPlate { folds: 12 })
        );
        let six = plane(&["--plane", "weighted-plate", "--folds", "6"]).unwrap();
        assert_eq!(six, PlaneSource::Fixture(Fixture::WeightedPlate { folds: 6 }));
        assert_eq!(plane(&["--plane", "dart", "--folds", "6"]).unwrap(), PlaneSource::Fixture(Fixture::Dart));
        assert_eq!(plane(&["--program", "a.ron"]).unwrap(), PlaneSource::Program("a.ron".into()));
        for wrong in [&["--folds", "101"][..], &["--folds", "-1"]] {
            assert_eq!(plane(wrong).unwrap_err().kind(), clap::error::ErrorKind::ValueValidation, "{wrong:?}");
        }
        assert_eq!(plane(&["--plane", "boat"]).unwrap_err().kind(), clap::error::ErrorKind::InvalidValue);
        for both in [&["--program", "a.ron", "--plane", "dart"][..], &["--program", "a.ron", "--folds", "3"]] {
            assert_eq!(plane(both).unwrap_err().kind(), clap::error::ErrorKind::ArgumentConflict, "{both:?}");
        }
    }

    /// `--stiff` and `--bending` choose how the paper behaves, and exclude
    /// each other.
    #[test]
    fn stiff_and_bending_choose_the_paper() {
        assert_eq!(request(&["--stiff"]).unwrap().paper, Paper::Rigid);
        assert_eq!(request(&["--bending"]).unwrap().paper, Paper::Screen(PaperMode::Bending));
        let both = request(&["--stiff", "--bending"]).unwrap_err();
        assert_eq!(both.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    /// `--csv` and `--report` name the files to write.
    #[test]
    fn csv_and_report_name_the_files() {
        let request = request(&["--csv", "out/flight.csv", "--report", "flight.json"]).unwrap();
        assert_eq!(request.csv, Some(PathBuf::from("out/flight.csv")));
        assert_eq!(request.report, Some(PathBuf::from("flight.json")));
    }

    /// `--help` and `--version` stop parsing with the text to print.
    #[test]
    fn help_and_version_print_and_stop() {
        assert_eq!(request(&["--help"]).unwrap_err().kind(), clap::error::ErrorKind::DisplayHelp);
        assert_eq!(request(&["-V"]).unwrap_err().kind(), clap::error::ErrorKind::DisplayVersion);
    }
}
