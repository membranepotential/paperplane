//! The input record played into a fresh core (D64). On the build that
//! wrote it, the core reaches the same state after every frame; the test
//! `tests/journal_replay.rs` checks that. On another build, or with a
//! record that misses something, it may not: [`Check`] compares the events
//! the replay writes with the recorded ones and finds where it left the
//! session. [`pictures`] replays a session with a GPU and writes the frames
//! a reader asks for: the end of every throw, a frame by its number, or a
//! moment by its time of day; it says loudly when the replay left the
//! session, and names the pictures from there on unreliable.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use paper_render::{Gpu, Renderer, UiFrame};

use super::event::{About, Entry, Event};
use super::feed::{Feed, OpeningError};
use super::read::{Gap, Missing, Session};
use super::tape::{Answers, Miss, PlayedFiles, PlayedStore, SharedAnswers};
use super::time::Wall;
use super::{Journal, MemoryLog, MemorySink, Mode, Recorder};
use crate::core::{Core, FrameOutput};
use crate::pictures::{PictureJob, PictureTextures, Rendered};
use crate::state::KeepWork;

/// Why a replay cannot start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReplayError {
    #[error("the input record is empty or does not begin with its opening")]
    NoOpening,
    #[error(transparent)]
    Opening(#[from] OpeningError),
}

/// A replay in progress.
#[derive(Debug)]
pub struct Replay {
    core: Core,
    /// Every call goes through it: a replay may keep a journal of its own,
    /// which a determinism check compares with the recorded one.
    recorder: Recorder,
    feeds: std::vec::IntoIter<Feed>,
    answers: SharedAnswers,
    /// The number of the last frame, from 1.
    frame: u64,
    /// The program's clock after the last frame.
    t: f64,
    /// The picture the last frame asked for.
    job: Option<PictureJob>,
    /// Questions without a recorded answer, by frame: where the replay left
    /// the recorded session.
    misses: Vec<(u64, Miss)>,
    /// Input events the record could not keep, by frame.
    unrecorded: Vec<(u64, String)>,
    /// The format of the record (see [`super::event::FORMAT`]).
    format: u32,
}

/// What one step of a replay did.
#[derive(Debug)]
pub enum Played {
    /// A frame ran.
    Frame { number: u64, t: f64, size: [u32; 2], output: Box<FrameOutput> },
    /// Another call ran.
    Call,
}

impl Replay {
    /// A replay of `feeds` recorded by this build, whose first is the
    /// opening.
    pub fn new(feeds: Vec<Feed>) -> Result<Replay, ReplayError> {
        Replay::recorded(feeds, Journal::off(), super::event::FORMAT)
    }

    /// A replay of `feeds`, recorded in `format`, that keeps its own
    /// `journal`, as the window does: on the build that recorded the feeds
    /// it writes the same events. The keys of an older format are played
    /// as they meant there ([`as_this_build_reads`]).
    pub fn recorded(feeds: Vec<Feed>, journal: Journal, format: u32) -> Result<Replay, ReplayError> {
        let mut feeds = feeds.into_iter();
        let Some(Feed::Opening(opening)) = feeds.next() else { return Err(ReplayError::NoOpening) };
        let core = opening.core()?;
        let mut recorder = Recorder::new(journal);
        recorder.open(&opening, &core);
        Ok(Replay {
            core,
            recorder,
            feeds,
            answers: Arc::new(Mutex::new(Answers::default())),
            frame: 0,
            t: 0.0,
            job: None,
            misses: Vec::new(),
            unrecorded: Vec::new(),
            format,
        })
    }

    pub fn core(&self) -> &Core {
        &self.core
    }

    pub fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    /// Every question the core asked that the record had no answer for.
    /// Empty for a replay that stayed in the recorded session.
    pub fn misses(&self) -> &[(u64, Miss)] {
        &self.misses
    }

    /// Input events the record could not keep, by frame and kind.
    pub fn unrecorded(&self) -> &[(u64, String)] {
        &self.unrecorded
    }

