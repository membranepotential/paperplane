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

/// Defect 5 of the review R14: a session's folder deleted while the
/// program ran lost the log without a word, and a lone `planes/` came
/// back. The writer notices it at its next flush: the player reads that
/// the log is incomplete, and nothing more is written there.
#[test]
fn a_session_folder_deleted_while_the_program_runs_is_told_and_not_written_again() {
    let sessions = folder("deleted");
    let (journal, session) = start(&sessions, 1_796_911_402);
    let opening = Opening::classic_dart();
    let mut core: Core = opening.core().expect("the dart opens");
    let mut recorder = Recorder::new(journal);
    recorder.open(&opening, &core);
    recorder.journal().flush();
    fs::remove_dir_all(&session).expect("the folder goes");
    recorder.journal().keep_program(&paper_fold::Preset::ClassicDart.program());
    recorder.journal().flush();
    let trouble = recorder.journal().trouble().expect("the writer noticed");
    assert!(trouble.contains("it was deleted or moved"), "{trouble}");
    for n in 0..3 {
        recorder.frame(&mut core, frame(f64::from(n) / 60.0, Pos2::new(10.0, 20.0))).ui.textures_delta.clear();
    }
    recorder.journal().flush();
    let notice = core.notice_shown().expect("the notice strip says so");
    assert!(notice.starts_with("The session log could not write everything (cannot write the session's folder"));
    assert!(!session.exists(), "no stray folder of kept planes came back");
}

/// Weakness 8 of the review R14: the input record held the home folder,
/// and with it the user's name, in the paths of the session, the store
/// and the plane files. No file of a session holds either now; a replay
/// of it stays in the session all the same.
#[test]
fn no_file_of_a_session_holds_the_home_folder_or_the_user_name_and_it_still_replays() {
    use paper_app::headless::Headless;
    use paper_app::journal::SessionLog;
    use paper_app::journal::replay::Check;
    use paper_app::state::KeepWork;
    use paper_app::storage::dialog::{Closed, DialogFiles, ScriptedDialog};
    use paper_app::storage::folder::{FolderStore, SharedFolder};
    use paper_app::storage::text::Place;

    let root = folder("private");
    let (journal, session) = start(&root.join("sessions"), 1_796_911_402);
    let opening = Opening {
        log: SessionLog::Folder { folder: session.display().to_string() },
        ..Opening { start: paper_app::journal::feed::Start::Gallery, ..Opening::classic_dart() }
    };
    let mut core = opening.core().expect("the gallery opens");
    let mut recorder = Recorder::new(journal);
    recorder.open(&opening, &core);
    let (store, files) = (root.join("store"), root.join("Paperplane"));
    let place = Place::Folder(store.display().to_string());
    // "Save to a file" goes through the save dialog (D127), into a folder in
    // the home folder, whose name the dialog's answer on record holds.
    fs::create_dir_all(&files).expect("the folder of plane files");
    let dialog = ScriptedDialog::answering([Ok(Closed::Chose(files.join("Classic dart.paperplane")))]);
    let files = DialogFiles::new(Box::new(dialog), SharedFolder::at(files));
    let (store, files) = (Box::new(FolderStore::at(store)), Box::new(files));
    recorder.attach_storage(&mut core, store, files, place, 42, KeepWork::Never);
    let mut app = Headless::recorded(core, recorder, 1280.0, 800.0);
    app.click("plane-classic_dart").expect("the dart's card");
    app.click("gallery-fold").expect("to the fold step");
    for entry in ["menu-save-copy", "menu-save-file"] {
        app.click("app-menu").expect("the menu");
        app.click(entry).expect(entry);
        app.advance(0.5);
        if app.is_visible("copy-plane-confirm") {
            // The name filled in (D87).
            app.click("copy-plane-confirm").expect("the name dialog");
            app.advance(0.5);
        }
    }
    app.journal().emit(Logged::Ended);
    app.journal().flush();

    let home = std::env::var("HOME").unwrap_or_default();
    let user = std::env::var("USER").unwrap_or_default();
    let texts: Vec<(PathBuf, String)> = ["events.jsonl", "input.jsonl"]
        .into_iter()
        .map(|name| session.join(name))
        .chain(fs::read_dir(session.join("planes")).expect("kept planes").map(|entry| entry.expect("lists").path()))
        .map(|path| (path.clone(), fs::read_to_string(&path).expect("reads")))
        .collect();
    for (path, text) in &texts {
        assert!(home.len() < 2 || !text.contains(&home), "{} holds the home folder {home}", path.display());
        assert!(user.is_empty() || !text.contains(&user), "{} holds the user name {user}", path.display());
    }
    if home.len() > 1 && session.starts_with(&home) {
        let events = &texts[0].1;
        assert!(events.contains("~/"), "the paths are written from ~: {events}");
    }
    let read = read::folder(&session).expect("reads");
    let (mut check, journal) = Check::new(read.last_load(), &read.last_load_gaps());
    let mut replay =
        paper_app::journal::replay::Replay::recorded(read.feeds.clone(), journal, check.format()).expect("replays");
    while let Some(mut played) = replay.step(&mut |_, recorded| recorded) {
        check.after(&replay, &played);
        if let paper_app::journal::replay::Played::Frame { output, .. } = &mut played {
            output.ui.textures_delta.clear();
        }
    }
    assert_eq!(check.divergence(), None, "the replay stays in the session");
}

