//! The session journal: docs/architecture/logging.md (D63 to D65).
//!
//! | Module | What it holds |
//! |---|---|
//! | [`event`] | [`Event`], the typed events of the event log, and [`Entry`], one line of it. |
//! | [`feed`] | [`Feed`], one line of the input record: a call into the core with what it carried. |
//! | [`tape`] | The store and the plane files on tape, and played back in a replay. |
//! | [`record`] | [`Recorder`]: stands between a shell and the core, writes the input record and the events it can see. |
//! | [`observe`] | [`Observer`]: the events that follow from what the core shows after a frame. |
//! | [`kept`] | The text of a kept state: a fold program with a header that says how to fly it again. |
//! | [`sink`] | [`Sink`], where a journal goes, and [`MemorySink`] for tests. |
//! | `folder` | Natively: [`folder::FolderSink`], a folder per session with a writer thread, and the removal of old sessions. |
//! | `browser` | In the browser: the event log in a ring kept in `sessionStorage`, and the download. |
//! | [`ring`] | The ring of lines the browser keeps. |
//! | [`retention`] | Which old sessions go: a pure function. |
//! | [`read`] | A session read back from its folder or its downloaded file, to the last whole line. |
//! | [`summary`] | A session as a short timeline for a reader. |
//! | `replay` | Natively: the input record played into a fresh core, with pictures at the end of every throw and at given moments. |
//! | [`logger`] | The records of the `log` facade as events. |
//! | [`note`] | [`Noted`]: what only a screen knows, handed to the journal as data. |
//! | [`text`] | What the program tells the player about the session log. |
//! | [`time`] | Dates and the local time of day without a crate. |
//!
//! A [`Journal`] is a handle: cheap to clone, and when it is off every call
//! returns after one branch. Nothing here sends anything anywhere: the
//! folder sink writes files, the browser sink writes `sessionStorage` and
//! offers a download that the player starts.

#[cfg(target_arch = "wasm32")]
pub mod browser;
pub mod event;
pub mod feed;
#[cfg(not(target_arch = "wasm32"))]
pub mod folder;
pub mod kept;
pub mod logger;
pub mod note;
pub mod observe;
pub mod read;
pub mod record;
#[cfg(not(target_arch = "wasm32"))]
pub mod replay;
pub mod retention;
pub mod ring;
pub mod sink;
pub mod summary;
pub mod tape;
pub mod text;
pub mod time;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use paper_fold::FoldProgram;
use serde::{Deserialize, Serialize};
use web_time::Instant;

pub use event::{About, Entry, Event, Landing, PaperName, ReleaseName, ThrowHow, ThrowNumber, ThrowSettings};
pub use feed::{Feed, Opening};
pub use note::Noted;
pub use observe::Observer;
pub use record::Recorder;
pub use sink::{MemoryLog, MemorySink, Record, Sink};

use crate::core::FrameInput;

/// A frame that takes longer than this in the shell is written down as
/// slow: three frames at 60 per second, which a player notices.
pub const SLOW_FRAME: Duration = Duration::from_millis(50);

/// Which layers a journal writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Nothing.
    Off,
    /// The event log and the kept states.
    Events,
    /// The event log, the kept states and the input record.
    Full,
}

/// The environment variable that chooses the mode natively, as
/// `--journal` does: `off`, `events` or `full`.
pub const MODE_VARIABLE: &str = "PAPERPLANE_JOURNAL";

/// A mode named neither `off`, `events` nor `full`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is no journal mode; use off, events or full")]
pub struct UnknownMode(pub String);

impl Mode {
    /// The mode natively without an option or a variable, during the
    /// owner's testing (D65).
    pub const NATIVE_DEFAULT: Mode = Mode::Full;
    /// The mode in the browser without `?journal=full`.
    pub const BROWSER_DEFAULT: Mode = Mode::Events;

    pub fn parse(text: &str) -> Result<Mode, UnknownMode> {
        match text.trim() {
            "off" => Ok(Mode::Off),
            "events" => Ok(Mode::Events),
            "full" => Ok(Mode::Full),
            other => Err(UnknownMode(other.to_owned())),
        }
    }

    /// The mode natively: the option `--journal` if given, else the
    /// variable [`MODE_VARIABLE`] if set to something, else
    /// [`Mode::NATIVE_DEFAULT`]. A variable set to nothing, as by
    /// `PAPERPLANE_JOURNAL=` in a launcher, chooses nothing.
    pub fn native(option: Option<Mode>, variable: Option<&str>) -> Result<Mode, UnknownMode> {
        match (option, variable.filter(|text| !text.trim().is_empty())) {
            (Some(mode), _) => Ok(mode),
            (None, Some(text)) => Mode::parse(text),
            (None, None) => Ok(Mode::NATIVE_DEFAULT),
        }
    }

    /// The mode in the browser: the event log always, the input record
    /// with the URL parameter `journal=full`.
    pub fn browser(parameter: Option<&str>) -> Mode {
        if parameter.map(str::trim) == Some("full") { Mode::Full } else { Mode::BROWSER_DEFAULT }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Events => "events",
            Mode::Full => "full",
        }
    }
}