    /// Plays the next call with the answers recorded during it. `render`
    /// gives the picture of a gallery job: the recorded outcome, or one
    /// rendered anew. `None` at the end of the record.
    pub fn step(&mut self, render: &mut dyn FnMut(&PictureJob, Rendered) -> Rendered) -> Option<Played> {
        let call = self.feeds.next()?;
        {
            let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
            while let Some(answer) = self.feeds.as_slice().first().filter(|feed| !feed.is_call()) {
                answers.push(answer);
                self.feeds.next();
            }
        }
        let played = match call {
            Feed::Opening(_) => Played::Call,
            Feed::Frame(record) => {
                self.frame += 1;
                self.t += if record.dt.is_finite() { record.dt.max(0.0) } else { 0.0 };
                let unrecorded = record.events.iter().filter_map(|event| match event {
                    super::feed::EventRecord::Unrecorded { kind } => Some((self.frame, kind.clone())),
                    _ => None,
                });
                self.unrecorded.extend(unrecorded);
                let output = self.recorder.frame(&mut self.core, as_this_build_reads(record.input(), self.format));
                self.job.clone_from(&output.pictures.job);
                Played::Frame { number: self.frame, t: self.t, size: record.size, output: Box::new(output) }
            }
            Feed::Graphics { api, adapter, software } => {
                let graphics = crate::graphics::Graphics { api: api.into(), adapter, software };
                self.recorder.set_graphics(&mut self.core, graphics);
                Played::Call
            }
            Feed::Lighten => {
                self.recorder.lighten(&mut self.core);
                Played::Call
            }
            Feed::OutOfMemory => {
                self.recorder.tell_out_of_memory(&mut self.core);
                Played::Call
            }
            Feed::GpuReplaced => {
                self.recorder.gpu_replaced(&mut self.core);
                Played::Call
            }
            Feed::KeepNow => {
                self.recorder.keep_now(&mut self.core);
                Played::Call
            }
            Feed::CloseWindow => {
                self.recorder.close_window(&mut self.core);
                Played::Call
            }
            Feed::Picture { outcome } => {
                if let Some(job) = self.job.take() {
                    let rendered = render(&job, outcome.into());
                    self.recorder.picture_ready(&mut self.core, job, rendered);
                }
                Played::Call
            }
            Feed::AttachStorage { seed, restore, store_place, files_place } => {
                let store = PlayedStore::new(Arc::clone(&self.answers));
                let files = PlayedFiles::new(Arc::clone(&self.answers), files_place.into());
                let keep = if restore { KeepWork::Restore } else { KeepWork::Never };
                let (store, files) = (Box::new(store), Box::new(files));
                self.recorder.attach_storage(&mut self.core, store, files, store_place.into(), seed, keep);
                Played::Call
            }
            Feed::OpenFile { picked } => {
                self.recorder.open_file(&mut self.core, picked.into());
                Played::Call
            }
            Feed::LogIncomplete { what } => {
                self.recorder.log_incomplete(&mut self.core, what);
                Played::Call
            }
            Feed::Store { .. } | Feed::Files { .. } => Played::Call,
        };
        let misses = self.answers.lock().unwrap_or_else(PoisonError::into_inner).take_misses();
        self.misses.extend(misses.into_iter().map(|miss| (self.frame, miss)));
        Some(played)
    }

    /// Plays the record to its end, with the recorded pictures.
    pub fn run(&mut self) {
        while let Some(played) = self.step(&mut |_, recorded| recorded) {
            if let Played::Frame { mut output, .. } = played {
                // Nothing draws; egui insists that its texture changes are
                // handled or dropped on purpose.
                output.ui.textures_delta.clear();
            }
        }
    }
}

pub use super::read::Moment;

/// The input of a frame recorded in `format`, as this build reads it.
/// Format 7 gave the key 4 to "Align" and moved "Free" from 4 to 5 (D112):
/// a key 4 of an older record is this build's 5, and its key 5, which did
/// nothing there, is dropped. Keys with modifiers stay as they are.
fn as_this_build_reads(mut input: crate::core::FrameInput, format: u32) -> crate::core::FrameInput {
    if format < 7 {
        input.raw.events.retain_mut(|event| match event {
            egui::Event::Key { key, modifiers, .. } if modifiers.is_none() => match *key {
                egui::Key::Num4 => {
                    *key = egui::Key::Num5;
                    true
                }
                egui::Key::Num5 => false,
                _ => true,
            },
            _ => true,
        });
    }
    input
}

/// Where a replay left the recorded session (D64): the first frame at
/// which its events or its questions differ from the record's. From there
/// on its pictures show another session.
#[derive(Debug, Clone, PartialEq)]
pub struct Divergence {
    pub frame: u64,
    /// What differs: the event the record has and the one the replay
    /// wrote, or the question the record has no answer for.
    pub what: String,
}

/// An event as [`Check`] compares it: its frame and its JSON. `None` for
/// one it does not compare.
///
/// A log of an older format (see [`super::event::FORMAT`]) lacks what
/// later formats added, and wrote some events otherwise. Against such a log
/// the check compares only what both formats write alike.
fn compared(entry: &Entry, format: u32) -> Option<(u64, serde_json::Value)> {
    // The kinds of events a format wrote otherwise than the one before it,
    // with the last such format. Format 2 added the notice of the first
    // frame and the keys of a frame that types text, and stopped writing
    // `saved_as` for an opened file and naming a control behind an open
    // dialog as pressed; format 5 names the control a press began on, and
    // the place beside a dialog or the menu; format 6 writes when the
    // screen is too small and large enough again.
    const CHANGED: [(&str, u32); 8] = [
        ("notice", 2),
        ("saved_as", 2),
        ("pressed", 5),
        ("key", 2),
        ("typed", 2),
        ("trouble", 2),
        ("too_small", 6),
        ("large_enough", 6),
    ];
    if !entry.event().replayed() {
        return None;
    }
    let mut value = serde_json::to_value(entry.event()).ok()?;
    let kind = value["kind"].as_str().unwrap_or_default();
    if CHANGED.iter().any(|(changed, since)| *changed == kind && format < *since) {
        return None;
    }
    // Format 7 added the squash to the moves a line offers (D113).
    if format < 7
        && kind == "line_offered"
        && let Some(moves) = value["moves"].as_array_mut()
    {
        moves.retain(|answer| answer["move"] != "squash");
    }
    without_added(&mut value, format);
    Some((entry.frame(), value))
}

