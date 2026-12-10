//! The native sink (D65), in a folder of the build's own temporary folder:
//! a session reads back, also after a crash cut its last line; `latest`
//! names it; old sessions go. And, ignored, the measure of what the
//! journal costs a frame and how large a session grows.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Event, Pos2};
use paper_app::core::{Core, FrameInput};
use paper_app::journal::event::Event as Logged;
use paper_app::journal::feed::Opening;
use paper_app::journal::folder::{FolderSink, LATEST, size};
use paper_app::journal::time::Wall;
use paper_app::journal::{About, Journal, Mode, Recorder, read};

/// A fresh folder for `test`, in the build's temporary folder.
fn folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("journal").join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("the build's temporary folder takes a folder");
    folder
}

fn start(sessions: &std::path::Path, unix: i64) -> (Journal, PathBuf) {
    let (sink, session) = FolderSink::start(sessions, Wall::UTC, unix).expect("the folder sink starts");
    (Journal::new(sink, About::now(Mode::Full, "test".into(), Wall::UTC)), session)
}

fn frame(time: f64, at: Pos2) -> FrameInput {
    let raw = egui::RawInput {
        time: Some(time),
        predicted_dt: 1.0 / 60.0,
        events: vec![Event::PointerMoved(at)],
        focused: true,
        ..Default::default()
    };
    FrameInput { raw, size: [1280, 800], scale: 1.0, dt: 1.0 / 60.0, touch: false }
}

#[test]
fn a_session_folder_reads_back_also_with_a_cut_last_line() {
    let sessions = folder("reads_back");
    let (journal, session) = start(&sessions, 1_796_911_402);
    assert_eq!(session.file_name().and_then(|name| name.to_str()), Some("2026-12-10T14-03-22"));
    assert_eq!(fs::read_to_string(sessions.join(LATEST)).expect("latest is written"), "2026-12-10T14-03-22\n");
    for n in 0..10 {
        journal.frame(&frame(f64::from(n) / 60.0, Pos2::new(10.0, 20.0)));
    }
    journal.keep_program(&paper_fold::Preset::ClassicDart.program());
    journal.flush();
    drop(journal);

    let whole = read::folder(&session).expect("reads");
    assert_eq!(whole.events.len(), 2, "the session and the kept state");
    assert_eq!(whole.feeds.len(), 10);
    assert_eq!(whole.files.len(), 1);
    assert!(whole.cut.is_empty());

    // A crash in the middle of a line.
    let mut events = fs::OpenOptions::new().append(true).open(session.join("events.jsonl")).expect("opens");
    events.write_all(b"{\"t\":0.2,\"frame\":10,\"clo").expect("writes");
    let cut = read::folder(&session).expect("reads to the last whole line");
    assert_eq!(cut.events.len(), 2);
    assert_eq!(cut.cut, [paper_app::journal::sink::Part::Events]);

    // A second session in the same second gets a folder of its own.
    let (_, second) = start(&sessions, 1_796_911_402);
    assert_eq!(second.file_name().and_then(|name| name.to_str()), Some("2026-12-10T14-03-22-2"));
}

/// Finding 4 of the review R10: a file of the session that cannot be
/// written is said in the event log, in the notice strip and in the menu.
#[test]
fn a_write_that_fails_is_logged_and_the_player_reads_that_the_log_is_incomplete() {
    let sessions = folder("trouble");
    let (journal, session) = start(&sessions, 1_796_911_402);
    // A file where the folder of kept states belongs: none can be written.
    fs::write(session.join("planes"), "").expect("writes");
    let opening = Opening::classic_dart();
    let mut core: Core = opening.core().expect("the dart opens");
    let mut recorder = Recorder::new(journal);
    recorder.open(&opening, &core);
    recorder.journal().keep_program(&paper_fold::Preset::ClassicDart.program());
    recorder.journal().flush();
    for n in 0..3 {
        recorder.frame(&mut core, frame(f64::from(n) / 60.0, Pos2::new(10.0, 20.0))).ui.textures_delta.clear();
    }
    recorder.journal().flush();

    let events = read::folder(&session).expect("reads").events;
    let troubles: Vec<&str> = events
        .iter()
        .filter_map(|entry| match entry.event() {
            Logged::Trouble { what } => Some(what.as_str()),
            _ => None,
        })
        .collect();
    let [what] = troubles[..] else { panic!("said once: {troubles:?}") };
    assert!(what.starts_with("cannot write planes/0001-rest.ron: "), "{what}");
    let notice = core.notice_shown().expect("the notice strip says so");
    assert!(notice.starts_with("The session log could not write everything (cannot write planes/"), "{notice}");
    assert!(notice.ends_with("It may be incomplete from now on."), "{notice}");
}

