//! The command line, as `clap` parses it, and its translation into one
//! [`Request`]. `clap` refuses what cannot be combined (`--program` with
//! `--plane` or `--folds`, `--stiff` with `--bending`, `--export-fold` with
//! any option of a flight) and a fold count out of range; everything else
//! becomes a field of the request.
//!
//! The doc comments of [`Args`] are the text of `--help`, and the README
//! repeats it (a test compares them).

use std::path::PathBuf;

use std::path::Path;

use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{ArgGroup, Parser, ValueEnum};
use paper_flight::{PaperMode, ThrowParams};
use paper_fold::Preset;
use paper_geom::{Angle, DVec3};

use crate::request::{Destination, Fixture, FlightRequest, FoldExport, FoldSource, Paper, PlaneSource, Request};

/// Throw a plane in the simulated hall and print what happened, or write the
/// crease pattern of a folded plane as a FOLD file.
#[derive(Debug, Parser)]
#[command(
    version,
    // The options of a flight, which `--export-fold` does not take.
    group(ArgGroup::new("flight").multiple(true).args([
        "plane", "folds", "speed", "heading", "elevation", "pitch", "bank", "yaw", "height", "max_time", "stiff",
        "bending", "csv", "report",
    ])),
    // The planes that have a crease pattern.
    group(ArgGroup::new("folded").args(["preset", "program"])),
)]
pub struct Args {
    /// The hand-made plane to throw.
    #[arg(long, value_enum, default_value_t = Plane::Dart)]
    plane: Plane,
    /// Fold the plane from this fold program (a RON file) instead of taking a hand-made one.
    #[arg(long, conflicts_with_all = ["plane", "folds"])]
    program: Option<PathBuf>,
    /// Take this plane that ships with the game, folded from its fold program, instead of a hand-made one.
    #[arg(long, value_parser = preset_parser(), conflicts_with_all = ["plane", "folds"])]
    preset: Option<Preset>,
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
    /// How stiff the paper is, in times 80 g/m² copy paper, as the throw
    /// screen's slider "Stiffness" sets it: both bending moduli and the
    /// creases scale alike.
    #[arg(long, default_value_t = 1.0, value_parser = positive, conflicts_with = "stiff")]
    stiffness: f64,
    /// Write the trajectory to this CSV file.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Write the plane's handling values and the flight report to this JSON file.
    #[arg(long)]
    report: Option<PathBuf>,
    /// Do not throw the plane. Fold the plane of --preset or --program and
    /// write its crease pattern as a FOLD file (version 1.2) to this path, or
    /// to standard output if the path is "-". The options of a throw are not
    /// allowed with it.
    #[arg(long, value_name = "PATH", requires = "folded", conflicts_with = "flight")]
    export_fold: Option<PathBuf>,
}

/// A finite number above zero, for `--stiffness`.
fn positive(text: &str) -> Result<f64, String> {
    let value: f64 = text.parse().map_err(|_| format!("{text} is not a number"))?;
    (value.is_finite() && value > 0.0).then_some(value).ok_or_else(|| format!("{text} is not above zero"))
}

