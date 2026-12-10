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
        &paper_fold::Preset::ClassicDart.program(),
    );
    journal.landed(throw, Landing { distance: 1.0, seconds: 1.0, sentence: String::new(), speed: 6.0, bent: None });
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
    let throw = journal.thrown(ThrowHow::AimAndHold, &params, PaperName::Stiff, &program);
    assert_eq!(throw.get(), 1);
    journal
        .landed(throw, Landing { distance: 9.25, seconds: 1.5, sentence: "It glided.".into(), speed: 7.5, bent: None });
    let entries = log.entries();
    let Event::Thrown { file, settings, .. } = entries[1].event() else { panic!("{:?}", entries[1]) };
    assert_eq!(settings.speed, 7.5);
    let text = log.text(file).expect("the kept state is written");
    assert!(text.contains("--speed 7.5 "), "{text}");
    assert_eq!(paper_fold::parse_program(&text).expect("reads"), program);
    assert!(matches!(entries[2].event(), Event::Landed { throw, .. } if throw.get() == 1));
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
