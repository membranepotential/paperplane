//! The input record replays (D64): a session that folds, shapes, throws
//! and saves, recorded through the journal's `Recorder`, played into a
//! fresh core, reaches the same state after every frame.
//!
//! Every replay here runs on a session this build plays in the test
//! ([`play`]); the recorded fixtures only prove that a session reads and
//! where its gaps are. A session recorded by an older build replays only as
//! long as the program behaves as it did then, so every intended change of
//! behaviour, such as "Throw again" in D90, would end it.
//!
//! The state of a frame as text holds the throw screen's airframes with
//! their flight and bending models, about a megabyte. The tests keep a
//! digest of it per frame, never the texts: kept whole, the texts of one
//! session took gigabytes. The text of a frame that differs is made again
//! for the message.

use egui::{Event, Modifiers, PointerButton, Pos2};
use paper_app::core::{Core, FrameInput};
use paper_app::journal::event::{Event as Logged, Screen};
use paper_app::journal::feed::{Opening, Start};
use paper_app::journal::read::{self, Gap, Missing};
use paper_app::journal::replay::{Check, Divergence, Moment, PicturesError, Played, Replay, frames_of, pictures};
use paper_app::journal::{About, Journal, MemoryLog, MemorySink, Mode, Recorder};
use paper_app::journal::{summary::summary, time::Wall};
use paper_app::screen::MarkKind;
use paper_app::state::KeepWork;
use paper_app::storage::text::Place;
use paper_app::storage::{MemoryFiles, MemoryStore};
use paper_app::ui::room::TooSmall;

const FRAME_TIME: f64 = 1.0 / 60.0;
const SIZE: [u32; 2] = [1280, 800];

/// What the core shows after a frame, as text: equal texts, equal states.
fn state(core: &Core, scene: &impl std::fmt::Debug) -> String {
    let app = core.app();
    let told = match app.stage() {
        paper_app::state::Stage::Throw(stage) => format!("{:?}", stage.told()),
        _ => String::new(),
    };
    format!(
        "{:?}\n{:?}\n{:?}\n{told}\n{:?}\n{}\n{:?}\n{:?}",
        core.step(),
        app.plane.program(),
        app.throw,
        core.saving_notice(),
        app.plane_name(),
        core.texts(),
        scene
    )
}

