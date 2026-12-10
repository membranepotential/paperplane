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
    app.advance(2.0);
    app.journal().emit(Logged::Ended);
    app.journal().flush();
    println!("{}", folder.display());
}

/// Finding 11 of the review R10, from its input record: the panel
/// "Session log" was still open when the player clicked a card. The click
/// landed beside the panel and closed it, as a dialog does; the card behind
/// it took nothing. The log named the card as pressed; it names no control
/// now, and the next click on the card is the card's.
#[test]
fn a_click_beside_an_open_panel_is_not_logged_as_a_press_on_the_card_behind_it() {
    let opening = Opening { log: SessionLog::Folder { folder: "sessions/now".into() }, tell_log: true, ..gallery() };
    let (mut app, log) = session(opening, MemoryFiles::default());
    let pressed = |log: &MemoryLog| -> Vec<String> {
        log.entries()
            .iter()
            .filter_map(|entry| match entry.event() {
                Logged::Pressed { control, .. } => Some(control.clone()),
                _ => None,
            })
            .collect()
    };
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
    assert_eq!(pressed(&log).last().map(String::as_str), Some("session-log-notice-action"), "no press on the card");

    app.send([button(true), button(false)]);
    app.advance(0.5);
    assert!(app.is_visible("gallery-fold"), "the next click opens the card's page");
    assert_eq!(pressed(&log).last().map(String::as_str), Some("plane-blank_sheet"));
}