#[test]
fn old_sessions_go_and_other_folders_stay() {
    let sessions = folder("retention");
    for day in 1..=35 {
        let name =
            if day > 30 { format!("2026-10-{:02}T10-00-00", day - 30) } else { format!("2026-11-{day:02}T10-00-00") };
        let old = sessions.join(name);
        fs::create_dir_all(&old).expect("makes");
        fs::write(old.join("events.jsonl"), "{}\n").expect("writes");
    }
    fs::create_dir_all(sessions.join("keep me")).expect("makes");
    let (journal, session) = start(&sessions, 1_796_911_402);
    journal.flush();
    drop(journal);
    let names: Vec<String> = fs::read_dir(&sessions)
        .expect("lists")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"keep me".to_owned()), "{names:?}");
    assert!(session.exists());
    assert_eq!(names.len(), paper_app::journal::retention::KEEP_SESSIONS + 1, "{names:?}");
    assert!(!names.iter().any(|name| name.starts_with("2026-10-")), "the oldest went: {names:?}");
}

/// What the journal costs: a minute of frames with the pointer moving in
/// every one, once without a journal and once into a folder; and the size
/// of the folder, scaled to ten minutes. Run with
/// `cargo test --release -p paper-app --test journal_folder -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn measure_the_cost_per_frame_and_the_size_of_a_session() {
    const FRAMES: usize = 3600;
    let run = |recorder: &mut Recorder| -> Duration {
        let opening = Opening::classic_dart();
        let mut core: Core = opening.core().expect("the dart opens");
        recorder.open(&opening, &core);
        let mut cost = Duration::ZERO;
        for n in 0..FRAMES {
            let angle = n as f32 / 30.0;
            let input = frame(n as f64 / 60.0, Pos2::new(640.0 + 300.0 * angle.cos(), 400.0 + 300.0 * angle.sin()));
            let began = Instant::now();
            let mut output = recorder.frame(&mut core, input);
            cost += began.elapsed();
            output.ui.textures_delta.clear();
        }
        recorder.journal().flush();
        cost
    };
    let off = run(&mut Recorder::new(Journal::off()));
    let sessions = folder("measure");
    let (journal, session) = start(&sessions, 1_796_911_402);
    let on = run(&mut Recorder::new(journal));
    let per_frame = |total: Duration| total.as_secs_f64() * 1000.0 / FRAMES as f64;
    let bytes = |name: &str| fs::metadata(session.join(name)).map_or(0, |meta| meta.len());
    let events = read::folder(&session).expect("reads").events;
    let pressed = events.iter().filter(|entry| matches!(entry.event(), Logged::Pressed { .. })).count();
    println!(
        "frame without journal {:.3} ms, with journal {:.3} ms: {:.3} ms per frame for the journal",
        per_frame(off),
        per_frame(on),
        per_frame(on) - per_frame(off)
    );
    println!(
        "one minute of constant pointer motion: events {} bytes ({} lines, {pressed} presses), input {} bytes, \
         all {} bytes; ten minutes: {:.1} MB",
        bytes("events.jsonl"),
        events.len(),
        bytes("input.jsonl"),
        size(&session),
        size(&session) as f64 * 10.0 / 1e6
    );
}
