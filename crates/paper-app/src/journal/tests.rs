//! The journal handle: its modes, its clock, throws and kept states.

use super::event::{Event, PaperName, ThrowHow};
use super::time::Wall;
use super::*;

fn about(mode: Mode) -> About {
    About::now(mode, "test".into(), Wall::UTC)
}

fn frame(dt: f64) -> FrameInput {
    FrameInput { raw: egui::RawInput::default(), size: [640, 480], scale: 1.0, dt, touch: false }
}

#[test]
fn modes_come_from_the_option_then_the_variable_then_the_default() {
    assert_eq!(Mode::native(Some(Mode::Off), Some("full")), Ok(Mode::Off));
    assert_eq!(Mode::native(None, Some("events")), Ok(Mode::Events));
    assert_eq!(Mode::native(None, None), Ok(Mode::Full), "on during the owner's testing (D65)");
    assert_eq!(Mode::native(None, Some("loud")), Err(UnknownMode("loud".into())));
    // Finding 12 of the review R10: `PAPERPLANE_JOURNAL=` switched the log off.
    assert_eq!(Mode::native(None, Some("")), Ok(Mode::Full), "a variable set to nothing chooses nothing");
    assert_eq!(Mode::native(None, Some("  ")), Ok(Mode::Full));
    assert_eq!(Mode::browser(Some("full")), Mode::Full);
    assert_eq!(Mode::browser(Some("off")), Mode::Events, "the browser keeps its event log");
    assert_eq!(Mode::browser(None), Mode::Events);
}

#[test]
fn an_off_journal_writes_nothing_and_hands_out_throws_all_the_same() {
    let journal = Journal::off();
    assert!(!journal.is_on() && !journal.records_input());
    journal.frame(&frame(0.1));
    let throw = journal.thrown(
        ThrowHow::Exact,
        &paper_flight::ThrowParams::default(),
        PaperName::Stiff,
        None,
        1.0,
        &paper_fold::Preset::ClassicDart.program(),
    );
    journal.landed(
        throw,
        Landing {
            distance: 1.0,
            seconds: 1.0,
            sentence: String::new(),
            speed: 6.0,
            bent: None,
            at_fold: None,
            between_folds: None,
        },
    );
    assert!(journal.whole().is_none());
    let (sink, log) = MemorySink::new();
    assert!(!Journal::new(sink, about(Mode::Off)).is_on());
    assert!(log.event_lines().is_empty());
}

#[test]
fn entries_carry_the_programs_clock_the_frame_and_the_time_of_day() {
    let (sink, log) = MemorySink::new();
    let journal = Journal::new(sink, about(Mode::Events));
    journal.frame(&frame(0.25));
    journal.frame(&frame(f64::NAN));
    journal.frame(&frame(0.5));
    journal.emit(Event::Lightened);
    let entries = log.entries();
    assert!(matches!(entries[0].event(), Event::Session(about) if about.typed_text_recorded));
    let last = entries.last().expect("two entries");
    assert_eq!((last.t(), last.frame()), (0.75, 3));
    assert_eq!(last.clock().len(), "14:30:12".len(), "{}", last.clock());
    assert!(log.feeds().is_empty(), "no input record in mode events");
}

#[test]
fn a_throw_keeps_a_plane_that_paper_cli_flies_and_its_landing_names_it() {
    let (sink, log) = MemorySink::new();
    let journal = Journal::new(sink, about(Mode::Full));
    let program = paper_fold::Preset::ClassicDart.program();
    let params = paper_flight::ThrowParams { speed: 7.5, ..Default::default() };
    let throw = journal.thrown(ThrowHow::AimAndHold, &params, PaperName::Stiff, None, 1.0, &program);
    assert_eq!(throw.get(), 1);
    journal.landed(
        throw,
        Landing {
            distance: 9.25,
            seconds: 1.5,
            sentence: "It glided.".into(),
            speed: 7.5,
            bent: None,
            at_fold: None,
            between_folds: None,
        },
    );
    let entries = log.entries();
    let Event::Thrown { file, settings, .. } = entries[1].event() else { panic!("{:?}", entries[1]) };
    assert_eq!(settings.speed, 7.5);
    let text = log.text(file).expect("the kept state is written");
    assert!(text.contains("--speed 7.5 "), "{text}");
    assert_eq!(paper_fold::parse_program(&text).expect("reads"), program);
    assert!(matches!(entries[2].event(), Event::Landed { throw, .. } if throw.get() == 1));
}