/// A digest of a frame's state text: equal digests, equal states (as far
/// as a 64-bit hash tells). `DefaultHasher::new` has fixed keys, so the
/// digest of a text is the same in a replay.
fn digest(text: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// What a [`Player`] keeps of the states after its frames.
enum Watch {
    /// Nothing: the test reads the journal only.
    Nothing,
    /// The digest of the state after every frame.
    Digests(Vec<u64>),
    /// The text of the state after the frame of this index, counted from 0.
    Text { frame: usize, text: Option<String> },
}

/// A player at a window that does not exist, recorded by the journal.
struct Player {
    core: Core,
    recorder: Recorder,
    log: MemoryLog,
    events: Vec<Event>,
    time: f64,
    frames: usize,
    watch: Watch,
    /// The window's size in pixels.
    size: [u32; 2],
}

impl Player {
    fn new(watch: Watch) -> Player {
        let (sink, log) = MemorySink::new();
        let journal = Journal::new(sink, About::now(Mode::Full, "test".into(), Wall::UTC));
        let opening = Opening { start: Start::Gallery, ..Opening::classic_dart() };
        let mut core = opening.core().expect("the gallery opens");
        core.record_texts();
        let mut recorder = Recorder::new(journal);
        recorder.open(&opening, &core);
        recorder.attach_storage(
            &mut core,
            Box::new(MemoryStore::default()),
            Box::new(MemoryFiles::default()),
            Place::Folder("memory".into()),
            42,
            KeepWork::Never,
        );
        let mut player = Player { core, recorder, log, events: Vec::new(), time: 0.0, frames: 0, watch, size: SIZE };
        player.frames(2);
        player
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.time += FRAME_TIME;
            let raw = egui::RawInput {
                time: Some(self.time),
                predicted_dt: FRAME_TIME as f32,
                events: std::mem::take(&mut self.events),
                focused: true,
                ..Default::default()
            };
            let input = FrameInput { raw, size: self.size, scale: 1.0, dt: FRAME_TIME, touch: false };
            let mut output = self.recorder.frame(&mut self.core, input);
            output.ui.textures_delta.clear();
            match &mut self.watch {
                Watch::Nothing => {}
                Watch::Digests(digests) => digests.push(digest(&state(&self.core, &output.scene))),
                Watch::Text { frame, text } if *frame == self.frames => {
                    *text = Some(state(&self.core, &output.scene));
                }
                Watch::Text { .. } => {}
            }
            self.frames += 1;
        }
    }

    fn button(&mut self, at: Pos2, pressed: bool) {
        self.events.push(Event::PointerMoved(at));
        self.events.push(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        self.frames(1);
    }

    fn click(&mut self, name: &str) {
        let control = self.core.controls().get(name).unwrap_or_else(|| panic!("{name} shows"));
        assert!(control.enabled, "{name} is enabled");
        let at = control.rect.center();
        self.events.push(Event::PointerMoved(at));
        self.frames(1);
        self.button(at, true);
        self.button(at, false);
        self.frames(2);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.events.push(Event::PointerMoved(from));
        self.frames(1);
        self.button(from, true);
        for i in 1..=12 {
            self.events.push(Event::PointerMoved(from.lerp(to, i as f32 / 12.0)));
            self.frames(1);
        }
        self.button(to, false);
        self.frames(2);
    }

    fn advance(&mut self, seconds: f64) {
        self.frames((seconds / FRAME_TIME).ceil() as usize);
    }

    fn key(&mut self, key: egui::Key) {
        for pressed in [true, false] {
            let modifiers = Modifiers::NONE;
            self.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
            self.frames(1);
        }
    }
}

/// Folds a blank sheet once, sets a hinge, drags the throw arrow, throws, puts the plane back
/// with "Throw again", throws once more with "Repeat the throw", saves;
/// keeps of the states what `watch` asks for.
fn play(watch: Watch) -> Player {
    let mut player = Player::new(watch);
    player.click("plane-blank_sheet");
    player.click("gallery-fold");
    // As in web-tests/tests/fold.spec.ts: from a corner of the far edge to
    // its middle.
    let mut landmarks: Vec<Pos2> = player
        .core
        .controls()
        .marks()
        .iter()
        .filter(|(_, kind)| *kind == MarkKind::Landmark)
        .map(|(at, _)| *at)
        .collect();
    landmarks.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut far: Vec<Pos2> = landmarks.into_iter().take(3).collect();
    far.sort_by(|a, b| a.x.total_cmp(&b.x));
    player.drag(far[0], far[1]);
    player.click("fold-commit");
    player.advance(1.0);

    player.click("step-shape");
    player.advance(0.5);
    let hinge = player
        .core
        .controls()
        .iter()
        .find(|(name, _)| name.as_str().starts_with("hinge-"))
        .map(|(_, control)| control.rect)
        .expect("the shape step shows a hinge's slider");
    player.drag(hinge.lerp_inside(egui::vec2(0.4, 0.5)), hinge.lerp_inside(egui::vec2(0.7, 0.5)));
    player.advance(1.0);

    player.click("step-throw");
    player.advance(0.5);
    if player.core.controls().get("throw-exact").is_some_and(|control| !control.rect.is_negative()) {
        player.click("throw-exact");
    }
    // A drag of the throw arrow's head (D118): a stronger throw, logged
    // as `arrow_set`.
    let head = player.core.controls().get("throw-arrow-head").expect("the arrow shows").rect.center();
    let shaft = player.core.controls().get("throw-arrow-shaft").expect("the arrow shows").rect.center();
    player.drag(head, head + (head - shaft) * 0.5);
    player.click("throw");
    player.advance(1.0);
    // The window too small for a while, in flight (D111): the message
    // shows, a press there does nothing, the flight waits.
    player.size = [700, 360];
    player.advance(0.5);
    player.button(egui::pos2(350.0, 180.0), true);
    player.button(egui::pos2(350.0, 180.0), false);
    player.size = SIZE;
    player.advance(11.0);
    // D90: the card's "Throw again" puts the plane back into the hand, and
    // "Repeat the throw" throws it again with the scatter of a series.
    player.click("throw-again");
    player.advance(0.5);
    player.click("throw-repeat");
    player.advance(12.0);

    player.click("app-menu");
    player.click("menu-save");
    // The first save asks for a name (D87): the one filled in.
    player.advance(0.2);
    player.click("save-plane-confirm");
    player.advance(1.0);
    player.recorder.journal().flush();
    player
}

#[test]
fn a_recorded_session_replays_to_the_same_state_after_every_frame() {
    let player = play(Watch::Digests(Vec::new()));
    let Watch::Digests(played) = &player.watch else { unreachable!("the player keeps digests") };
    let feeds = player.log.feeds();
    let mut replay = Replay::new(feeds).expect("the record begins with its opening");
    replay.core_mut().record_texts();
    let (mut frames, mut first_difference, mut longest) = (0, None, 0);
    while let Some(played_again) = replay.step(&mut |_, recorded| recorded) {
        if let Played::Frame { mut output, .. } = played_again {
            output.ui.textures_delta.clear();
            let text = state(replay.core(), &output.scene);
            longest = longest.max(text.len());
            if first_difference.is_none() && played.get(frames) != Some(&digest(&text)) {
                first_difference = Some((frames, text));
            }
            frames += 1;
        }
    }
    assert_eq!(frames, played.len(), "one replayed frame per frame");
    println!("{frames} frames replayed; the longest state text has {longest} bytes");
    if let Some((first, replayed)) = first_difference {
        let Watch::Text { text: Some(played), .. } = play(Watch::Text { frame: first, text: None }).watch else {
            unreachable!("the frame was played")
        };
        panic!("frame {} differs:\nplayed:\n{played}\nreplayed:\n{replayed}", first + 1);
    }
    assert!(replay.misses().is_empty(), "every question had its answer: {:?}", replay.misses());
    assert!(replay.unrecorded().is_empty());

    let entries = player.log.entries();
    let kinds: Vec<&Logged> = entries.iter().map(|entry| entry.event()).collect();
    assert!(kinds.iter().any(|event| matches!(event, Logged::FoldMade { .. })), "{kinds:#?}");
    assert!(kinds.iter().any(|event| matches!(event, Logged::ShapeSettled { .. })), "{kinds:#?}");
    assert!(kinds.iter().any(|event| matches!(event, Logged::Screen { screen: Screen::Throw })));
    assert!(kinds.iter().any(|event| matches!(event, Logged::ArrowSet { .. })), "{kinds:#?}");
    assert!(kinds.iter().any(|event| matches!(event, Logged::Thrown { .. })), "{kinds:#?}");
    assert!(kinds.iter().any(|event| matches!(event, Logged::Landed { .. })), "{kinds:#?}");
    assert!(kinds.iter().any(|event| matches!(event, Logged::Pressed { control, .. } if control == "menu-save")));
    assert!(kinds.iter().any(|event| matches!(event, Logged::ProgramKept { .. })));
    let message: Vec<&&Logged> =
        kinds.iter().filter(|event| matches!(event, Logged::TooSmall { .. } | Logged::LargeEnough)).collect();
    assert_eq!(message, [&&Logged::TooSmall { why: TooSmall::Window }, &&Logged::LargeEnough], "one line each");
    if std::env::var_os("PAPERPLANE_SHOW_JOURNAL").is_some() {
        println!("{}", player.log.event_lines().join("\n"));
        println!("{}", summary(&entries));
    }
}

/// A corner carried onto an edge leaves its line waiting, and "Fold" makes
/// it (D121): the log records the fold, and the replay of the input makes
/// it again.
#[test]
fn a_fold_made_by_carrying_a_corner_replays() {
    let mut player = Player::new(Watch::Nothing);
    player.click("plane-blank_sheet");
    player.click("gallery-fold");
    // "Mirror" off: the mirror image of a slanted fold of the blank sheet
    // is in its way.
    player.click("fold-mirror");
    let mut landmarks: Vec<Pos2> = player
        .core
        .controls()
        .marks()
        .iter()
        .filter(|(_, kind)| *kind == MarkKind::Landmark)
        .map(|(at, _)| *at)
        .collect();
    landmarks.sort_by(|a, b| a.y.total_cmp(&b.y));
    let (far, near) = (&landmarks[..3], &landmarks[landmarks.len() - 3..]);
    let left = |row: &[Pos2]| *row.iter().min_by(|a, b| a.x.total_cmp(&b.x)).expect("a row");
    let right = |row: &[Pos2]| *row.iter().max_by(|a, b| a.x.total_cmp(&b.x)).expect("a row");
    // The far left corner onto the right edge, between its marked points.
    player.drag(left(far), right(far).lerp(right(near), 0.3));
    assert!(player.core.app().plane.program().steps.is_empty(), "letting go folds nothing");
    player.click("fold-commit");
    player.advance(1.0);
    player.recorder.journal().flush();

    let steps = &player.core.app().plane.program().steps;
    assert_eq!(steps.len(), 1, "the line of the drag folded: {steps:?}");
    let entries = player.log.entries();
    assert!(entries.iter().any(|entry| matches!(entry.event(), Logged::FoldMade { .. })));
    assert_eq!(diverges(player.log.feeds(), &entries, &[]), None, "the replay folds the same");
}

/// Replays `feeds` and checks the replay against `recorded`, with lines
/// missing at `gaps`, as it goes.
fn diverges(
    feeds: Vec<paper_app::journal::feed::Feed>,
    recorded: &[paper_app::journal::event::Entry],
    gaps: &[Gap],
) -> Option<Divergence> {
    let (mut check, journal) = Check::new(recorded, gaps);
    let mut replay = Replay::recorded(feeds, journal, check.format()).expect("the record begins with its opening");
    while let Some(mut played) = replay.step(&mut |_, recorded| recorded) {
        check.after(&replay, &played);
        if let Played::Frame { output, .. } = &mut played {
            output.ui.textures_delta.clear();
        }
    }
    check.divergence().cloned()
}

/// Finding 1 of the review R10: a replay that leaves the recorded session
/// is found at the frame where it does, with what differs.
#[test]
fn a_replay_that_leaves_the_session_is_found_at_its_first_differing_frame() {
    let player = play(Watch::Nothing);
    let entries = player.log.entries();
    assert_eq!(diverges(player.log.feeds(), &entries, &[]), None, "the same build stays in the session");

    // The record loses the input from a few frames before the fold on: the
    // fold is never made again.
    let folded = entries.iter().find(|entry| matches!(entry.event(), Logged::FoldMade { .. })).expect("a fold");
    let from = folded.frame() - 2;
    let mut frame = 0;
    let feeds = player
        .log
        .feeds()
        .into_iter()
        .map(|feed| match feed {
            paper_app::journal::feed::Feed::Frame(mut record) => {
                frame += 1;
                if frame >= from {
                    record.events.clear();
                }
                paper_app::journal::feed::Feed::Frame(record)
            }
            other => other,
        })
        .collect();
    let divergence = diverges(feeds, &entries, &[]).expect("the replay leaves the session");
    assert!((from..=folded.frame()).contains(&divergence.frame), "{divergence:?}, input gone from frame {from}");
    assert!(divergence.what.contains("the record has"), "{divergence:?}");
}

#[test]
fn the_summary_numbers_throws_and_rows_and_names_the_frames_of_throw_ends() {
    let player = play(Watch::Nothing);
    let entries = player.log.entries();
    let text = summary(&entries);
    // Finding 2 of the review R10: a fold made with its mirror image is
    // two steps of the program and one row of the step list.
    assert!(text.contains("row 1 made: Valley folds, both sides"), "{text}");
    assert!(!text.contains("row 2 made"), "{text}");
    assert!(text.contains("saved as "), "{text}");
    assert!(text.contains("throw arrow set by its head: "), "{text}");
    assert!(text.contains("throw 1: "), "{text}");
    assert!(text.contains("throw 1 ended: "), "{text}");
    assert!(text.contains("Totals: 1 fold made"), "{text}");
    assert_eq!(text.matches("shape set").count(), 1, "only the hinge the player set: {text}");
    let session = read::bundle(&player.recorder.journal().whole().expect("in memory")).expect("reads");
    let frames = frames_of(&session, &[Moment::ThrowEnds, Moment::Frame(5)]);
    assert_eq!(frames.wanted.get(&5).map(String::as_str), Some("frame-000005.png"));
    assert!(frames.wanted.values().any(|name| name == "throw-1.png"), "{frames:?}");
    assert!(frames.skipped.is_empty(), "{frames:?}");
    assert!(session.files.iter().any(|(path, _)| path.ends_with("throw-1.ron")), "{:?}", session.files);

    // Pictures: at the throw's end, and at the time of day of the save.
    let saved =
        entries.iter().find(|entry| matches!(entry.event(), Logged::SavedAs { .. })).expect("the save is logged");
    let out = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("journal").join("pictures");
    let _ = std::fs::remove_dir_all(&out);
    let moments = [Moment::ThrowEnds, Moment::Clock(saved.clock().to_owned())];
    match pictures(&session, &moments, &out, false) {
        Ok(pictures) => {
            assert_eq!(pictures.divergence, None, "the replay stays in the session");
            assert_eq!(pictures.written.len(), 3, "{pictures:?}");
            assert!(out.join("throw-1.png").exists() && out.join("throw-2.png").exists());
            assert!(out.join(format!("at-{}.png", saved.clock().replace(':', "-"))).exists());
        }
        Err(PicturesError::NoGpu(error)) => {
            println!("SKIPPED the pictures of the replay: no graphics adapter ({error})")
        }
        Err(error) => panic!("the pictures of the replay: {error}"),
    }
}

/// The review's sessions with lines missing (R14, defect 1), copied from
/// its material: a browser download whose ring dropped 40 lines after the
/// `session` line, and a folder whose event log has a damaged line.
fn fixture(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/journal-fixtures").join(name)
}

/// Defect 1 of the review R14, its reading half: the review's sessions
/// with lines missing read, and the gaps are found where they are. They
/// were recorded by an older build and are not replayed ("Throw again" has
/// thrown at once there).
#[test]
fn the_review_sessions_with_lines_missing_read_with_their_gaps() {
    let dropped = read::bundle(&std::fs::read_to_string(fixture("ring-dropped.jsonl")).expect("the fixture"))
        .expect("the download reads");
    let damaged = read::folder(&fixture("damaged-middle")).expect("the folder reads");
    for (name, session, between) in
        [("dropped", &dropped, "between frame 0 and frame 88"), ("damaged", &damaged, "between frame 35 and frame 42")]
    {
        let gaps = session.last_load_gaps();
        assert_eq!(gaps.len(), 1, "{name}: {gaps:?}");
        let (check, _) = Check::new(session.last_load(), &gaps);
        assert!(check.notes().iter().any(|note| note.contains(between)), "{name}: {:?}", check.notes());
        assert!(session.notes().iter().any(|note| note.contains(between)), "{name}: {:?}", session.notes());
    }
    assert!(matches!(dropped.last_load_gaps()[0].missing, Missing::Dropped(40)));
}

/// A download of `player`'s session whose event log lost lines as `lose`
/// takes them; `lose` returns how many the browser's ring dropped at its
/// head, which the download's first line says.
fn download_losing(player: &Player, lose: impl FnOnce(&mut Vec<String>) -> u64) -> read::Session {
    let whole = player.recorder.journal().whole().expect("in memory");
    let input = whole.find("{\"section\":\"input\"").expect("the download has an input part");
    let (events, rest) = whole.split_at(input);
    let mut lines: Vec<String> = events.lines().skip(1).map(str::to_owned).collect();
    let dropped = lose(&mut lines);
    let head = match dropped {
        0 => "{\"section\":\"events\"}".to_owned(),
        dropped => format!("{{\"section\":\"events\",\"dropped\":{dropped}}}"),
    };
    read::bundle(&format!("{head}\n{}\n{rest}", lines.join("\n"))).expect("the download reads")
}

/// Defect 1 of the review R14: a line missing from the event log made the
/// replay "leave the session" at frame 0, though it stayed in it. Now the
/// check lets the replay pass where lines are known to be missing, says
/// where, and compares again from the next recorded line. The session has
/// both throws of D90 in it: "Throw again" and "Repeat the throw".
#[test]
fn a_replay_goes_on_over_lines_the_record_is_known_to_miss() {
    let player = play(Watch::Nothing);
    let entries = player.log.entries();
    let pressed = |name: &str| {
        entries.iter().any(|entry| matches!(entry.event(), Logged::Pressed { control, .. } if control == name))
    };
    let throws = entries.iter().filter(|entry| matches!(entry.event(), Logged::Thrown { .. })).count();
    assert!(pressed("throw-again") && pressed("throw-repeat") && throws == 2, "{entries:#?}");

    // The browser's ring keeps the `session` line in front and drops the
    // oldest lines after it; elsewhere a line in the middle is damaged.
    let mut head = 0;
    let dropped = download_losing(&player, |lines| {
        head = 40.min(lines.len() / 3);
        lines.drain(1..=head);
        head as u64
    });
    let damaged = download_losing(&player, |lines| {
        let middle = lines.len() / 2;
        let middle = &mut lines[middle];
        middle.truncate(middle.len() / 2);
        0
    });
    for (name, session) in [("dropped", &dropped), ("damaged", &damaged)] {
        let gaps = session.last_load_gaps();
        assert_eq!(gaps.len(), 1, "{name}: {gaps:?}");
        let (check, _) = Check::new(session.last_load(), &gaps);
        assert!(check.notes().iter().any(|note| note.contains("between frame")), "{name}: {:?}", check.notes());
        assert_eq!(diverges(session.feeds.clone(), session.last_load(), &gaps), None, "{name} stays in the session");
    }
    assert!(matches!(dropped.last_load_gaps()[0].missing, Missing::Dropped(lines) if lines == head as u64));
    assert!(matches!(damaged.last_load_gaps()[0].missing, Missing::Damaged(_)));

    // A session whose first lines are missing still gives its pictures,
    // at the end of both throws.
    let out = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("journal").join("pictures-dropped");
    let _ = std::fs::remove_dir_all(&out);
    match pictures(&dropped, &[Moment::ThrowEnds], &out, false) {
        Ok(pictures) => {
            assert_eq!(pictures.divergence, None);
            assert_eq!(pictures.written.len(), 2, "{pictures:?}");
        }
        Err(PicturesError::NoGpu(error)) => println!("SKIPPED the pictures: no graphics adapter ({error})"),
        Err(error) => panic!("the pictures of the replay: {error}"),
    }
}

/// The other half of defect 1: past a gap, a replay that really differs
/// from the record is still found.
#[test]
fn past_a_gap_a_real_difference_is_still_found() {
    let player = play(Watch::Nothing);
    let mut entries = player.log.entries();
    let landed = entries.iter().position(|entry| matches!(entry.event(), Logged::Landed { .. })).expect("a landing");
    // Ten lines go missing early on; the check is told so.
    let gap = Gap { at: 3, missing: Missing::Dropped(10) };
    let lost: Vec<_> = entries.drain(3..13).collect();
    let landed = landed - 10;
    assert_eq!(diverges(player.log.feeds(), &entries, std::slice::from_ref(&gap)), None);
    // Without being told, the check calls it a divergence: the record lost
    // what the replay wrote.
    assert!(diverges(player.log.feeds(), &entries, &[]).is_some());
    // Nor may the replay write more events there than lines were lost.
    let compared = lost.iter().filter(|entry| entry.event().replayed()).count() as u64;
    assert!(compared >= 2, "{lost:#?}");
    let fewer = Gap { at: 3, missing: Missing::Dropped(compared - 1) };
    let divergence = diverges(player.log.feeds(), &entries, &[fewer]).expect("one event too many");
    assert!(divergence.what.contains("more events than the record lost"), "{divergence:?}");
    // A landing that the replay does not meet is a divergence, gap or not.
    let frame = entries[landed].frame();
    let line = serde_json::to_string(&entries[landed]).expect("an entry writes");
    let other: paper_app::journal::event::Entry =
        serde_json::from_str(&line.replace("\"distance\":", "\"distance\":1")).expect("still an entry");
    entries[landed] = other;
    let divergence = diverges(player.log.feeds(), &entries, &[gap]).expect("the landing differs");
    assert_eq!(divergence.frame, frame, "{divergence:?}");
    assert!(divergence.what.contains("landing.distance"), "{divergence:?}");
}

/// The bundle text of a session as a build of format 6 would have written
/// it: the `session` line says format 6, every key 5 (this build's "Free")
/// is the key 4 that chose "Free" there, in the events and in the input
/// record, and a waiting line offers no squash.
fn as_format_6(bundle: &str) -> String {
    fn keys(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(fields) => {
                if fields.get("key").and_then(|key| key.as_str()) == Some("5") {
                    fields.insert("key".into(), "4".into());
                }
                fields.values_mut().for_each(keys);
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(keys),
            _ => {}
        }
    }
    let line = |line: &str| {
        let Ok(mut value) = serde_json::from_str::<serde_json::Value>(line) else { return line.to_owned() };
        keys(&mut value);
        match value["kind"].as_str() {
            Some("session") => value["format"] = 6.into(),
            Some("line_offered") => {
                if let Some(moves) = value["moves"].as_array_mut() {
                    moves.retain(|answer| answer["move"] != "squash");
                }
            }
            _ => {}
        }
        value.to_string()
    };
    bundle.lines().map(line).collect::<Vec<_>>().join("\n")
}

/// Finding 4 of the review R30: a session of format 6 that chose "Free"
/// with the key 4 and drew a line, which the list of moves answered
/// without the squash, replays in this build without leaving the session:
/// its key 4 chooses "Free" (key 5 here), not "Align", whose drag would
/// offer no line or another, and its `line_offered` is compared without
/// the squash. The session is recorded
/// by this build and written as format 6 would have written it.
#[test]
fn a_session_of_format_6_replays_its_key_4_as_free() {
    let mut player = Player::new(Watch::Nothing);
    player.click("plane-blank_sheet");
    player.click("gallery-fold");
    player.key(egui::Key::Num5);
    let mut landmarks: Vec<Pos2> = player
        .core
        .controls()
        .marks()
        .iter()
        .filter(|(_, kind)| *kind == MarkKind::Landmark)
        .map(|(at, _)| *at)
        .collect();
    landmarks.sort_by(|a, b| a.y.total_cmp(&b.y));
    player.drag(landmarks[0], landmarks[landmarks.len() - 1]);
    player.advance(0.5);
    player.recorder.journal().flush();
    let bundle = as_format_6(&player.recorder.journal().whole().expect("in memory"));
    let session = read::bundle(&bundle).expect("the format 6 session reads");
    let events = session.last_load();
    let has = |kind: &dyn Fn(&Logged) -> bool| events.iter().any(|entry| kind(entry.event()));
    assert!(has(&|event| matches!(event, Logged::Session(about) if about.format == 6)));
    assert!(has(&|event| matches!(event, Logged::Key { key } if key == "4")), "the session pressed the key 4");
    assert!(has(&|event| matches!(event, Logged::LineOffered { .. })), "a line waited");

    let (mut check, journal) = Check::new(events, &session.last_load_gaps());
    assert_eq!(check.format(), 6);
    let mut replay = Replay::recorded(session.feeds.clone(), journal, check.format()).expect("replays");
    while let Some(mut played) = replay.step(&mut |_, recorded| recorded) {
        check.after(&replay, &played);
        if let Played::Frame { output, .. } = &mut played {
            output.ui.textures_delta.clear();
        }
    }
    assert_eq!(check.divergence(), None, "the key 4 of format 6 chose \"Free\" again");
}

/// Defect 1 of the review R37: a session of format 7, from before the file
/// dialog (D127), that saved to a file natively replays to its end. Its
/// `give` answered `written`, the usual native way then and now; the
/// replay shows the same sentence, which fades as it did, so the press
/// after it, "Save as a copy" in the menu, lands where it did. The
/// fixture was recorded with memory files, whose `written` answer is the
/// one a native program of format 7 recorded, and stored with its
/// `session` line set to format 7.
#[test]
fn a_session_of_format_7_with_a_save_to_a_file_replays_to_its_end() {
    let text = std::fs::read_to_string(fixture("format-7-save-to-file.jsonl")).expect("the fixture");
    let session = read::bundle(&text).expect("the format 7 session reads");
    let events = session.last_load();
    let wrote = |event: &Logged| matches!(event, Logged::Notice { text } if text == "Wrote “Classic dart.paperplane” to the folder the memory.");
    assert!(events.iter().any(|entry| wrote(entry.event())), "the session saved to a file");
    let (mut check, journal) = Check::new(events, &session.last_load_gaps());
    assert_eq!(check.format(), 7);
    let mut replay = Replay::recorded(session.feeds.clone(), journal, check.format()).expect("replays");
    while let Some(mut played) = replay.step(&mut |_, recorded| recorded) {
        check.after(&replay, &played);
        if let Played::Frame { output, .. } = &mut played {
            output.ui.textures_delta.clear();
        }
    }
    assert_eq!(check.divergence(), None, "the save to a file of format 7 replays as it was played");
    assert!(replay.misses().is_empty(), "{:?}", replay.misses());
}