/// The values of `--preset`: the names of the preset files.
fn preset_parser() -> impl TypedValueParser<Value = Preset> {
    PossibleValuesParser::new(Preset::ALL.map(Preset::id))
        .map(|id| Preset::from_id(&id).expect("clap accepts only the names of presets"))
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
        let folded = match (args.preset, args.program) {
            (Some(preset), _) => Some(FoldSource::Preset(preset)),
            (None, Some(path)) => Some(FoldSource::Program(path)),
            (None, None) => None,
        };
        if let Some(path) = args.export_fold {
            let source = folded.expect("clap requires --preset or --program with --export-fold");
            let to = if path == Path::new("-") { Destination::Stdout } else { Destination::File(path) };
            return Request::ExportFold(FoldExport { source, to });
        }
        let plane = match (folded, args.plane) {
            (Some(source), _) => PlaneSource::Folded(source),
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
            (false, true) => Paper::Screen { mode: PaperMode::Bending, stiffness: args.stiffness },
            (false, false) => Paper::Screen { mode: PaperMode::Stiff, stiffness: args.stiffness },
        };
        Request::Fly(FlightRequest { plane, throw, paper, max_time: args.max_time, csv: args.csv, report: args.report })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn request(arguments: &[&str]) -> Result<Request, clap::Error> {
        Args::try_parse_from([&["paper-cli"], arguments].concat()).map(Request::from)
    }

    /// The request, which must be a flight.
    fn flight(arguments: &[&str]) -> Result<FlightRequest, clap::Error> {
        request(arguments).map(|request| match request {
            Request::Fly(flight) => flight,
            Request::ExportFold(export) => panic!("{arguments:?} export {export:?}"),
        })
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
        let request = flight(&[]).unwrap();
        assert_eq!(request.plane, PlaneSource::Fixture(Fixture::Dart));
        assert_eq!(request.throw, ThrowParams::default());
        let copy_paper = Paper::Screen { mode: PaperMode::Stiff, stiffness: 1.0 };
        assert_eq!((request.paper, request.max_time), (copy_paper, 60.0));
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
        let request = flight(&options).unwrap();
        let throw = request.throw;
        assert_eq!((throw.speed, throw.heading.degrees(), throw.elevation.degrees()), (7.5, -2.0, -10.0));
        assert_eq!((throw.pitch_offset.degrees(), throw.bank.degrees(), throw.yaw_offset.degrees()), (4.0, 3.0, -1.5));
        assert_eq!((throw.release_height, throw.spin, request.max_time), (2.5, DVec3::ZERO, 12.0));
        // A negative speed or time reaches `paper-flight`, which explains the range.
        assert_eq!(flight(&["--speed", "-1"]).unwrap().throw.speed, -1.0);
        assert_eq!(flight(&["--max-time", "-1"]).unwrap().max_time, -1.0);
    }

    /// `--plane` picks a fixture; `--folds` counts only for the weighted
    /// plate and must lie in 0 to 100; `--program` names the file instead.
    #[test]
    fn the_plane_comes_from_plane_folds_or_program() {
        let plane = |arguments: &[&str]| flight(arguments).map(|request| request.plane);
        assert_eq!(plane(&["--plane", "flat-sheet"]).unwrap(), PlaneSource::Fixture(Fixture::FlatSheet));
        assert_eq!(
            plane(&["--plane", "weighted-plate"]).unwrap(),
            PlaneSource::Fixture(Fixture::WeightedPlate { folds: 12 })
        );
        let six = plane(&["--plane", "weighted-plate", "--folds", "6"]).unwrap();
        assert_eq!(six, PlaneSource::Fixture(Fixture::WeightedPlate { folds: 6 }));
        assert_eq!(plane(&["--plane", "dart", "--folds", "6"]).unwrap(), PlaneSource::Fixture(Fixture::Dart));
        assert_eq!(plane(&["--program", "a.ron"]).unwrap(), PlaneSource::Folded(FoldSource::Program("a.ron".into())));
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
        assert_eq!(flight(&["--stiff"]).unwrap().paper, Paper::Rigid);
        assert_eq!(flight(&["--bending"]).unwrap().paper, Paper::Screen { mode: PaperMode::Bending, stiffness: 1.0 });
        let soft = Paper::Screen { mode: PaperMode::Bending, stiffness: 0.25 };
        assert_eq!(flight(&["--bending", "--stiffness", "0.25"]).unwrap().paper, soft);
        assert!(flight(&["--stiffness", "0"]).is_err() && flight(&["--stiff", "--stiffness", "2"]).is_err());
        let both = flight(&["--stiff", "--bending"]).unwrap_err();
        assert_eq!(both.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    /// `--csv` and `--report` name the files to write.
    #[test]
    fn csv_and_report_name_the_files() {
        let request = flight(&["--csv", "out/flight.csv", "--report", "flight.json"]).unwrap();
        assert_eq!(request.csv, Some(PathBuf::from("out/flight.csv")));
        assert_eq!(request.report, Some(PathBuf::from("flight.json")));
    }

    /// `--preset` names a plane that ships with the game, as a plane to throw.
    #[test]
    fn a_preset_is_a_plane_to_throw() {
        let plane = flight(&["--preset", "the_basic"]).unwrap().plane;
        assert_eq!(plane, PlaneSource::Folded(FoldSource::Preset(Preset::TheBasic)));
        assert_eq!(flight(&["--preset", "boat"]).unwrap_err().kind(), clap::error::ErrorKind::InvalidValue);
        for both in
            [&["--preset", "the_basic", "--program", "a.ron"][..], &["--preset", "the_basic", "--plane", "dart"]]
        {
            assert_eq!(flight(both).unwrap_err().kind(), clap::error::ErrorKind::ArgumentConflict, "{both:?}");
        }
    }

    /// `--export-fold` makes the request an export of a preset or a program
    /// file, to a file or, with "-", to standard output.
    #[test]
    fn export_fold_asks_for_the_crease_pattern_of_a_folded_plane() {
        let export = |arguments: &[&str]| match request(arguments).unwrap() {
            Request::ExportFold(export) => export,
            Request::Fly(flight) => panic!("{arguments:?} fly {flight:?}"),
        };
        let preset = FoldSource::Preset(Preset::ClassicDart);
        let to_file = export(&["--preset", "classic_dart", "--export-fold", "dart.fold"]);
        assert_eq!(to_file, FoldExport { source: preset.clone(), to: Destination::File("dart.fold".into()) });
        let to_stdout = export(&["--program", "a.ron", "--export-fold", "-"]);
        assert_eq!(to_stdout, FoldExport { source: FoldSource::Program("a.ron".into()), to: Destination::Stdout });
    }

    /// A fixture has no crease pattern, and the options of a throw mean
    /// nothing to an export: `clap` refuses both.
    #[test]
    fn export_fold_refuses_fixtures_and_the_options_of_a_throw() {
        let refused = |arguments: &[&str]| request(arguments).unwrap_err().kind();
        let (conflict, missing) =
            (clap::error::ErrorKind::ArgumentConflict, clap::error::ErrorKind::MissingRequiredArgument);
        assert_eq!(refused(&["--export-fold", "x.fold"]), missing);
        assert_eq!(refused(&["--plane", "dart", "--export-fold", "x.fold"]), conflict);
        for throw_only in
            [&["--speed", "3"][..], &["--stiff"], &["--max-time", "1"], &["--csv", "a.csv"], &["--report", "r.json"]]
        {
            let arguments = [&["--preset", "the_basic", "--export-fold", "x.fold"][..], throw_only].concat();
            assert_eq!(refused(&arguments), conflict, "{arguments:?}");
        }
    }

    /// `--help` and `--version` stop parsing with the text to print.
    #[test]
    fn help_and_version_print_and_stop() {
        assert_eq!(flight(&["--help"]).unwrap_err().kind(), clap::error::ErrorKind::DisplayHelp);
        assert_eq!(flight(&["-V"]).unwrap_err().kind(), clap::error::ErrorKind::DisplayVersion);
    }
}