/// A recorded `key` event as the replay writes it again: the replay plays
/// the keys of an older format as they meant there ([`as_this_build_reads`]),
/// so a key 4 of a format before 7 is written as 5, and its key 5, which
/// the replay drops, not at all.
fn keys_as_played(mut value: serde_json::Value, format: u32) -> Option<serde_json::Value> {
    if format < 7 && value["kind"] == "key" {
        if value["key"] == "5" {
            return None;
        }
        if value["key"] == "4" {
            value["key"] = "5".into();
        }
    }
    Some(value)
}

/// `value` without the fields formats after `format` added, at any depth:
/// a `shelf` event holds its action as an object of its own.
fn without_added(value: &mut serde_json::Value, format: u32) {
    // Each field with the format that added it.
    const ADDED: [(&str, u32); 12] = [
        ("row", 2),
        ("rows", 2),
        ("after_row", 2),
        ("part", 2),
        ("release", 3),
        ("sliders", 4),
        ("plane_name", 4),
        ("old_name", 4),
        ("copy", 4),
        ("stiffness", 10),
        ("at_fold", 10),
        ("between_folds", 10),
    ];
    if let Some(fields) = value.as_object_mut() {
        fields.retain(|key, _| !ADDED.iter().any(|(added, since)| added == key && format < *since));
        fields.values_mut().for_each(|field| without_added(field, format));
    }
}

/// What [`Check`] expects of the replay next.
#[derive(Debug)]
enum Expected {
    /// A recorded event: its frame and its JSON.
    Event(u64, serde_json::Value),
    /// Recorded lines are missing here (a [`Gap`], or the end of a log that
    /// stops without `ended`). What the replay writes before it meets the
    /// next recorded event, by the frame of that event, is not compared,
    /// but it may be no more than the lines missing: one event per line.
    /// `left` counts down how many more it may be; `None` where nobody
    /// knows, past the last line of a log that stops open.
    Gap { left: Option<u64> },
}

/// Compares the events a replay writes with the recorded ones as it goes:
/// those a replay writes again ([`Event::replayed`]), in order, each in
/// the same frame. Where recorded lines are known to be missing, it lets
/// as many of the replay's events pass as lines are missing, until it
/// meets the next recorded one. The first difference is the
/// [`Divergence`].
#[derive(Debug)]
pub struct Check {
    /// The format of the recorded log.
    format: u32,
    expected: Vec<Expected>,
    /// The next of `expected` to meet.
    next: usize,
    replayed: MemoryLog,
    /// The replayed lines compared so far.
    seen: usize,
    divergence: Option<Divergence>,
    /// Where the check cannot compare, in sentences for the reader.
    notes: Vec<String>,
}

impl Check {
    /// A check of a replay against `recorded`, the events of the page load
    /// whose input record it plays, with lines missing at `gaps` (counted
    /// in `recorded`: [`Session::last_load_gaps`]); and the journal the
    /// replay keeps. A log without `ended` stops open: what the replay
    /// writes after its last line is not compared.
    pub fn new(recorded: &[Entry], gaps: &[Gap]) -> (Check, Journal) {
        let (sink, replayed) = MemorySink::new();
        let journal = Journal::new(sink, About::now(Mode::Events, "a replay".into(), Wall::UTC));
        let format = match recorded.first().map(Entry::event) {
            Some(Event::Session(about)) => about.format,
            _ => super::event::FORMAT,
        };
        let mut expected = Vec::new();
        let mut notes = Vec::new();
        for at in 0..=recorded.len() {
            for gap in gaps.iter().filter(|gap| gap.at == at) {
                // Gaps with no compared event between them are one.
                match expected.last_mut() {
                    Some(Expected::Gap { left: Some(left) }) => *left += gap.missing.lines(),
                    _ => expected.push(Expected::Gap { left: Some(gap.missing.lines()) }),
                }
                notes.push(gap_note(recorded, gap));
            }
            let value = recorded.get(at).and_then(|entry| compared(entry, format));
            if let Some((frame, value)) = value.and_then(|(frame, value)| Some((frame, keys_as_played(value, format)?)))
            {
                expected.push(Expected::Event(frame, value));
            }
        }
        let ended = recorded.iter().any(|entry| matches!(entry.event(), Event::Ended));
        if !ended {
            match expected.last_mut() {
                Some(Expected::Gap { left }) => *left = None,
                _ => expected.push(Expected::Gap { left: None }),
            }
            let last = recorded.last().map_or(0, Entry::frame);
            notes.push(format!(
                "The event log stops at frame {last} without an end (the program was killed or crashed there, \
                 or still ran): what the replay does after that frame is not checked."
            ));
        }
        (Check { format, expected, next: 0, replayed, seen: 0, divergence: None, notes }, journal)
    }

    pub fn divergence(&self) -> Option<&Divergence> {
        self.divergence.as_ref()
    }

    /// Where the check cannot compare: the gaps of the recorded log, with
    /// their frames.
    /// The format of the recorded log, which the replay plays its input
    /// in ([`Replay::recorded`]).
    pub fn format(&self) -> u32 {
        self.format
    }

    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Compares what `replay` did since the last call; `played` is what it
    /// just did. Returns the divergence once found.
    pub fn after(&mut self, replay: &Replay, played: &Played) -> Option<&Divergence> {
        if self.divergence.is_none() {
            self.divergence = self.compare(replay, played);
        }
        self.divergence.as_ref()
    }