/// The `thrown` line names the shape a throw left the hand in (D61), and
/// leaves it out for a plane without a bending model. A line of a journal
/// that predates the field reads as one without it. The summary says what
/// the result card says of bending paper that left the hand unbent.
#[test]
fn a_thrown_line_names_the_release_and_older_lines_read_without_it() {
    let (sink, log) = MemorySink::new();
    let journal = Journal::new(sink, about(Mode::Events));
    let program = paper_fold::Preset::ClassicDart.program();
    let params = paper_flight::ThrowParams::default();
    journal.thrown(ThrowHow::Exact, &params, PaperName::Bending, Some(ReleaseName::Unsettled), 1.0, &program);
    journal.thrown(ThrowHow::Exact, &params, PaperName::Stiff, Some(ReleaseName::Unsettled), 1.0, &program);
    journal.thrown(ThrowHow::Exact, &params, PaperName::Bending, Some(ReleaseName::Balanced), 1.0, &program);
    journal.thrown(ThrowHow::Exact, &params, PaperName::Stiff, None, 1.0, &program);
    let lines = log.event_lines();
    assert!(lines[1].contains(r#""release":"unsettled""#), "{}", lines[1]);
    assert!(lines[3].contains(r#""release":"balanced""#), "{}", lines[3]);
    assert!(!lines[4].contains("release"), "no bending model, no field: {}", lines[4]);

    let summary = super::summary::summary(&log.entries());
    let unbent = crate::throw_stage::text::LEFT_UNBENT;
    assert_eq!(summary.matches(unbent).count(), 1, "only bending paper that left unbent: {summary}");
    assert!(summary.lines().any(|line| line.contains("throw 1:") && line.contains(unbent)), "{summary}");

    let older = r#"{"t":1.0,"frame":60,"clock":"12:00:00","kind":"thrown","throw":1,"how":"exact","settings":{"speed":6.0,"heading":0.0,"elevation":10.0,"pitch":5.0,"bank":0.0,"yaw":0.0,"height":1.8},"paper":"bending","file":"planes/0001-throw-1.ron"}"#;
    let entry: Entry = serde_json::from_str(older).expect("an older line reads");
    assert!(matches!(entry.event(), Event::Thrown { release: None, paper: PaperName::Bending, .. }), "{entry:?}");
}

#[test]
fn a_session_in_memory_reads_back_whole_from_its_one_file() {
    let (sink, _) = MemorySink::new();
    let journal = Journal::new(sink, about(Mode::Full));
    journal.frame(&frame(0.1));
    journal.keep_program(&paper_fold::Preset::ClassicDart.program());
    let session = read::bundle(&journal.whole().expect("memory keeps it")).expect("reads");
    assert_eq!(session.events.len(), 2);
    assert_eq!(session.feeds.len(), 1);
    assert_eq!(session.files.len(), 1);
    assert!(session.cut.is_empty());
}

#[test]
fn a_panic_inside_the_journal_does_not_wait_for_its_own_lock() {
    let (sink, log) = MemorySink::new();
    let journal = Journal::new(sink, about(Mode::Events));
    let held = journal.state().expect("on");
    journal.panicked("boom".into(), None);
    drop(held);
    journal.panicked("boom".into(), Some("here.rs:1".into()));
    let panics = log.entries().into_iter().filter(|entry| matches!(entry.event(), Event::Panic { .. })).count();
    assert_eq!(panics, 1, "only the one that could take the lock");
}

/// R9's finding 9: the gallery reads every saved plane each time it opens.
/// A text read again goes on tape once and by its key after that, and a
/// replay hands out the same text.
#[test]
fn a_text_read_again_goes_on_tape_once_and_plays_back() {
    use crate::storage::{Key, MemoryStore, Store};
    use tape::{Answers, PlayedStore, StoreAnswer, TapedStore};
    let (sink, log) = MemorySink::new();
    let mut inner = MemoryStore::default();
    inner.write(Key::Work, "a plane").expect("written");
    let mut store = TapedStore::new(Box::new(inner), Journal::new(sink, about(Mode::Full)));
    let reads = |store: &dyn Store| (0..3).map(|_| store.read(Key::Work).expect("reads")).collect::<Vec<_>>();
    let before = reads(&store);
    store.write(Key::Work, "changed").expect("written");
    let after = reads(&store);

    let feeds = log.feeds();
    let taped: Vec<&StoreAnswer> = feeds
        .iter()
        .filter_map(|feed| match feed {
            Feed::Store { answer } => Some(answer),
            _ => None,
        })
        .collect();
    let texts = taped.iter().filter(|answer| matches!(answer, StoreAnswer::Read { answer: Ok(Some(_)), .. })).count();
    let again = taped.iter().filter(|answer| matches!(answer, StoreAnswer::ReadAgain { .. })).count();
    assert_eq!((texts, again), (2, 4), "each text once, then by its key: {taped:#?}");

    let mut answers = Answers::default();
    for feed in &feeds {
        answers.push(feed);
    }
    let mut played = PlayedStore::new(std::sync::Arc::new(std::sync::Mutex::new(answers)));
    assert_eq!(reads(&played), before);
    played.write(Key::Work, "changed").expect("the write is answered");
    assert_eq!(reads(&played), after);
    assert_eq!(after, vec![Some("changed".to_owned()); 3]);
}

/// A sink that keeps what it was handed, and when it was told to hurry.
#[derive(Debug, Clone, Default)]
struct Hurried(Arc<Mutex<Vec<String>>>);

impl Sink for Hurried {
    fn write(&mut self, record: Record) {
        if let Record::Event(entry) = record {
            let kind = serde_json::to_value(entry.event()).expect("plain data")["kind"].to_string();
            self.0.lock().expect("one thread").push(kind);
        }
    }

    fn flush(&mut self) {}

    fn hurry(&mut self) {
        self.0.lock().expect("one thread").push("hurry".into());
    }

    fn trouble(&self) -> Option<String> {
        None
    }
}

/// Defect 3 of the review R14: a kill right after a throw lost its
/// `thrown` line, which waited up to two seconds to be written. The
/// events a complaint is about go out at once; the others within a second.
#[test]
fn a_throw_its_landing_and_a_refusal_go_out_at_once_and_a_press_waits() {
    let sink = Hurried::default();
    let journal = Journal::new(sink.clone(), about(Mode::Events));
    journal.emit(Event::Pressed { control: "throw".into(), at: [1.0, 2.0] });
    let program = paper_fold::Preset::ClassicDart.program();
    let throw =
        journal.thrown(ThrowHow::Exact, &paper_flight::ThrowParams::default(), PaperName::Stiff, None, 1.0, &program);
    journal.landed(
        throw,
        Landing {
            distance: 1.0,
            seconds: 1.0,
            sentence: String::new(),
            speed: 6.0,
            bent: None,
            at_fold: None,
            between_folds: None,
        },
    );
    let refusal = Refused {
        at_step: 0,
        part: event::RefusedPart::Fold,
        steps: Vec::new(),
        reason: "No.".into(),
        error: "NoSpine".into(),
        at: None,
    };
    journal.refused(&program, refusal, Some(0));
    let written = sink.0.lock().expect("one thread").clone();
    assert_eq!(
        written,
        ["\"session\"", "\"pressed\"", "\"thrown\"", "hurry", "\"landed\"", "hurry", "\"fold_refused\"", "hurry"]
    );
}

/// D115: format 10 writes the switch "Forces" as a line of its own, and
/// the summary names it. (Review finding L1: the half that read a format 9
/// line without it could not fail, since the reader ignores the format
/// number; it is gone.)
#[test]
fn the_switch_forces_is_a_line_of_its_own() {
    let (sink, log) = MemorySink::new();
    let journal = Journal::new(sink, about(Mode::Events));
    journal.emit(Event::Forces { on: true });
    let lines = log.event_lines();
    assert!(lines[1].contains(r#""kind":"forces","on":true"#), "{}", lines[1]);
    assert!(super::summary::summary(&log.entries()).contains("force arrows on"));
}

/// Review finding H3: a throw of paper other than copy paper names its
/// stiffness in the `thrown` line, in the summary and in the call of the
/// kept state; copy paper names none.
#[test]
fn a_throw_of_softer_paper_names_its_stiffness() {
    let program = paper_fold::Preset::ClassicDart.program();
    let line = |stiffness: f64| {
        let (sink, log) = MemorySink::new();
        let journal = Journal::new(sink, about(Mode::Events));
        journal.thrown(
            ThrowHow::Exact,
            &paper_flight::ThrowParams::default(),
            PaperName::Bending,
            None,
            stiffness,
            &program,
        );
        let file = log.entries().iter().find_map(|entry| match entry.event() {
            Event::Thrown { file, .. } => Some(file.clone()),
            _ => None,
        });
        let kept = log.text(&file.expect("a thrown line")).expect("the kept state");
        (log.event_lines()[1].clone(), super::summary::summary(&log.entries()), kept)
    };
    let (soft, summary, kept) = line(0.25);
    assert!(soft.contains(r#""stiffness":0.25"#), "{soft}");
    assert!(summary.contains("0.25× copy paper"), "{summary}");
    assert!(kept.lines().any(|line| line.contains("--bending --stiffness 0.25")), "{kept}");
    let (copy, _, kept) = line(1.0);
    assert!(!copy.contains("stiffness") && !kept.contains("--stiffness"), "{copy}");
}