/// Where [`a_kill_right_after_a_throw_keeps_the_throw_and_loses_at_most_the_last_second`]
/// has its killed child write its session.
const KILLED: &str = "PAPERPLANE_TEST_KILLED_SESSIONS";

/// Defect 3 of the review R14: a kill 0.5 s after a throw lost the throw,
/// though logging.md promised that a crash loses at most the last second.
/// A child process of this test records and kills itself with SIGKILL:
/// a press two seconds before is in the log, the throw 0.5 s before is,
/// with its kept plane; a press after the throw, 0.5 s before the kill, is
/// what a kill may lose.
#[cfg(unix)]
#[test]
fn a_kill_right_after_a_throw_keeps_the_throw_and_loses_at_most_the_last_second() {
    let sessions = folder("killed");
    let child = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args(["--exact", "a_session_that_kills_itself", "--ignored", "--nocapture", "--test-threads=1"])
        .env(KILLED, &sessions)
        .output()
        .expect("the child runs");
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(child.status.signal(), Some(9), "the child killed itself: {child:?}");
    }
    let latest = fs::read_to_string(sessions.join(LATEST)).expect("latest");
    let session = read::folder(&sessions.join(latest.trim())).expect("reads");
    let kinds: Vec<String> = session
        .events
        .iter()
        .map(|entry| match entry.event() {
            Logged::Pressed { control, .. } => format!("pressed {control}"),
            event => serde_json::to_value(event).expect("plain data")["kind"].as_str().unwrap_or("?").to_owned(),
        })
        .collect();
    // The late press may be lost, not must: the writer flushes it a second
    // after it took it, and on a loaded machine the child's half second of
    // sleep and the start of `kill` may take longer than that.
    let kept = ["session", "pressed early", "thrown"];
    assert_eq!(kinds.get(..kept.len()), Some(&kept.map(str::to_owned)[..]), "the throw and what came before it");
    assert!(kinds[kept.len()..].iter().all(|kind| kind == "pressed late"), "nothing else: {kinds:?}");
    let Logged::Thrown { file, .. } = session.events[2].event() else { unreachable!() };
    assert!(session.files.iter().any(|(path, _)| path == file), "the throw's kept plane is there: {:?}", session.files);
}

/// The child of the test above, run by it only.
#[test]
#[ignore = "run by a_kill_right_after_a_throw_keeps_the_throw_and_loses_at_most_the_last_second"]
fn a_session_that_kills_itself() {
    let Some(sessions) = std::env::var_os(KILLED) else { return };
    let (journal, _) = start(std::path::Path::new(&sessions), 1_796_911_402);
    journal.emit(Logged::Pressed { control: "early".into(), at: [0.0, 0.0] });
    std::thread::sleep(Duration::from_secs(2));
    let program = paper_fold::Preset::ClassicDart.program();
    let how = paper_app::journal::event::ThrowHow::Exact;
    let paper = paper_app::journal::event::PaperName::Stiff;
    journal.thrown(how, &paper_flight::ThrowParams::default(), paper, None, 1.0, &program);
    journal.emit(Logged::Pressed { control: "late".into(), at: [0.0, 0.0] });
    std::thread::sleep(Duration::from_millis(500));
    let _ = std::process::Command::new("kill").args(["-KILL", &std::process::id().to_string()]).status();
    std::thread::sleep(Duration::from_secs(5));
    unreachable!("killed");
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
