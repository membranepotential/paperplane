//! A throw's kept state flies again without the interface (D63): the file
//! the journal keeps for a throw, given to `paper-cli` with the options
//! its header names, lands where the result card said.

use std::path::PathBuf;
use std::process::Command;

use paper_app::headless::Headless;
use paper_app::journal::event::{Event, Screen};
use paper_app::journal::feed::{OpeningPlane, Start};
use paper_app::journal::time::Wall;
use paper_app::journal::{About, Journal, MemorySink, Mode, Opening, Recorder};

/// A folder of its own under the system's temporary folder, removed at the end.
struct TempFolder(PathBuf);

impl TempFolder {
    fn new(name: &str) -> TempFolder {
        let path = std::env::temp_dir().join(format!("paperplane-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a temporary folder");
        TempFolder(path)
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

#[test]
fn a_kept_throw_flies_again_with_paper_cli_and_lands_where_the_card_said() {
    let (sink, log) = MemorySink::new();
    let journal = Journal::new(sink, About::now(Mode::Events, "test".into(), Wall::UTC));
    let plane = OpeningPlane::Gallery { id: "classic_dart".into() };
    let opening = Opening { start: Start::Plane { plane, step: Screen::Throw }, ..Opening::classic_dart() };
    let core = opening.core().expect("the dart opens");
    let mut recorder = Recorder::new(journal);
    recorder.open(&opening, &core);
    let mut app = Headless::recorded(core, recorder, 1280.0, 800.0);
    app.advance(0.5);
    if app.control("throw-exact").is_some() {
        app.click("throw-exact").expect("the exact throw is offered");
    }
    app.click("throw").expect("the dart is thrown");
    app.advance(15.0);

    let entries = log.entries();
    let thrown = entries.iter().find_map(|entry| match entry.event() {
        Event::Thrown { settings, file, .. } => Some((settings, file)),
        _ => None,
    });
    let (settings, file) = thrown.expect("a throw is journaled");
    let landing = entries
        .iter()
        .find_map(|entry| match entry.event() {
            Event::Landed { landing, .. } => Some(landing),
            _ => None,
        })
        .expect("the throw ends");

    let folder = TempFolder::new("kept-throw");
    let program = folder.0.join("throw.ron");
    std::fs::write(&program, log.text(file).expect("the kept state is written")).expect("written");
    let report = folder.0.join("report.json");
    let options = settings.cli_options();
    let output = Command::new(env!("CARGO"))
        .args(["run", "--quiet", "--package", "paper-cli", "--", "--program"])
        .arg(&program)
        .args(options.split_whitespace())
        .arg("--report")
        .arg(&report)
        .output()
        .expect("cargo runs paper-cli");
    assert!(output.status.success(), "paper-cli: {}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&report).expect("the report is written")).expect("JSON");
    let numbers = &report["report"]["numbers"];
    let distance = numbers["distance"].as_f64().expect("a distance");
    let seconds = numbers["time_aloft"].as_f64().expect("a time aloft");
    println!(
        "journal: {:.3} m in {:.3} s; paper-cli: {distance:.3} m in {seconds:.3} s",
        landing.distance, landing.seconds
    );
    assert!(
        (distance - landing.distance).abs() < 1e-6,
        "the same landing: {distance} m, the card {} m",
        landing.distance
    );
    assert!(
        (seconds - landing.seconds).abs() < 0.02,
        "the same flight time: {seconds} s, the card {} s",
        landing.seconds
    );
}
