//! The event log says what the player saw and did, in the player's terms
//! (review R10): the notices with their text, a file opened as opened, the
//! keys pressed while a field takes text. Each session runs headless on
//! memory storage, as the window runs on the platform's.

use egui::{Event, Key, Modifiers};
use paper_app::headless::Headless;
use paper_app::journal::event::{Entry, Event as Logged};
use paper_app::journal::feed::Start;
use paper_app::journal::time::Wall;
use paper_app::journal::{About, Journal, MemoryLog, MemorySink, Mode, Opening, Recorder, SessionLog};
use paper_app::plane::Origin;
use paper_app::state::{App, KeepWork};
use paper_app::storage::text::Place;
use paper_app::storage::{MemoryFiles, MemoryStore};

/// A session of `opening` on memory storage with `files`, kept in full.
fn session(opening: Opening, files: MemoryFiles) -> (Headless, MemoryLog) {
    let (sink, log) = MemorySink::new();
    let journal = Journal::new(sink, About::now(Mode::Full, "test".into(), Wall::UTC));
    let mut core = opening.core().expect("the program opens");
    let mut recorder = Recorder::new(journal);
    recorder.open(&opening, &core);
    let (store, files) = (Box::new(MemoryStore::default()), Box::new(files));
    recorder.attach_storage(&mut core, store, files, Place::Folder("memory".into()), 42, KeepWork::Never);
    (Headless::recorded(core, recorder, 1280.0, 800.0), log)
}

fn gallery() -> Opening {
    Opening { start: Start::Gallery, ..Opening::classic_dart() }
}

/// The events of `entries`, without their times.
fn events(entries: &[Entry]) -> Vec<&Logged> {
    entries.iter().map(Entry::event).collect()
}