    fn compare(&mut self, replay: &Replay, played: &Played) -> Option<Divergence> {
        if let Some((frame, miss)) = replay.misses().first() {
            let next = miss.next.as_deref().unwrap_or("nothing more");
            let what = format!("the program asked the store or the files: {}; the record answers {next}", miss.asked);
            return Some(Divergence { frame: *frame, what });
        }
        let lines = self.replayed.entries_since(self.seen);
        self.seen += lines.len();
        let format = self.format;
        for (frame, again) in lines.iter().filter_map(|entry| compared(entry, format)) {
            if let Some(divergence) = self.meet(frame, &again) {
                return Some(divergence);
            }
        }
        // Once a frame runs, the frames before it are over: a recorded
        // event of one of them that the replay did not write is missing.
        if let Played::Frame { number, .. } = played
            && let Some((at, recorded)) = self.next_event().filter(|(at, _)| at < number)
        {
            let what = format!("the record has at frame {at} {recorded}; the replay wrote nothing");
            return Some(Divergence { frame: at, what });
        }
        None
    }

    /// The next recorded event to meet, past a gap.
    fn next_event(&self) -> Option<(u64, &serde_json::Value)> {
        self.expected[self.next..].iter().find_map(|expected| match expected {
            Expected::Event(at, value) => Some((*at, value)),
            Expected::Gap { .. } => None,
        })
    }

    /// Meets the event `again` the replay wrote in `frame`.
    fn meet(&mut self, frame: u64, again: &serde_json::Value) -> Option<Divergence> {
        let gap = match self.expected.get(self.next) {
            Some(Expected::Gap { left }) => Some(*left),
            _ => None,
        };
        let next = self.expected.iter().enumerate().skip(self.next).find_map(|(index, expected)| match expected {
            Expected::Event(at, recorded) => Some((index, *at, recorded)),
            Expected::Gap { .. } => None,
        });
        let Some((index, at, recorded)) = next else {
            // A log that ends in a gap has nothing more to compare.
            return gap.is_none().then(|| Divergence {
                frame,
                what: format!("the replay wrote at frame {frame} {again}; the record has no more"),
            });
        };
        if at == frame && recorded == again {
            self.next = index + 1;
            return None;
        }
        // Lines are missing before the next recorded event: what the replay
        // writes up to that event's frame may be among them, one event per
        // missing line.
        let what = match gap.filter(|_| frame <= at) {
            Some(None) => return None,
            Some(Some(left)) if left > 0 => {
                self.expected[self.next] = Expected::Gap { left: Some(left - 1) };
                return None;
            }
            Some(Some(_)) => {
                format!("the replay wrote at frame {frame} {again}, more events than the record lost before frame {at}")
            }
            None => differs(frame, again, at, recorded),
        };
        Some(Divergence { frame: frame.min(at), what })
    }
}

/// What differs between the event `again` the replay wrote in `frame` and
/// the next recorded one, `recorded` in frame `at`.
fn differs(frame: u64, again: &serde_json::Value, at: u64, recorded: &serde_json::Value) -> String {
    if at == frame && recorded["kind"] == again["kind"] {
        let kind = again["kind"].as_str().unwrap_or("event");
        let (path, was, is) = first_difference(recorded, again, String::new());
        format!("{kind} at frame {frame} differs in {path}: the record has {was}, the replay {is}")
    } else {
        format!("the record has at frame {at} {recorded}; the replay wrote at frame {frame} {again}")
    }
}

/// The sentence of [`Check::notes`] for `gap` in `recorded`.
fn gap_note(recorded: &[Entry], gap: &Gap) -> String {
    let between = super::read::between(recorded, gap.at);
    let again = match recorded.get(gap.at) {
        Some(entry) => format!("; it is compared again from frame {}", entry.frame()),
        None => String::new(),
    };
    let lines = match gap.missing {
        Missing::Dropped(lines) => format!("The browser dropped {lines} lines of the event log {between}"),
        Missing::Damaged(line) => format!("Line {line} of the event log ({between}) is damaged"),
    };
    format!("{lines}: the replay is not checked there{again}.")
}

/// Where two different JSON values first differ: the path to it, such as
/// `shape.orientation.axis`, and the two values there.
fn first_difference(a: &serde_json::Value, b: &serde_json::Value, path: String) -> (String, String, String) {
    use serde_json::Value;
    let deeper = |key: &str| if path.is_empty() { key.to_owned() } else { format!("{path}.{key}") };
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            let keys = a.keys().chain(b.keys().filter(|key| !a.contains_key(*key)));
            for key in keys {
                let (x, y) = (a.get(key).unwrap_or(&Value::Null), b.get(key).unwrap_or(&Value::Null));
                if x != y {
                    return first_difference(x, y, deeper(key));
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            if let Some(index) = a.iter().zip(b).position(|(x, y)| x != y) {
                return first_difference(&a[index], &b[index], deeper(&index.to_string()));
            }
        }
        _ => {}
    }
    (if path.is_empty() { "the whole event".to_owned() } else { path }, a.to_string(), b.to_string())
}

