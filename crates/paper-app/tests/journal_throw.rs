//! A throw's kept state flies again without the interface (D63): the file
//! the journal keeps for a throw, given to `paper-cli` with the options
//! its header names, lands where the result card said.

use std::path::PathBuf;
use std::process::Command;

use paper_app::headless::Headless;
use paper_app::journal::event::{Event, Screen};
use paper_app::journal::feed::{OpeningPlane, Start};
use paper_app::journal::time::Wall;
use paper_app::journal::{About, Journal, MemoryLog, MemorySink, Mode, Opening, Recorder};
use paper_app::throw_stage::settings::{Paper, PaperStiffness};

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

/// The dart at the throw screen, journaled, thrown with the exact values;
/// `set` sets the screen up first. The journal's lines once it landed.
fn thrown(set: impl FnOnce(&mut Headless)) -> MemoryLog {
    let (sink, log) = MemorySink::new();
    let journal = Journal::new(sink, About::now(Mode::Events, "test".into(), Wall::UTC));
    let plane = OpeningPlane::Gallery { id: "classic_dart".into() };
    let opening = Opening { start: Start::Plane { plane, step: Screen::Throw }, ..Opening::classic_dart() };
    let core = opening.core().expect("the dart opens");
    let mut recorder = Recorder::new(journal);
    recorder.open(&opening, &core);
    let mut app = Headless::recorded(core, recorder, 1280.0, 800.0);
    app.advance(0.5);
    set(&mut app);
    if app.control("throw-exact").is_some() {
        app.click("throw-exact").expect("the exact throw is offered");
    }
    app.click("throw").expect("the dart is thrown");
    app.advance(15.0);
    log
}

/// `paper-cli` run on the kept state `file` of `log` with the options of
/// the call its header names: its report as JSON, and what it printed.
fn flown_again(log: &MemoryLog, file: &str, name: &str) -> (serde_json::Value, String) {
    let text = log.text(file).expect("the kept state is written");
    let call = text.lines().find(|line| line.contains("paper-cli")).expect("the header names the call");
    let options = call.split_once(&format!("SESSION/{file}")).expect("the call names the file").1;
    let folder = TempFolder::new(name);
    let program = folder.0.join("throw.ron");
    std::fs::write(&program, &text).expect("written");
    let report = folder.0.join("report.json");
    let output = Command::new(env!("CARGO"))
        .args(["run", "--quiet", "--package", "paper-cli", "--", "--program"])
        .arg(&program)
        .args(options.split_whitespace())
        .arg("--report")
        .arg(&report)
        .output()
        .expect("cargo runs paper-cli");
    assert!(output.status.success(), "paper-cli: {}", String::from_utf8_lossy(&output.stderr));
    let report = serde_json::from_str(&std::fs::read_to_string(&report).expect("the report is written")).expect("JSON");
    (report, String::from_utf8_lossy(&output.stdout).into_owned())
}

#[test]
fn a_kept_throw_flies_again_with_paper_cli_and_lands_where_the_card_said() {
    let log = thrown(|_| {});
    let entries = log.entries();
    let file = entries
        .iter()
        .find_map(|entry| match entry.event() {
            Event::Thrown { file, .. } => Some(file),
            _ => None,
        })
        .expect("a throw is journaled");
    let landing = entries
        .iter()
        .find_map(|entry| match entry.event() {
            Event::Landed { landing, .. } => Some(landing),
            _ => None,
        })
        .expect("the throw ends");

    let (report, _) = flown_again(&log, file, "kept-throw");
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

/// Review finding H3: a throw of bending paper at a quarter of copy paper's
/// stiffness names the stiffness in its `thrown` line and in the call of
/// its kept state, and `paper-cli` flies it again to the same bend, both
/// numbers as the card printed them.
#[test]
fn a_kept_throw_of_soft_paper_bends_again_as_far_with_paper_cli() {
    let log = thrown(|app| {
        let throw = &mut app.core_mut().app_mut().throw;
        throw.paper = Paper::Bending;
        throw.stiffness = PaperStiffness::from_doublings(-2.0);
        app.advance(2.0);
    });
    let entries = log.entries();
    let (stiffness, file) = entries
        .iter()
        .find_map(|entry| match entry.event() {
            Event::Thrown { stiffness, file, .. } => Some((*stiffness, file.clone())),
            _ => None,
        })
        .expect("a throw is journaled");
    assert_eq!(stiffness, Some(0.25), "the line names the paper's stiffness");
    let landing = entries
        .iter()
        .find_map(|entry| match entry.event() {
            Event::Landed { landing, .. } => Some(landing.clone()),
            _ => None,
        })
        .expect("the throw ends");
    let (_, printed) = flown_again(&log, &file, "kept-soft-throw");
    let line = printed.lines().find(|line| line.starts_with("bending:")).expect("paper-cli says how far it bent");
    let (fold, between) = (landing.at_fold.expect("the dart has folds"), landing.between_folds.expect("measured"));
    let card = format!("bending:   bent up to {fold:.1}° at a fold, {between:.1}° between folds");
    println!("journal: {card}; paper-cli: {line}");
    assert_eq!(line, card);
}
