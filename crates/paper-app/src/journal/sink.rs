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
use crate::storage::StoreError;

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
    /// The first failure, if any.
    fn trouble(&self) -> Option<StoreError>;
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
}

/// The parts of a downloaded session, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Events,
    Input,
    Files,
}

/// A text file in a downloaded session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileLine {
    pub path: String,
    pub text: String,
}

/// A whole session as one file of JSON Lines: a [`Section`] line before
/// each part, then the lines of the event log, of the input record, and one
/// [`FileLine`] per kept state.
pub fn bundle<'a>(
    events: impl IntoIterator<Item = &'a str>,
    feeds: impl IntoIterator<Item = &'a str>,
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> String {
    let mut text = String::new();
    let mut part = |part: Part, lines: &mut dyn Iterator<Item = String>| {
        text.push_str(&line(&Section { section: part }));
        text.push('\n');
        for line in lines {
            text.push_str(&line);
            text.push('\n');
        }
    };
    part(Part::Events, &mut events.into_iter().map(str::to_owned));
    part(Part::Input, &mut feeds.into_iter().map(str::to_owned));
    let files = files.into_iter().map(|(path, text)| line(&FileLine { path: path.to_owned(), text: text.to_owned() }));
    part(Part::Files, &mut files.collect::<Vec<_>>().into_iter());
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

    fn trouble(&self) -> Option<StoreError> {
        None
    }

    fn whole(&self) -> Option<String> {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let texts = kept.files.iter().map(|(path, text)| (path.as_str(), text.as_str()));
        Some(bundle(kept.events.iter().map(String::as_str), kept.feeds.iter().map(String::as_str), texts))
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