/// The frames a reader asked pictures of, and the moments without one.
#[derive(Debug, Default)]
pub struct Frames {
    /// Each frame with the name of its picture, such as `throw-3.png`,
    /// `frame-000412.png`, `at-14-30-12.png`, or `throws-3-to-5.png` for
    /// throws of a series that ended in the same frame.
    pub wanted: BTreeMap<u64, String>,
    /// The moments that name no frame of the input record, and why.
    pub skipped: Vec<String>,
    /// What the reader must know of the names: several throws in one
    /// picture, a time of day the session met more than once.
    pub notes: Vec<String>,
}

/// A moment a picture shows, as its name says it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Shown {
    Throw(u32),
    Frame(u64),
    /// A time of day; `nth` counts the times the session met it, where it
    /// met it more than once.
    Clock {
        clock: String,
        nth: Option<usize>,
    },
}

/// The frames `moments` name in `session`: in its last page load, the one
/// whose input record the file holds (see [`super::read::page_loads`]).
pub fn frames_of(session: &Session, moments: &[Moment]) -> Frames {
    let events = session.last_load();
    let mut frames = Frames::default();
    let mut shown: BTreeMap<u64, Vec<Shown>> = BTreeMap::new();
    let wall = WallClock::of(events, &session.feeds);
    for moment in moments {
        match moment {
            Moment::ThrowEnds => {
                for entry in events {
                    if let Event::Landed { throw, .. } = entry.event() {
                        shown.entry(entry.frame()).or_default().push(Shown::Throw(throw.get()));
                    }
                }
            }
            Moment::Frame(number) => shown.entry(*number).or_default().push(Shown::Frame(*number)),
            Moment::Clock(clock) => match &wall.frames_at(clock)[..] {
                [] => frames.skipped.push(wall.why_not(clock)),
                [frame] => shown.entry(*frame).or_default().push(Shown::Clock { clock: clock.clone(), nth: None }),
                met => {
                    for (nth, frame) in met.iter().enumerate() {
                        let clock = Shown::Clock { clock: clock.clone(), nth: Some(nth + 1) };
                        shown.entry(*frame).or_default().push(clock);
                    }
                    frames.notes.push(wall.met_more_than_once(clock, met));
                }
            },
        }
    }
    for (frame, mut what) in shown {
        what.sort();
        what.dedup();
        let name = picture_name(&what);
        let throws: Vec<u32> = throws_in(&what);
        if throws.len() > 1 {
            frames.notes.push(format!(
                "Throws {} ended in the same frame, {frame}: one picture shows them, {name}.",
                and_list(&throws)
            ));
        }
        frames.wanted.insert(frame, name);
    }
    if session.events.len() > events.len() {
        frames.skipped.push(format!(
            "the file holds {} page loads; only the last one has an input record, and its frames count from 1",
            super::read::page_loads(&session.events).len()
        ));
    }
    frames
}

fn throws_in(shown: &[Shown]) -> Vec<u32> {
    shown
        .iter()
        .filter_map(|shown| match shown {
            Shown::Throw(number) => Some(*number),
            _ => None,
        })
        .collect()
}

/// The name of the picture that shows `shown`, sorted: `throw-3.png`,
/// `throws-3-to-5.png`, `frame-000412.png`, `at-14-30-12.png`,
/// `at-14-30-12-2.png` for the second time the session met it, and these
/// joined by `+` where they name the same frame.
fn picture_name(shown: &[Shown]) -> String {
    let throws = throws_in(shown);
    let mut parts = Vec::new();
    match &throws[..] {
        [] => {}
        [one] => parts.push(format!("throw-{one}")),
        [first, .., last] if throws.windows(2).all(|pair| pair[1] == pair[0] + 1) => {
            parts.push(format!("throws-{first}-to-{last}"));
        }
        many => parts.push(format!("throws-{}", many.iter().map(u32::to_string).collect::<Vec<_>>().join("-"))),
    }
    for what in shown {
        match what {
            Shown::Throw(_) => {}
            Shown::Frame(number) => parts.push(format!("frame-{number:06}")),
            Shown::Clock { clock, nth } => {
                let nth = nth.map(|nth| format!("-{nth}")).unwrap_or_default();
                parts.push(format!("at-{}{nth}", clock.replace(':', "-")));
            }
        }
    }
    format!("{}.png", parts.join("+"))
}

