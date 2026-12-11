//! Where a journal goes (D65): one small interface, as `storage::Store` is
//! for saved planes, with one implementation per place. A folder natively
//! (`folder::FolderSink`), a ring in memory kept in `sessionStorage` in the
//! browser (`browser::BrowserSink`), and memory for tests ([`MemorySink`]).
//! The headless runner, the tests and the random player have no sink at
//! all: their journal is off.

use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use super::event::Entry;
use super::feed::Feed;

/// What a sink is handed to keep.
#[derive(Debug)]
pub enum Record {
    /// A line of the event log.
    Event(Entry),
    /// A line of the input record.
    Feed(Feed),
    /// A kept state, by its path in the session's folder, such as
    /// `planes/0003-rest.ron`.
    File { path: String, text: String },
}

/// Where a journal goes. Every write is a value handed over; a sink keeps
/// what fails to itself and says so through [`Sink::trouble`], so that the
/// program never waits for or stops at its journal.
pub trait Sink: Send + std::fmt::Debug {
    fn write(&mut self, record: Record);
    /// Writes everything handed over so far. May wait briefly.
    fn flush(&mut self);
    /// Writes everything handed over so far soon, without waiting: after
    /// an event that a kill right after it must not cost (D65), such as a
    /// throw that left the hand.
    fn hurry(&mut self);
    /// The first failure, if any: what could not be written, and why, such
    /// as "cannot write planes/0002-throw-1.ron: forbidden".
    fn trouble(&self) -> Option<String>;
    /// The whole session as one file, where the sink keeps it in memory.
    fn whole(&self) -> Option<String> {
        None
    }
}

/// A line of the event log or the input record as written: one JSON object.
pub fn line<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("journal records are plain data with finite numbers or null")
}

/// A line that starts a part of a downloaded session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    pub section: Part,
    /// Lines that went out at the head of this part before the download:
    /// the browser's event log keeps only its last lines (D65).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dropped: u64,
}

fn is_zero(count: &u64) -> bool {
    *count == 0
}

/// The parts of a downloaded session, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Events,
    Input,
    Files,
}

impl Part {
    /// The part as a reader names it.
    pub fn words(self) -> &'static str {
        match self {
            Part::Events => "event log",
            Part::Input => "input record",
            Part::Files => "kept planes",
        }
    }
}

/// A text file in a downloaded session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileLine {
    pub path: String,
    pub text: String,
}

/// A whole session as one file of JSON Lines: a [`Section`] line before
/// each part, then the lines of the event log, of which the first
/// `dropped` went out before, of the input record, and one [`FileLine`]
/// per kept state.
pub fn bundle<'a>(
    events: impl IntoIterator<Item = &'a str>,
    dropped: u64,
    feeds: impl IntoIterator<Item = &'a str>,
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> String {
    let mut text = String::new();
    let mut part = |section: Section, lines: &mut dyn Iterator<Item = String>| {
        text.push_str(&line(&section));
        text.push('\n');
        for line in lines {
            text.push_str(&line);
            text.push('\n');
        }
    };
    part(Section { section: Part::Events, dropped }, &mut events.into_iter().map(str::to_owned));
    part(Section { section: Part::Input, dropped: 0 }, &mut feeds.into_iter().map(str::to_owned));
    let files = files.into_iter().map(|(path, text)| line(&FileLine { path: path.to_owned(), text: text.to_owned() }));
    part(Section { section: Part::Files, dropped: 0 }, &mut files.collect::<Vec<_>>().into_iter());
    text
}

/// A sink in memory, for tests. It keeps the lines as they would be
/// written, so a test reads them back as a reader of the folder does.
#[derive(Debug, Clone, Default)]
pub struct MemorySink {
    kept: Arc<Mutex<Kept>>,
}

#[derive(Debug, Default)]
struct Kept {
    events: Vec<String>,
    feeds: Vec<String>,
    files: Vec<(String, String)>,
}

/// What a [`MemorySink`] holds, to read in a test.
#[derive(Debug, Clone)]
pub struct MemoryLog {
    kept: Arc<Mutex<Kept>>,
}

impl MemorySink {
    /// A sink and the handle that reads what it holds.
    pub fn new() -> (MemorySink, MemoryLog) {
        let sink = MemorySink::default();
        let log = MemoryLog { kept: Arc::clone(&sink.kept) };
        (sink, log)
    }
}

impl Sink for MemorySink {
    fn write(&mut self, record: Record) {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        match record {
            Record::Event(entry) => kept.events.push(line(&entry)),
            Record::Feed(feed) => kept.feeds.push(line(&feed)),
            Record::File { path, text } => kept.files.push((path, text)),
        }
    }

    fn flush(&mut self) {}

    fn hurry(&mut self) {}

    fn trouble(&self) -> Option<String> {
        None
    }

    fn whole(&self) -> Option<String> {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let texts = kept.files.iter().map(|(path, text)| (path.as_str(), text.as_str()));
        Some(bundle(kept.events.iter().map(String::as_str), 0, kept.feeds.iter().map(String::as_str), texts))
    }
}

impl MemoryLog {
    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The lines of the event log, as written.
    pub fn event_lines(&self) -> Vec<String> {
        self.kept().events.clone()
    }

    /// The event log, read back from its lines.
    pub fn entries(&self) -> Vec<Entry> {
        self.kept().events.iter().map(|line| serde_json::from_str(line).expect("an entry reads back")).collect()
    }

    /// The event log from its line `from` (from 0) on, read back.
    pub fn entries_since(&self, from: usize) -> Vec<Entry> {
        let kept = self.kept();
        let lines = kept.events.get(from..).unwrap_or_default();
        lines.iter().map(|line| serde_json::from_str(line).expect("an entry reads back")).collect()
    }

    /// The input record, read back from its lines.
    pub fn feeds(&self) -> Vec<Feed> {
        self.kept().feeds.iter().map(|line| serde_json::from_str(line).expect("a feed reads back")).collect()
    }

    /// The bytes of the input record as a folder would hold them.
    pub fn input_bytes(&self) -> usize {
        self.kept().feeds.iter().map(|line| line.len() + 1).sum()
    }

    /// The paths of the files, in the order written.
    pub fn file_paths(&self) -> Vec<String> {
        self.kept().files.iter().map(|(path, _)| path.clone()).collect()
    }

    /// The text of the file at `path`.
    pub fn text(&self, path: &str) -> Option<String> {
        self.kept().files.iter().find(|(at, _)| at == path).map(|(_, text)| text.clone())
    }
}
