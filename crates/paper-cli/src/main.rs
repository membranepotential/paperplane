//! `paper-cli`: throws a fixture plane or a folded one without graphics and
//! reports the flight, or writes the crease pattern of a folded plane as a
//! FOLD file.
//!
//! The command line becomes one [`Request`] ([`args`]); [`flight`] gets the
//! plane and flies it; [`words`] makes the lines of text and [`files`] the
//! files. Only [`run`] prints, in the order the work is done, so the lines
//! about the plane and the throw stand even when the flight is refused.

mod args;
mod error;
mod files;
mod flight;
mod request;
mod words;

use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::Parser;
use paper_flight::FlightModel;

use crate::error::Error;
use crate::request::{Destination, FlightRequest, FoldExport, Request};

fn main() -> ExitCode {
    match run(&args::Args::parse().into()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Does what `request` asks and prints each result as soon as it is known.
fn run(request: &Request) -> Result<(), Error> {
    match request {
        Request::Fly(request) => fly(request),
        Request::ExportFold(export) => export_fold(export),
    }
}

/// Folds the plane and writes its crease pattern to the destination.
fn export_fold(export: &FoldExport) -> Result<(), Error> {
    let text = flight::crease_pattern(&export.source)?;
    match &export.to {
        Destination::Stdout => io::stdout().write_all(text.as_bytes()).map_err(Error::Stdout),
        Destination::File(path) => {
            fs::write(path, text).map_err(|error| Error::Write { path: path.clone(), error })?;
            println!("{}", words::fold_written(path));
            Ok(())
        }
    }
}

/// Throws the plane and prints the flight.
fn fly(request: &FlightRequest) -> Result<(), Error> {
    let geometry = flight::geometry(&request.plane)?;
    let model = FlightModel::new(&geometry).map_err(Error::Model)?;
    println!("{}", words::plane(&request.plane.name(), &model));
    println!("{}", words::throw(&request.throw));
    let flight = flight::fly(&geometry, model, request)?;
    print!("{}", words::flight(&flight));
    if let Some(path) = &request.csv {
        files::write_csv(path, &flight.trajectory).map_err(|error| Error::Write { path: path.clone(), error })?;
        println!("{}", words::csv_written(flight.trajectory.samples.len(), path));
    }
    if let Some(path) = &request.report {
        files::write_report(path, request.plane.name(), request.throw, &flight)
            .map_err(|error| Error::Write { path: path.clone(), error })?;
        println!("{}", words::report_written(path));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn request(arguments: &[&str]) -> Request {
        args::Args::try_parse_from([&["paper-cli"], arguments].concat()).unwrap().into()
    }

    fn run_with(arguments: &[&str]) -> Result<(), String> {
        run(&request(arguments)).map_err(|error| error.to_string())
    }

    #[test]
    fn numbers_that_cannot_be_flown_give_a_message() {
        assert!(run_with(&["--speed", "nan"]).unwrap_err().contains("the speed is NaN"));
        assert!(run_with(&["--speed", "inf"]).unwrap_err().contains("the speed is inf"));
        assert!(run_with(&["--speed", "-1"]).unwrap_err().contains("the speed is -1; it must be 0 to 60 m/s"));
        assert!(run_with(&["--max-time", "inf"]).unwrap_err().contains("the longest flight time"));
        assert!(run_with(&["--max-time", "-1", "--stiff"]).unwrap_err().contains("the longest flight time"));
        assert!(run_with(&["--height", "-1"]).unwrap_err().contains("beyond the floor"));
        assert!(run_with(&["--height", "100"]).unwrap_err().contains("beyond the roof"));
        assert_eq!(run_with(&["--max-time", "0.01"]), Ok(()));
    }

    fn preset(name: &str) -> String {
        format!("{}/../paper-fold/presets/{name}.ron", env!("CARGO_MANIFEST_DIR"))
    }

    /// The report file of a throw of a preset, parsed. Each call writes a
    /// file of its own, as tests run side by side.
    fn report_of(name: &str, arguments: &[&str]) -> serde_json::Value {
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        let call = CALLS.fetch_add(1, Ordering::Relaxed);
        let file = std::env::temp_dir().join(format!("paper-cli-{}-{call}-{name}.json", std::process::id()));
        let program = preset(name);
        let fixed = ["--program", &program, "--report", file.to_str().unwrap()];
        assert_eq!(run_with(&[&fixed, arguments].concat()), Ok(()));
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

    /// `--csv` writes a header and one row per sample, starting at release.
    #[test]
    fn the_csv_file_has_one_row_per_sample() {
        let file = std::env::temp_dir().join(format!("paper-cli-{}.csv", std::process::id()));
        assert_eq!(run_with(&["--max-time", "0.01", "--csv", file.to_str().unwrap()]), Ok(()));
        let text = fs::read_to_string(&file).unwrap();
        fs::remove_file(&file).unwrap();
        let rows: Vec<&str> = text.lines().collect();
        assert_eq!(rows[0], "t,x,y,z,vx,vy,vz,qw,qx,qy,qz,wx,wy,wz");
        // 0.01 s in steps of 0.5 ms: the release and 20 steps.
        assert_eq!(rows.len(), 1 + 21);
        assert!(rows[1].starts_with("0,0,1.8,0,"), "{}", rows[1]);
        assert!(rows.iter().all(|row| row.split(',').count() == 14));
    }

    #[test]
    fn a_file_that_cannot_be_written_gives_a_message() {
        let error = run_with(&["--max-time", "0.01", "--report", "/no/such/folder/flight.json"]).unwrap_err();
        assert!(error.starts_with("cannot write /no/such/folder/flight.json: "), "{error}");
    }

    /// The Basic thrown at 25 m/s folds up on the throw screen's stiff paper
    /// (D68), and gets the tip to throw slower. With `--stiff` it does not.
    #[test]
    fn a_plane_that_folds_up_ends_its_flight_unless_it_is_flown_stiff() {
        let hard = ["--speed", "25", "--elevation", "10"];
        let folded = report_of("the_basic", &hard);
        assert!(folded["report"]["class"]["FoldedUp"].is_object(), "{}", folded["report"]["class"]);
        assert!(folded["report"]["tip"]["ThrowSlower"].is_object(), "{}", folded["report"]["tip"]);
        let stiff = report_of("the_basic", &[&hard[..], &["--stiff"]].concat());
        assert!(stiff["report"]["class"]["FoldedUp"].is_null(), "{}", stiff["report"]["class"]);
    }

    /// `--bending` flies the flexible plane: The Basic, which bends most,
    /// folds up at 15 m/s, and the dart bends without folding up. A flight
    /// time without end is refused as for stiff paper.
    #[test]
    fn bending_paper_bends_and_can_fold_up() {
        let fast = ["--speed", "15", "--elevation", "10", "--max-time", "2", "--bending"];
        let bending = report_of("the_basic", &fast);
        assert!(bending["report"]["class"]["FoldedUp"].is_object(), "{}", bending["report"]["class"]);
        let dart = report_of("classic_dart", &["--speed", "8", "--max-time", "2", "--bending"]);
        assert!(dart["report"]["class"]["FoldedUp"].is_null(), "{}", dart["report"]["class"]);
        assert!(run_with(&["--bending", "--max-time", "inf"]).unwrap_err().contains("the longest flight time"));
    }

    #[test]
    fn a_fold_program_is_folded_and_thrown() {
        let arguments = ["--program", &preset("classic_dart"), "--max-time", "0.01"];
        let Request::Fly(flight_request) = request(&arguments) else { panic!("a flight is asked for") };
        assert_eq!(flight_request.plane.name(), "classic_dart");
        assert!(flight::geometry(&flight_request.plane).unwrap().panels().len() > 3);
        assert_eq!(run_with(&arguments), Ok(()));
    }

    #[test]
    fn a_program_that_cannot_be_used_gives_a_message() {
        let with = |path: &str| run_with(&["--program", path]).unwrap_err();
        assert!(with("no/such/file.ron").contains("no/such/file.ron: cannot read the file"));
        // A file that is not a fold program.
        let readme = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md");
        assert!(with(readme).starts_with(readme));
        // A program that `paper-fold` refuses to fold.
        let refused = concat!(env!("CARGO_MANIFEST_DIR"), "/../paper-fold/tests/corpus/refuse_line_misses_paper.ron");
        assert!(
            with(refused).ends_with("refuse_line_misses_paper.ron: step 0: the fold line does not cross the paper")
        );
    }
}