/// Where the session log of this session is kept, as the player reads it
/// (D65): the core says so in the menu entry "Session log", in the About
/// panel, and once in the notice strip.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum SessionLog {
    /// No session log, and nothing to tell of it: the headless runner and
    /// the tests.
    #[default]
    Off,
    /// No session log, for a reason the menu entry "Session log" tells.
    NotKept { why: NotKept },
    /// Natively: the session's folder.
    Folder { folder: String },
    /// In the browser: in the tab, until it closes.
    Browser,
}

/// Why a program that would keep a session log keeps none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum NotKept {
    /// `--journal off`, or the variable [`MODE_VARIABLE`] says `off`.
    SwitchedOff,
    /// It could not start: the sentence that says why.
    CannotStart { problem: String },
}

/// The journal of a session: a cheap handle that every part of the
/// program may hold. Off by default.
#[derive(Debug, Clone, Default)]
pub struct Journal {
    shared: Option<Arc<Shared>>,
}

#[derive(Debug)]
struct Shared {
    /// Whether the input record is written (mode "full").
    input: bool,
    state: Mutex<State>,
}

#[derive(Debug)]
struct State {
    sink: Box<dyn Sink>,
    /// The number of the frame that runs, from 1.
    frame: u64,
    /// Seconds since the first frame: the sum of the frames' `dt`.
    t: f64,
    /// When the frame that runs began, in the shell.
    frame_began: Option<Instant>,
    throws: u32,
    /// The local time the events' `clock` is in.
    wall: time::Wall,
    /// Kept states written so far: the number of the next file.
    kept: u32,
}

impl State {
    fn write_event(&mut self, event: Event) {
        let clock = self.wall.civil(time::unix_now()).time_of_day();
        let urgent = event.urgent();
        let entry = Entry::new(self.t, self.frame, clock, event);
        self.sink.write(Record::Event(entry));
        if urgent {
            self.sink.hurry();
        }
    }

    /// The path of the next kept state, such as `planes/0003-rest.ron`.
    fn next_kept(&mut self, what: &str) -> String {
        self.kept += 1;
        format!("planes/{:04}-{what}.ron", self.kept)
    }
}

impl Journal {
    /// A journal that writes nothing.
    pub fn off() -> Journal {
        Journal::default()
    }

    /// A journal into `sink` in the mode `about` names, which first writes
    /// `about`. Off for [`Mode::Off`].
    pub fn new(sink: impl Sink + 'static, about: About) -> Journal {
        let input = match about.mode {
            Mode::Off => return Journal::off(),
            Mode::Events => false,
            Mode::Full => true,
        };
        let wall = time::Wall::with_offset_seconds(about.utc_offset_minutes * 60);
        let mut state = State { sink: Box::new(sink), frame: 0, t: 0.0, frame_began: None, throws: 0, wall, kept: 0 };
        state.write_event(Event::Session(about));
        Journal { shared: Some(Arc::new(Shared { input, state: Mutex::new(state) })) }
    }

    pub fn is_on(&self) -> bool {
        self.shared.is_some()
    }

    /// Whether the input record is written.
    pub fn records_input(&self) -> bool {
        self.shared.as_ref().is_some_and(|shared| shared.input)
    }

