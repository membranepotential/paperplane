//! The standing check of determinism (D64, docs/architecture/logging.md,
//! "Part 2"): each standing run of the random player is recorded with the
//! session journal, its input record is replayed into a fresh core that
//! keeps a journal of its own, and the two sessions are compared: every
//! event but the time of day (the throws and their landings among them),
//! every kept state (the fold program of every throw among them), and what
//! the core shows at the end.
//!
//! A difference is either a source of nondeterminism in the program, to be
//! removed, or something the input record does not hold, to be recorded.

use std::collections::BTreeMap;

use super::{STANDING_LENGTH, STANDING_SEEDS, number_from_env, play_recorded, seeds_from_env};
use crate::core::Core;
use crate::journal::replay::Replay;
use crate::journal::time::Wall;
use crate::journal::{About, Journal, MemoryLog, MemorySink, Mode};
use crate::state::Stage;

/// A journal into memory, and what it wrote.
fn journal(mode: Mode) -> (Journal, MemoryLog) {
    let (sink, log) = MemorySink::new();
    (Journal::new(sink, About::now(mode, "the random player".into(), Wall::UTC)), log)
}

/// The event lines without the time of day, after the `session` event.
fn events(log: &MemoryLog) -> Vec<serde_json::Value> {
    let without_clock = |line: String| {
        let mut value: serde_json::Value = serde_json::from_str(&line).expect("an event line is JSON");
        value.as_object_mut().expect("an event is an object").remove("clock");
        value
    };
    log.event_lines().into_iter().skip(1).map(without_clock).collect()
}

/// What the core shows: equal texts, equal states.
fn shown(core: &Core) -> String {
    let app = core.app();
    let told = match app.stage() {
        Stage::Throw(stage) => format!("{:?}", stage.told()),
        _ => String::new(),
    };
    format!(
        "{:?}\n{:?}\n{told}\n{:?}\n{:?}\n{:?}",
        core.step(),
        app.plane.program(),
        app.plane_name(),
        core.saving_notice(),
        core.texts()
    )
}

/// How the replay of the run of `seed` with `length` actions differs from
/// the run, if it does, and how often each kind of event came in the run.
fn differences(seed: u64, length: usize) -> (Vec<String>, BTreeMap<String, usize>) {
    let (recording, recorded) = journal(Mode::Full);
    // A run that breaks a check is the standing run's to report; here only
    // the runs that end count.
    let Ok(player) = play_recorded(seed, length, recording) else { return (Vec::new(), BTreeMap::new()) };
    let (again, replayed) = journal(Mode::Events);
    let mut replay = Replay::recorded(recorded.feeds(), again, crate::journal::event::FORMAT)
        .expect("the record begins with its opening");
    replay.core_mut().record_texts();
    replay.run();

    let mut found = Vec::new();
    let (played, again) = (events(&recorded), events(&replayed));
    if let Some(first) = played.iter().zip(&again).position(|(played, again)| played != again) {
        found.push(format!("event {}: played {} but replayed {}", first + 2, played[first], again[first]));
    } else if played.len() != again.len() {
        found.push(format!("{} events played, {} replayed", played.len(), again.len()));
    }
    for path in recorded.file_paths() {
        if recorded.text(&path) != replayed.text(&path) {
            found.push(format!("the kept state {path} differs"));
        }
    }
    let (end, end_again) = (shown(player.app.core()), shown(replay.core()));
    if end != end_again {
        found.push(format!("at the end:\nplayed:\n{end}\nreplayed:\n{end_again}"));
    }
    if !replay.misses().is_empty() {
        found.push(format!("questions without a recorded answer: {:?}", replay.misses()));
    }
    if !replay.unrecorded().is_empty() {
        found.push(format!("input the record could not keep: {:?}", replay.unrecorded()));
    }
    let mut kinds = BTreeMap::new();
    for event in &played {
        *kinds.entry(event["kind"].as_str().unwrap_or_default().to_owned()).or_default() += 1;
    }
    (found, kinds)
}

/// Runs `seeds` with `length` actions each and replays them. Panics with
/// every difference; prints how often each kind of event came.
fn check(seeds: std::ops::Range<u64>, length: usize) {
    let mut found = Vec::new();
    let mut kinds = BTreeMap::<String, usize>::new();
    for seed in seeds {
        let (differences, seen) = differences(seed, length);
        found.extend(differences.into_iter().map(|difference| format!("seed {seed}: {difference}")));
        for (kind, count) in seen {
            *kinds.entry(kind).or_default() += count;
        }
    }
    println!("events of the runs: {kinds:?}");
    assert!(found.is_empty(), "{} differences:\n\n{}", found.len(), found.join("\n\n"));
}

#[test]
fn every_standing_run_replays_to_the_same_session() {
    check(STANDING_SEEDS, STANDING_LENGTH);
}

/// The same over many seeds and long runs, as the hunt takes them from
/// `PAPERPLANE_RANDOM_SEEDS` and `PAPERPLANE_RANDOM_LENGTH`.
#[test]
#[ignore = "minutes; see the module documentation of random_play"]
fn long_runs_replay_to_the_same_session() {
    check(seeds_from_env(0..60), number_from_env("PAPERPLANE_RANDOM_LENGTH", 150));
}