/// "3", "3 and 4", "3, 4 and 5".
fn and_list(numbers: &[impl std::fmt::Display]) -> String {
    let words: Vec<String> = numbers.iter().map(ToString::to_string).collect();
    match &words[..] {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Seconds since midnight of a time of day "14:30:12" or "14:30".
fn seconds_of_day(clock: &str) -> Option<f64> {
    let mut parts = clock.trim().split(':').map(|part| part.parse::<u32>().ok());
    let hours = parts.next()??;
    let minutes = parts.next()??;
    let seconds = parts.next().unwrap_or(Some(0))?;
    (hours < 24 && minutes < 60 && seconds < 61).then_some(f64::from(hours * 3600 + minutes * 60 + seconds))
}

/// A day in seconds.
const DAY: f64 = 86_400.0;

/// More than this between the player's clock and the program's clock is a
/// jump of the clock: the times of day are whole seconds, and the two
/// clocks are read a moment apart.
const JUMP: f64 = 2.0;

/// The player's clock over a page load, from the time of day of its events
/// and the program's own clock (D63, "Time"): from each event on, the time
/// of day runs on as the program's clock does, until the next event. So a
/// session that crosses midnight, or whose clock was set back, still finds
/// every time of day it met, and how often.
#[derive(Debug)]
struct WallClock {
    /// From each event on: its time in seconds since the midnight before
    /// the first event, the program's clock then, and the time up to which
    /// this stretch counts, before the next event's time.
    stretches: Vec<Stretch>,
    /// Where the clock jumped: the frame and by how many seconds, forward
    /// or back, against the program's clock.
    jumps: Vec<(u64, f64)>,
    /// The program's clock after each frame of the input record, from frame 1.
    elapsed: Vec<f64>,
    /// The first and the last time of day of the log.
    span: Option<(String, String)>,
}

#[derive(Debug)]
struct Stretch {
    from: f64,
    until: f64,
    t: f64,
}

impl WallClock {
    fn of(events: &[Entry], feeds: &[Feed]) -> WallClock {
        let mut elapsed = Vec::new();
        let mut t = 0.0;
        for feed in feeds {
            if let Feed::Frame(record) = feed {
                // As the journal counts its clock.
                t += if record.dt.is_finite() { record.dt.max(0.0) } else { 0.0 };
                elapsed.push(t);
            }
        }
        let timed: Vec<(&Entry, f64)> =
            events.iter().filter_map(|entry| Some((entry, seconds_of_day(entry.clock())?))).collect();
        let mut starts: Vec<(f64, f64)> = Vec::with_capacity(timed.len());
        let mut jumps = Vec::new();
        for (index, (entry, of_day)) in timed.iter().enumerate() {
            let Some(&(before, before_t)) = starts.last() else {
                starts.push((*of_day, entry.t()));
                continue;
            };
            let passed = (entry.t() - before_t).max(0.0);
            let step = of_day - timed[index - 1].1;
            // Midnight or not: the day that brings the clock nearest to
            // what the program's clock says passed.
            let step = step + DAY * ((passed - step) / DAY).round();
            let off = step - passed;
            if off.abs() > JUMP {
                jumps.push((entry.frame(), off));
            }
            starts.push((before + step, entry.t()));
        }
        let end_t = elapsed.last().copied().unwrap_or(0.0);
        let stretches = starts
            .iter()
            .enumerate()
            .map(|(index, &(from, t))| {
                let until = match starts.get(index + 1) {
                    // The times of day are cut to whole seconds: the next
                    // event's second may begin before this stretch ends.
                    Some(&(next, next_t)) if next >= from => (from + (next_t - t).max(0.0)).min(next),
                    // The clock went back: both stretches count.
                    Some(&(_, next_t)) => from + (next_t - t).max(0.0),
                    // The last event's second counts whole.
                    None => from + (end_t - t).max(1.0),
                };
                Stretch { from, until, t }
            })
            .collect();
        let span = timed
            .first()
            .zip(timed.last())
            .map(|(first, last)| (first.0.clock().to_owned(), last.0.clock().to_owned()));
        WallClock { stretches, jumps, elapsed, span }
    }

    /// The first frame at the time of day `clock` (its second, or its
    /// minute), each time the session met it, in order: the frame of the
    /// first event in that second, or, in a second without an event, the
    /// frame that far on by the program's clock from the event before.
    fn frames_at(&self, clock: &str) -> Vec<u64> {
        let Some(wanted) = seconds_of_day(clock) else { return Vec::new() };
        let lowest = self.stretches.iter().map(|stretch| stretch.from).reduce(f64::min);
        let highest = self.stretches.iter().map(|stretch| stretch.until).reduce(f64::max);
        let (Some(lowest), Some(last)) = (lowest, highest) else { return Vec::new() };
        let days = ((lowest - wanted) / DAY).floor() as i64..=((last - wanted) / DAY).ceil() as i64;
        let mut frames: Vec<u64> = days
            .flat_map(|day| {
                let at = wanted + DAY * day as f64;
                self.stretches
                    .iter()
                    .filter(move |stretch| stretch.from <= at && at < stretch.until)
                    .map(move |stretch| stretch.t + (at - stretch.from))
            })
            .filter_map(|t| self.frame_at(t))
            .collect();
        frames.sort_unstable();
        frames.dedup();
        frames
    }

    /// The first frame of the input record whose clock reached `t`.
    fn frame_at(&self, t: f64) -> Option<u64> {
        let index = self.elapsed.partition_point(|elapsed| *elapsed < t);
        let index = index.min(self.elapsed.len().checked_sub(1)?);
        Some(index as u64 + 1)
    }

    /// Why no frame has the time of day `clock`.
    fn why_not(&self, clock: &str) -> String {
        let span = match &self.span {
            Some((first, last)) => format!("the log runs from {first} to {last}"),
            None => "the log has no time of day".to_owned(),
        };
        format!("{clock}: no frame of the input record has this time of day; {span}{}", self.jumps_said())
    }

    /// The note for a time of day `clock` the session met at each of `frames`.
    fn met_more_than_once(&self, clock: &str, frames: &[u64]) -> String {
        let names: Vec<String> =
            (1..=frames.len()).map(|nth| format!("at-{}-{nth}.png", clock.replace(':', "-"))).collect();
        format!(
            "{clock} came {} times in this session, at frames {}{}: one picture each, {}.",
            frames.len(),
            and_list(frames),
            self.jumps_said(),
            and_list(&names)
        )
    }

    /// ", and the clock went back 3600 s at frame 300", or nothing.
    fn jumps_said(&self) -> String {
        let jumps: Vec<String> = self
            .jumps
            .iter()
            .map(|(frame, by)| {
                let way = if *by < 0.0 { "back" } else { "forward" };
                format!("the clock went {way} {:.0} s at frame {frame}", by.abs())
            })
            .collect();
        if jumps.is_empty() { String::new() } else { format!(" ({})", jumps.join(", ")) }
    }
}

/// Why no pictures came out of a replay.
#[derive(Debug, thiserror::Error)]
pub enum PicturesError {
    #[error(transparent)]
    Replay(#[from] ReplayError),
    #[error("no graphics adapter: {0}")]
    NoGpu(#[source] paper_render::GpuError),
    #[error(transparent)]
    Image(#[from] paper_render::ImageError),
    #[error("{0}")]
    Folder(String),
}

/// What [`pictures`] did.
#[derive(Debug, Default)]
pub struct Pictures {
    /// The files written, by frame. Those of frames at or after the
    /// divergence are named `...-unreliable.png`.
    pub written: Vec<(u64, PathBuf)>,
    /// Where the replay left the recorded session, if it did.
    pub divergence: Option<Divergence>,
    /// The moments without a picture, and why.
    pub skipped: Vec<String>,
    /// What the reader must know of the pictures and the check: where
    /// recorded lines are missing, several moments in one picture.
    pub notes: Vec<String>,
}

/// The suffix of a picture taken after the replay left the session.
pub const UNRELIABLE: &str = "-unreliable";

/// `name` of a picture after the replay left the session: `throw-3.png`
/// becomes `throw-3-unreliable.png`.
fn unreliable(name: &str) -> String {
    match name.strip_suffix(".png") {
        Some(stem) => format!("{stem}{UNRELIABLE}.png"),
        None => format!("{name}{UNRELIABLE}"),
    }
}

/// Replays `session` with a GPU and writes a picture of each frame
/// `moments` name into `out`, as the window showed it, while it checks the
/// replay against the recorded events ([`Check`]). Where the replay leaves
/// the session, the pictures from that frame on are named unreliable, and
/// the replay stops there unless `go_on`.
pub fn pictures(session: &Session, moments: &[Moment], out: &Path, go_on: bool) -> Result<Pictures, PicturesError> {
    let Frames { wanted, mut skipped, notes } = frames_of(session, moments);
    std::fs::create_dir_all(out).map_err(|error| PicturesError::Folder(error.to_string()))?;
    let gpu = pollster::block_on(Gpu::headless()).map_err(PicturesError::NoGpu)?;
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let mut textures = PictureTextures::default();
    let mut delta = egui::TexturesDelta::default();
    let (mut check, journal) = Check::new(session.last_load(), &session.last_load_gaps());
    let notes = check.notes().iter().cloned().chain(notes).collect();
    let mut replay = Replay::recorded(session.feeds.clone(), journal, check.format())?;
    let mut written: Vec<(u64, PathBuf)> = Vec::new();
    let mut last = 0;
    loop {
        let mut render = |job: &PictureJob, recorded: Rendered| match recorded {
            Ok(_) => textures.render(&gpu, &mut renderer, job),
            Err(error) => Err(error),
        };
        let Some(mut played) = replay.step(&mut render) else { break };
        // Every frame's texture changes go to the next picture, also those
        // of a frame the replay stops at.
        if let Played::Frame { output, .. } = &mut played {
            delta.append(std::mem::take(&mut output.ui.textures_delta));
        }
        let diverged = check.after(&replay, &played).map(|divergence| divergence.frame);
        if let Some(from) = diverged {
            // Pictures already written at or after it show another session.
            for (_, path) in written.iter_mut().filter(|(frame, _)| *frame >= from) {
                let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                if !name.ends_with(&format!("{UNRELIABLE}.png")) {
                    let renamed = out.join(unreliable(&name));
                    if std::fs::rename(&*path, &renamed).is_ok() {
                        *path = renamed;
                    }
                }
            }
            if !go_on {
                break;
            }
        }
        let Played::Frame { number, size, mut output, .. } = played else { continue };
        last = number;
        textures.free(&mut renderer, &output.pictures.free);
        let Some(name) = wanted.get(&number) else { continue };
        let ui = UiFrame {
            primitives: std::mem::take(&mut output.ui.primitives),
            textures_delta: std::mem::take(&mut delta),
            pixels_per_point: output.ui.pixels_per_point,
        };
        renderer.set_setting(output.scene.setting);
        let image =
            renderer.render_frame_to_image(&gpu, &output.scene.scene(), output.scene.view_rect, size, Some(ui))?;
        let name = if diverged.is_some_and(|from| number >= from) { unreliable(name) } else { name.clone() };
        let path = out.join(name);
        image.save_png(&path)?;
        written.push((number, path));
        if wanted.last_key_value().is_some_and(|(last, _)| number >= *last) {
            break;
        }
    }
    // Changes after the last picture: no frame draws them any more.
    delta.clear();
    let divergence = check.divergence().cloned();
    let after: Vec<&str> = wanted.range(last + 1..).map(|(_, name)| name.as_str()).collect();
    if let [first, ..] = after[..] {
        let why = match &divergence {
            Some(divergence) if !go_on => {
                format!("the replay stopped where it left the session, at frame {}", divergence.frame)
            }
            _ => format!("the input record ends at frame {last}"),
        };
        let more = if after.len() > 1 { format!(" and {} more", after.len() - 1) } else { String::new() };
        skipped.push(format!("{first}{more}: {why}"));
    }
    Ok(Pictures { written, divergence, skipped, notes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::event::{Landing, ThrowNumber};
    use crate::journal::feed::FrameRecord;

    /// A session of `frames` frames of a second each, with an event at
    /// each `(frame, time of day)`.
    fn session(frames: u64, events: &[(u64, &str)]) -> Session {
        let input = crate::core::FrameInput {
            raw: egui::RawInput::default(),
            size: [640, 480],
            scale: 1.0,
            dt: 1.0,
            touch: false,
        };
        let feeds = (0..frames).map(|_| Feed::Frame(FrameRecord::of(&input))).collect();
        let events = events
            .iter()
            .map(|(frame, clock)| Entry::new(*frame as f64, *frame, (*clock).to_owned(), Event::Lightened))
            .collect();
        Session { events, feeds, ..Session::default() }
    }

    fn at(clock: &str) -> Moment {
        Moment::parse(clock).expect("a time of day")
    }

    /// Defect 2 of the review R14: across midnight the time of day was
    /// compared as seconds of the day, and `--at` took the last frame.
    #[test]
    fn a_time_of_day_after_midnight_finds_its_frame() {
        let session = session(10, &[(1, "23:59:58"), (3, "00:00:00"), (6, "00:00:03")]);
        let frames = frames_of(&session, &[at("23:59:59"), at("00:00:01"), at("00:00:03")]);
        let names: Vec<(u64, &str)> = frames.wanted.iter().map(|(frame, name)| (*frame, name.as_str())).collect();
        assert_eq!(names, [(2, "at-23-59-59.png"), (4, "at-00-00-01.png"), (6, "at-00-00-03.png")]);
        assert!(frames.skipped.is_empty() && frames.notes.is_empty(), "{frames:?}");
        let before = frames_of(&session, &[at("12:00")]);
        assert!(before.wanted.is_empty());
        assert_eq!(
            before.skipped,
            ["12:00: no frame of the input record has this time of day; the log runs from 23:59:58 to 00:00:03"]
        );
    }

    /// Defect 2 of the review R14: a clock set back meets a time of day
    /// twice; both frames are named, and pictured.
    #[test]
    fn a_time_of_day_met_twice_after_the_clock_went_back_names_both_frames() {
        let session = session(10, &[(1, "10:00:00"), (5, "10:00:04"), (6, "10:00:01"), (9, "10:00:04")]);
        let frames = frames_of(&session, &[at("10:00:03")]);
        let names: Vec<(u64, &str)> = frames.wanted.iter().map(|(frame, name)| (*frame, name.as_str())).collect();
        assert_eq!(names, [(4, "at-10-00-03-1.png"), (8, "at-10-00-03-2.png")]);
        assert_eq!(
            frames.notes,
            ["10:00:03 came 2 times in this session, at frames 4 and 8 (the clock went back 4 s at frame 6): \
              one picture each, at-10-00-03-1.png and at-10-00-03-2.png."]
        );
    }

    /// Defect 4 of the review R14: throws of a series that ended in the
    /// same frame got one picture under the name of one of them.
    #[test]
    fn throws_that_end_in_the_same_frame_share_a_picture_that_names_them_all() {
        let mut session = session(10, &[]);
        let landed = |throw: u32, frame: u64| {
            let landing = Landing {
                distance: 1.0,
                seconds: 1.0,
                sentence: String::new(),
                speed: 5.0,
                bent: None,
                at_fold: None,
                between_folds: None,
            };
            Entry::new(
                frame as f64,
                frame,
                "10:00:00".into(),
                Event::Landed { throw: ThrowNumber::new(throw), landing },
            )
        };
        session.events = vec![landed(1, 3), landed(2, 5), landed(3, 5), landed(4, 5), landed(5, 8)];
        let frames = frames_of(&session, &[Moment::ThrowEnds, Moment::Frame(8)]);
        let names: Vec<(u64, &str)> = frames.wanted.iter().map(|(frame, name)| (*frame, name.as_str())).collect();
        assert_eq!(names, [(3, "throw-1.png"), (5, "throws-2-to-4.png"), (8, "throw-5+frame-000008.png")]);
        assert_eq!(
            frames.notes,
            ["Throws 2, 3 and 4 ended in the same frame, 5: one picture shows them, throws-2-to-4.png."]
        );
    }
}