    fn state(&self) -> Option<MutexGuard<'_, State>> {
        let shared = self.shared.as_ref()?;
        Some(shared.state.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Writes `event` at the time and frame that run now.
    pub fn emit(&self, event: Event) {
        if let Some(mut state) = self.state() {
            state.write_event(event);
        }
    }

    /// Writes the feed `make` gives, if the input record is written. The
    /// feed is only made then.
    pub fn feed(&self, make: impl FnOnce() -> Feed) {
        if !self.records_input() {
            return;
        }
        if let Some(mut state) = self.state() {
            state.sink.write(Record::Feed(make()));
        }
    }

    /// A frame begins with `input`: the clock moves on by its `dt`, and the
    /// input record gets the frame.
    pub fn frame(&self, input: &FrameInput) {
        let Some(mut state) = self.state() else { return };
        state.frame += 1;
        // As the core counts a pause: never negative, never not a number.
        state.t += if input.dt.is_finite() { input.dt.max(0.0) } else { 0.0 };
        state.frame_began = Some(Instant::now());
        if self.records_input() {
            state.sink.write(Record::Feed(Feed::Frame(feed::FrameRecord::of(input))));
        }
    }

    /// The frame that [`Journal::frame`] began has ended in the shell: a
    /// slow one is written down.
    pub fn frame_done(&self) {
        let Some(mut state) = self.state() else { return };
        if let Some(began) = state.frame_began.take() {
            let cost = began.elapsed();
            if cost > SLOW_FRAME {
                state.write_event(Event::SlowFrame { cost_ms: cost.as_secs_f64() * 1e3 });
            }
        }
    }

    /// A throw of `program` with `params` left the hand, of `paper` and in
    /// the shape `release`: writes the kept state, a plane file that
    /// `paper-cli` flies again, and the `thrown` event. The number it
    /// returns is what [`Journal::landed`] takes.
    pub fn thrown(
        &self,
        how: ThrowHow,
        params: &paper_flight::ThrowParams,
        paper: PaperName,
        release: Option<ReleaseName>,
        stiffness: f64,
        program: &FoldProgram,
    ) -> ThrowNumber {
        let Some(mut state) = self.state() else { return ThrowNumber::new(0) };
        state.throws += 1;
        let number = ThrowNumber::new(state.throws);
        let settings = ThrowSettings::from(params);
        let file = state.next_kept(&format!("throw-{}", number.get()));
        // Copy paper goes unnamed, as it did before the slider (request 186).
        let stiffness = (stiffness != 1.0).then_some(stiffness);
        let header = kept::throw_header(&number, &settings, paper, stiffness, &file);
        let text = kept::program_text(program, &kept::moment(state.t, state.frame), &header);
        state.sink.write(Record::File { path: file.clone(), text });
        state.write_event(Event::Thrown { throw: number.copy(), how, settings, paper, release, stiffness, file });
        number
    }

    /// The throw `throw` ended as `landing` says.
    pub fn landed(&self, throw: ThrowNumber, landing: Landing) {
        self.emit(Event::Landed { throw, landing });
    }

    /// The line that waits is refused (see [`Event::FoldRefused`]): keeps
    /// the first `at_step` steps of `program` with the refused `steps`
    /// after them, and writes the event. The line follows the row
    /// `after_row` of the step list.
    pub fn refused(&self, program: &FoldProgram, refusal: Refused, after_row: Option<usize>) {
        let Some(mut state) = self.state() else { return };
        let Refused { at_step, part, steps, reason, error, at } = refusal;
        let file = (!steps.is_empty()).then(|| {
            let file = state.next_kept("refused");
            let kept: Vec<_> = program.steps.iter().take(at_step).chain(&steps).cloned().collect();
            let asked = FoldProgram { steps: kept, ..program.clone() };
            let header = kept::refused_header(part, &reason, &error);
            let text = kept::program_text(&asked, &kept::moment(state.t, state.frame), &header);
            state.sink.write(Record::File { path: file.clone(), text });
            file
        });
        state.write_event(Event::FoldRefused { at_step, after_row, part: Some(part), steps, reason, error, at, file });
    }

    /// The fold program came to rest after a change: writes its kept state
    /// and the event that names it.
    pub fn keep_program(&self, program: &FoldProgram) {
        let Some(mut state) = self.state() else { return };
        let file = state.next_kept("rest");
        let text = kept::program_text(program, &kept::moment(state.t, state.frame), &[]);
        state.sink.write(Record::File { path: file.clone(), text });
        state.write_event(Event::ProgramKept { file });
    }

    /// The program panicked: writes the event and flushes. Safe to call
    /// from a panic hook. The journal's lock is held only while a call of
    /// the journal runs, so the panic event is lost in two cases (D65):
    /// the panic came from inside the journal, whose lock the panicking
    /// thread still holds; or natively another thread holds the lock for
    /// longer than [`PANIC_WAIT`]. It writes nothing then rather than wait
    /// for ever; the terminal still shows the panic.
    pub fn panicked(&self, message: String, place: Option<String>) {
        let Some(shared) = &self.shared else { return };
        let Some(mut state) = lock_soon(&shared.state) else { return };
        state.write_event(Event::Panic { message, place });
        state.sink.flush();
    }

    /// Writes everything so far to where the journal goes, before the
    /// program closes or the page hides. Natively this waits for the
    /// writer thread, at most a second.
    pub fn flush(&self) {
        if let Some(mut state) = self.state() {
            state.sink.flush();
        }
    }

    /// The first thing the sink could not write, and why, if any.
    pub fn trouble(&self) -> Option<String> {
        self.state().and_then(|state| state.sink.trouble())
    }

    /// The whole session as one file of JSON Lines, where the sink keeps
    /// it in memory: the browser and the tests. See [`read::bundle`].
    pub fn whole(&self) -> Option<String> {
        self.state().and_then(|state| state.sink.whole())
    }
}

/// How long a panic waits natively for the journal's lock, held by
/// another thread, before it gives up its event.
pub const PANIC_WAIT: Duration = Duration::from_millis(100);

/// The lock of `state`, if it is free now or, natively, within
/// [`PANIC_WAIT`]; a poisoned lock is taken all the same. In the browser
/// there is one thread: a lock held is held by the panicking call itself.
fn lock_soon(state: &Mutex<State>) -> Option<MutexGuard<'_, State>> {
    let began = Instant::now();
    loop {
        match state.try_lock() {
            Ok(state) => return Some(state),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => {
                if cfg!(target_arch = "wasm32") || began.elapsed() >= PANIC_WAIT {
                    return None;
                }
                #[cfg(not(target_arch = "wasm32"))]
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

/// A refused fold line, as [`Journal::refused`] keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    pub at_step: usize,
    /// What of the line the engine refused.
    pub part: event::RefusedPart,
    pub steps: Vec<paper_fold::Step>,
    pub reason: String,
    pub error: String,
    pub at: Option<[f64; 2]>,
}

#[cfg(test)]
mod tests;