fn notices(log: &MemoryLog) -> Vec<String> {
    log.entries()
        .iter()
        .filter_map(|entry| match entry.event() {
            Logged::Notice { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn menu(app: &mut Headless, entry: &str) {
    app.click("app-menu").expect("the menu button shows");
    app.click(entry).unwrap_or_else(|error| panic!("{entry}: {error:?}"));
}

/// Takes the name the name dialog `dialog` filled in (D87).
fn confirm_name(app: &mut Headless, dialog: &str) {
    app.advance(0.1);
    let confirm = format!("{dialog}-confirm");
    app.click(&confirm).unwrap_or_else(|error| panic!("{confirm}: {error:?}"));
}

/// Findings 7 and 8 of the review R10: a plane file opened is `opened`,
/// not `saved_as`, and the notice the player reads is in the log with its
/// text; so is the notice of the first frame.
#[test]
fn a_file_opened_is_logged_as_opened_with_the_notices_the_player_reads() {
    let dart = App::new(Origin::Preset(paper_fold::Preset::ClassicDart)).file_of_plane();
    let files = MemoryFiles::listing(&[(dart.file_name.as_str(), dart.text.as_str())]);
    let opening = Opening { log: SessionLog::Folder { folder: "sessions/now".into() }, tell_log: true, ..gallery() };
    let (mut app, log) = session(opening, files);
    app.click("gallery-open-file").expect("the gallery offers files");
    app.advance(0.1);
    app.click("open-file-0").expect("the file is listed");
    app.advance(0.5);

    let notices = notices(&log);
    let first = paper_app::journal::text::first_notice(&SessionLog::Folder { folder: "sessions/now".into() });
    assert_eq!(notices.first().map(String::as_str), Some(first), "the notice of the first frame");
    assert!(notices.iter().any(|text| text == "Added “Classic dart” to My planes."), "{notices:?}");
    let entries = log.entries();
    let events = events(&entries);
    assert!(events.iter().any(|event| matches!(event, Logged::Opened { .. })), "{events:#?}");
    assert!(!events.iter().any(|event| matches!(event, Logged::SavedAs { .. })), "opened, not saved: {events:#?}");
}

/// Finding 10 of the review R10: in a frame that also types text, the keys
/// that do not type, such as Ctrl+A, are in the log.
#[test]
fn keys_in_a_frame_that_types_text_are_logged() {
    let (mut app, log) = session(Opening::classic_dart(), MemoryFiles::default());
    menu(&mut app, "menu-save-copy");
    confirm_name(&mut app, "copy-plane");
    let id = app.core().app().saved_as().expect("saved");
    menu(&mut app, "menu-gallery");
    app.click(&format!("saved-{id}")).expect("the saved plane has a card");
    app.click("gallery-rename").expect("the page offers to rename");
    app.advance(0.1);
    let select_all =
        Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    app.send([select_all, Event::Text("Long glider".to_owned())]);
    app.key(Key::Enter);
    app.advance(0.1);

    let entries = log.entries();
    let events = events(&entries);
    let at = |wanted: &Logged| events.iter().position(|event| *event == wanted);
    let selected = at(&Logged::Key { key: "Ctrl+A".into() }).expect("Ctrl+A is logged");
    let typed = at(&Logged::Typed { text: "Long glider".into() }).expect("the text is logged");
    assert!(selected < typed, "in the order pressed");
    assert!(at(&Logged::Key { key: "Enter".into() }).is_some(), "{events:#?}");
}

/// Drags with the pointer from `from` to `to`, as a hand does.
fn drag(app: &mut Headless, from: egui::Pos2, to: egui::Pos2) {
    app.move_to(from);
    app.press(from);
    for i in 1..=12 {
        app.move_to(from.lerp(to, i as f32 / 12.0));
    }
    app.release(to);
    app.advance(0.3);
}

/// The landmarks of the sheet the fold screen offers, top to bottom.
fn landmarks(app: &Headless) -> Vec<egui::Pos2> {
    let mut marks: Vec<egui::Pos2> = app
        .core()
        .controls()
        .marks()
        .iter()
        .filter(|(_, kind)| *kind == paper_app::screen::MarkKind::Landmark)
        .map(|(at, _)| *at)
        .collect();
    marks.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    marks
}

/// A session such as the owner plays, recorded headless into the folder of
/// sessions `PAPERPLANE_RECIPE_SESSIONS`, for trying the recipe of
/// docs/architecture/session-log.md with the program's own commands. Run
/// with `PAPERPLANE_RECIPE_SESSIONS=<folder> cargo test -p paper-app --test
/// journal_events -- --ignored`.
#[test]
#[ignore = "writes a session for a person to read"]
fn record_a_session_for_the_recipe() {
    use paper_app::journal::folder::FolderSink;
    let sessions = std::env::var_os("PAPERPLANE_RECIPE_SESSIONS").expect("PAPERPLANE_RECIPE_SESSIONS names a folder");
    let wall = Wall::local();
    let (sink, folder) =
        FolderSink::start(std::path::Path::new(&sessions), wall, paper_app::journal::time::unix_now()).expect("starts");
    let journal = Journal::new(sink, About::now(Mode::Full, "headless".into(), wall));
    let opening = gallery();
    let mut core = opening.core().expect("the gallery opens");
    let mut recorder = Recorder::new(journal);
    recorder.open(&opening, &core);
    let (store, files) = (Box::new(MemoryStore::default()), Box::new(MemoryFiles::default()));
    recorder.attach_storage(&mut core, store, files, Place::Folder("memory".into()), 42, KeepWork::Never);
    let mut app = Headless::recorded(core, recorder, 1280.0, 800.0);

    app.click("plane-blank_sheet").expect("the blank sheet");
    app.click("gallery-fold").expect("to the fold step");
    app.advance(2.0);
    // A corner of the far edge onto its middle, with the mirror on: one row.
    let marks = landmarks(&app);
    drag(&mut app, marks[0], marks[1]);
    app.click("fold-commit").expect("the fold is made");
    app.advance(3.0);
    // A second line, from the other far corner to the near middle.
    let marks = landmarks(&app);
    drag(&mut app, marks[marks.len() - 1], marks[0]);
    if app.control("fold-commit").is_some_and(|control| control.enabled) {
        app.click("fold-commit").expect("the fold is made");
    }
    app.advance(4.0);
    app.click("step-shape").expect("to the shape step");
    app.advance(3.0);
    app.click("step-throw").expect("to the throw step");
    app.advance(2.0);
    if app.control("throw-exact").is_some_and(|control| control.enabled) {
        app.click("throw-exact").expect("the exact throw");
    }
    for _ in 0..3 {
        if app.control("throw-again").is_some_and(|control| control.enabled) {
            app.click("throw-again").expect("again");
        }
        app.click("throw").expect("thrown");
        app.advance(12.0);
    }
    menu(&mut app, "menu-save");
    confirm_name(&mut app, "save-plane");
    app.advance(2.0);
    app.journal().emit(Logged::Ended);
    app.journal().flush();
    println!("{}", folder.display());
}

/// The controls the log names as pressed, in order.
fn pressed(log: &MemoryLog) -> Vec<String> {
    log.entries()
        .iter()
        .filter_map(|entry| match entry.event() {
            Logged::Pressed { control, .. } => Some(control.clone()),
            _ => None,
        })
        .collect()
}

/// Finding 11 of the review R10, from its input record: the panel
/// "Session log" was still open when the player clicked a card. The click
/// landed beside the panel and closed it, as a dialog does; the card behind
/// it took nothing. The log named the card as pressed; it names the place
/// beside the panel now, and the next click on the card is the card's.
#[test]
fn a_click_beside_an_open_panel_is_not_logged_as_a_press_on_the_card_behind_it() {
    let opening = Opening { log: SessionLog::Folder { folder: "sessions/now".into() }, tell_log: true, ..gallery() };
    let (mut app, log) = session(opening, MemoryFiles::default());
    let card = app.control("plane-blank_sheet").expect("the card shows").rect.center();
    app.click("session-log-notice-action").expect("the first notice offers the panel");
    app.advance(0.5);
    assert!(app.is_visible("session-log-close"), "the panel shows");
    // As xdotool clicks: down and up within one frame.
    let button = |pressed| Event::PointerButton {
        pos: card,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    app.send([button(true), button(false)]);
    app.advance(0.5);
    assert!(!app.is_visible("session-log-close"), "the click beside the panel closed it");
    assert!(!app.is_visible("gallery-fold"), "the card behind the panel took nothing");
    assert_eq!(pressed(&log).last().map(String::as_str), Some("session-log-beside"), "no press on the card");

    app.send([button(true), button(false)]);
    app.advance(0.5);
    assert!(app.is_visible("gallery-fold"), "the next click opens the card's page");
    assert_eq!(pressed(&log).last().map(String::as_str), Some("plane-blank_sheet"));
}

/// The resident memory of this process, in kB, as Linux tells it.
fn resident_kb() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// What a long session with the journal at `full` costs in memory: ten
/// thousand frames in the Throw step, a throw every 302 frames, written into
/// a session folder by the real sink. Prints the resident memory and its
/// slope per frame after the first five throws, and fails if the slope
/// reaches 100 bytes per frame. Run with `cargo test -p
/// paper-app --test journal_events long_session -- --ignored --nocapture`.
#[test]
#[ignore = "measures the memory of a long session for a person to read"]
fn a_long_session_with_the_full_journal_keeps_its_memory_flat() {
    use paper_app::journal::folder::FolderSink;
    const FRAMES: usize = 10_000;
    const CYCLE: usize = 302;
    let sessions = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("long-session");
    let _ = std::fs::remove_dir_all(&sessions);
    let wall = Wall::local();
    let (sink, folder) = FolderSink::start(&sessions, wall, paper_app::journal::time::unix_now()).expect("starts");
    let journal = Journal::new(sink, About::now(Mode::Full, "headless".into(), wall));
    let mut core = Opening::classic_dart().core().expect("the dart opens");
    let mut recorder = Recorder::new(journal);
    recorder.open(&Opening::classic_dart(), &core);
    let (store, files) = (Box::new(MemoryStore::default()), Box::new(MemoryFiles::default()));
    recorder.attach_storage(&mut core, store, files, Place::Folder("memory".into()), 42, KeepWork::Never);
    let mut app = Headless::recorded(core, recorder, 1280.0, 800.0);
    app.click("step-throw").expect("the dart flies");
    app.advance(2.0);
    app.click("throw-exact").expect("the switch to exact values");
    let mut samples = Vec::new();
    for cycle in 0..FRAMES / CYCLE {
        app.key(Key::Space);
        app.advance(5.0);
        let kb = resident_kb().expect("Linux tells the resident memory");
        samples.push(kb);
        if cycle % 5 == 0 {
            println!("after {:>5} frames: {kb:.0} kB", (cycle + 1) * CYCLE);
        }
    }
    app.journal().flush();
    // The slope by least squares, after the first five throws.
    let points: Vec<(f64, f64)> =
        samples.iter().enumerate().skip(5).map(|(cycle, kb)| ((cycle * CYCLE) as f64, kb * 1024.0)).collect();
    let n = points.len() as f64;
    let (mean_x, mean_y) = points.iter().fold((0.0, 0.0), |(x, y), (px, py)| (x + px / n, y + py / n));
    let (cov, var) =
        points.iter().fold((0.0, 0.0), |(c, v), (x, y)| (c + (x - mean_x) * (y - mean_y), v + (x - mean_x).powi(2)));
    let slope = cov / var;
    println!("slope: {slope:.1} bytes per frame over {FRAMES} frames; the session is in {}", folder.display());
    // Measured flat: 38.2 to 38.6 MB throughout, a slope of 12 bytes per
    // frame, which is noise. A state kept per frame would be kilobytes.
    assert!(slope < 100.0, "the memory grows by {slope:.0} bytes per frame");
}

/// Weaknesses 6 and 7 of the review R14: a slider let go is logged by the
/// label the player reads, with its value; a save, a rename, a duplicate
/// and a delete by the plane's names, and the copy by its id.
#[test]
fn a_slider_and_the_shelf_are_logged_by_what_the_player_reads() {
    use paper_app::journal::event::{ShelfAction, SliderChange};
    let (mut app, log) = session(gallery(), MemoryFiles::default());
    app.click("plane-classic_dart").expect("the dart's card");
    app.click("gallery-fold").expect("to the fold step");
    app.click("step-shape").expect("to the shape step");
    app.advance(0.5);
    let slider = app
        .core()
        .controls()
        .iter()
        .map(|(name, _)| name.as_str().to_owned())
        .find(|name| name.starts_with("hinge-"))
        .expect("a hinge slider: the dart's first is its keel");
    let rect = app.control(&slider).expect("the slider").rect;
    drag(&mut app, rect.center(), rect.left_center());
    app.advance(1.0);
    menu(&mut app, "menu-save-copy");
    confirm_name(&mut app, "copy-plane");
    app.advance(0.5);
    let entries = log.entries();
    let set = events(&entries)
        .into_iter()
        .find_map(|event| match event {
            Logged::ShapeSettled { sliders, .. } if !sliders.is_empty() => Some(sliders.clone()),
            _ => None,
        })
        .expect("a slider was set");
    assert!(
        matches!(&set[..], [SliderChange::Set { slider, degrees }] if slider == "Keel" && *degrees < 10.0),
        "{set:?}"
    );
    let named = events(&entries).into_iter().find_map(|event| match event {
        Logged::Shelf { action: ShelfAction::SaveAsCopy { plane_name } } => plane_name.clone(),
        _ => None,
    });
    assert_eq!(named.as_deref(), Some(app.core().app().plane_name().as_str()));
}

/// Clicks at `at` with the mouse, as a hand does: the button goes down in
/// one frame and up in a later one.
fn click_at(app: &mut Headless, at: egui::Pos2) {
    app.move_to(at);
    app.press(at);
    app.advance(0.1);
    app.release(at);
    app.advance(0.5);
}

/// Item 11a of the round F3: a click that closed a dialog was logged as no
/// press at all. Every way of closing a dialog or the menu is in the log
/// now: its button, a click beside it, which presses `<name>-beside`, and
/// Escape, which is a key. The menu closes as the button goes down, so the
/// menu is gone from view as the button goes up over the card behind it;
/// the press is still the menu's, not the card's, which took nothing. The
/// session replays with every press compared.
#[test]
fn every_way_of_closing_a_dialog_or_the_menu_is_logged_and_replays() {
    use paper_app::journal::replay::{Check, Played, Replay};
    let (mut app, log) = session(gallery(), MemoryFiles::default());
    let card = app.control("plane-blank_sheet").expect("the card shows").rect.center();
    let about = |app: &mut Headless| {
        menu(app, "menu-about");
        // A new dialog measures itself in its first frames.
        app.advance(0.5);
        assert!(app.is_visible("about-close"), "the About panel shows");
    };
    about(&mut app);
    app.click("about-close").expect("the panel has its button");
    about(&mut app);
    click_at(&mut app, card);
    assert!(!app.is_visible("about-close"), "a click beside the panel closes it");
    about(&mut app);
    app.key(Key::Escape);
    app.advance(0.5);
    assert!(!app.is_visible("about-close"), "Escape closes the panel");
    app.click("app-menu").expect("the menu opens");
    app.advance(0.5);
    click_at(&mut app, card);
    assert!(!app.is_visible("menu-about"), "a click beside the menu closes it");
    assert!(!app.is_visible("gallery-fold"), "and the card behind it took nothing");

    let presses = pressed(&log);
    let closing: Vec<&str> = presses.iter().map(String::as_str).filter(|control| *control != "app-menu").collect();
    assert_eq!(
        closing,
        ["menu-about", "about-close", "menu-about", "about-beside", "menu-about", "app-menu-list-beside"]
    );
    let entries = log.entries();
    assert!(events(&entries).contains(&&Logged::Key { key: "Escape".into() }), "Escape is a key");

    app.journal().emit(Logged::Ended);
    let entries = log.entries();
    let (mut check, journal) = Check::new(&entries, &[]);
    let mut replay =
        Replay::recorded(log.feeds(), journal, check.format()).expect("the record begins with its opening");
    while let Some(mut played) = replay.step(&mut |_, recorded| recorded) {
        check.after(&replay, &played);
        if let Played::Frame { output, .. } = &mut played {
            output.ui.textures_delta.clear();
        }
    }
    assert_eq!(check.divergence(), None, "the replay writes every press again");
}

/// The same for a question: a click beside it cancels, and the log has
/// both the press and the answer.
#[test]
fn a_click_beside_a_question_is_logged_with_its_answer() {
    let (mut app, log) = session(Opening::classic_dart(), MemoryFiles::default());
    menu(&mut app, "menu-save-copy");
    confirm_name(&mut app, "copy-plane");
    let id = app.core().app().saved_as().expect("saved");
    menu(&mut app, "menu-gallery");
    app.click(&format!("saved-{id}")).expect("the saved plane has a card");
    app.click("gallery-delete").expect("the page offers to delete");
    app.advance(0.5);
    assert!(app.is_visible("delete-plane-cancel"), "the question shows");
    click_at(&mut app, egui::pos2(10.0, 400.0));
    assert!(!app.is_visible("delete-plane-cancel"), "a click beside it cancels");
    assert!(app.is_visible("gallery-delete"), "and the plane stays");

    let entries = log.entries();
    let events = events(&entries);
    let at = |wanted: &dyn Fn(&Logged) -> bool| events.iter().position(|event| wanted(event));
    let beside = at(&|event| matches!(event, Logged::Pressed { control, .. } if control == "delete-plane-beside"));
    let answered = at(&|event| matches!(event, Logged::Answered { dialog, .. } if dialog == "delete-plane"));
    assert!(beside.is_some() && answered.is_some(), "{events:#?}");
}

/// Finding 6 of the review R17: a name that the typing in the frame of
/// Enter makes taken is no answer. The dialog stays as it is, its field
/// not selected again, so that what the player types next adds to the
/// name; and the log has no confirm until a name is taken.
#[test]
fn a_name_made_taken_in_the_frame_of_enter_is_no_answer() {
    let (mut app, log) = session(Opening::classic_dart(), MemoryFiles::default());
    menu(&mut app, "menu-save-copy");
    confirm_name(&mut app, "copy-plane");
    menu(&mut app, "menu-save-copy");
    app.advance(0.1);
    // The name filled in, "Classic dart (copy 2)", is selected: typing
    // replaces it, here with the name of the first copy, and Enter comes
    // in the same frame.
    let enter = |pressed| Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    app.send([Event::Text("Classic dart (copy)".to_owned()), enter(true), enter(false)]);
    app.advance(0.1);
    assert!(app.is_visible("copy-plane-field"), "the dialog stays");
    app.send([Event::Text(" for the hall".to_owned())]);
    app.key(Key::Enter);
    app.advance(0.1);
    assert!(!app.is_visible("copy-plane-field"));
    let names: Vec<String> =
        app.core().app().library().planes().iter().map(|saved| saved.plane.name.to_string()).collect();
    assert!(names.contains(&"Classic dart (copy) for the hall".to_owned()), "{names:?}");

    let entries = log.entries();
    let confirms = events(&entries)
        .into_iter()
        .filter(|event| matches!(event, Logged::Answered { dialog, .. } if dialog == "copy-plane"))
        .count();
    assert_eq!(confirms, 2, "one answer per copy saved");
}
