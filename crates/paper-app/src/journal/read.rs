//! A session read back: from its folder natively, or from the file the
//! browser downloaded ([`super::sink::bundle`]). The files are only ever
//! appended to, so a crash leaves at most a cut last line; a full disk or
//! a line the browser had to cut can damage one elsewhere. The reader
//! leaves such a line out, says which, and reads on: one bad line never
//! costs the rest of a session.

use serde::de::DeserializeOwned;

use super::event::{Entry, Event};
use super::feed::Feed;
use super::sink::{FileLine, Part, Section};

/// A session as read.
#[derive(Debug, Default)]
pub struct Session {
    pub events: Vec<Entry>,
    /// Empty without an input record.
    pub feeds: Vec<Feed>,
    /// The kept states: path in the session and text.
    pub files: Vec<(String, String)>,
    /// The parts whose last line was cut, as by a crash.
    pub cut: Vec<Part>,
    /// The lines that did not read and are left out.
    pub damaged: Vec<Damaged>,
    /// Lines at the head of the event log the browser dropped to stay
    /// within its limit, before the file was downloaded.
    pub dropped: u64,
}

/// A line that did not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Damaged {
    pub part: Part,
    /// From 1, counting the lines of its part that are not empty.
    pub line: usize,
    pub message: String,
}

impl Session {
    /// What a reader must know of the file before trusting it: lines cut,
    /// damaged or dropped, in sentences.
    pub fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if self.dropped > 0 {
            notes.push(format!(
                "The browser dropped the first {} lines of the event log before the download: it keeps the last {} MiB.",
                self.dropped,
                super::ring::BROWSER_BYTES / (1024 * 1024)
            ));
        }
        for part in &self.cut {
            notes.push(format!("The last line of the {} was cut, as by a crash, and is left out.", part.words()));
        }
        for damaged in &self.damaged {
            notes.push(format!(
                "Line {} of the {} is damaged and left out: {}",
                damaged.line,
                damaged.part.words(),
                damaged.message
            ));
        }
        notes
    }

    /// The events of the last page load: a browser's file can hold several
    /// (see [`page_loads`]), and only the last has its input record.
    pub fn last_load(&self) -> &[Entry] {
        page_loads(&self.events).pop().unwrap_or_default()
    }
}

/// The page loads of an event log: each begins with a `session` event. A
/// natively written log is one. Events before the first `session` event,
/// whose start was dropped, make one of their own.
pub fn page_loads(events: &[Entry]) -> Vec<&[Entry]> {
    let mut loads = Vec::new();
    let mut start = 0;
    for (index, entry) in events.iter().enumerate() {
        if matches!(entry.event(), Event::Session(_)) && index > start {
            loads.push(&events[start..index]);
            start = index;
        }
    }
    loads.push(&events[start..]);
    loads
}

/// A moment a reader asks a picture of (`paperplane --journal-pictures
/// --at`), which a replay finds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Moment {
    /// `throws`: the end of every throw, the frame of each `landed` event.
    ThrowEnds,
    /// A frame by its number.
    Frame(u64),
    /// The frame at a time of day on the player's clock, such as "14:30:12"
    /// or "14:30".
    Clock(String),
}

impl Moment {
    /// `throws`, a frame number, or a time of day with two digits a part.
    pub fn parse(text: &str) -> Option<Moment> {
        let clock = |text: &str| {
            let parts: Vec<&str> = text.split(':').collect();
            (2..=3).contains(&parts.len())
                && parts.iter().all(|part| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit()))
        };
        match text {
            "throws" => Some(Moment::ThrowEnds),
            text if clock(text) => Some(Moment::Clock(text.to_owned())),
            text => text.parse().ok().map(Moment::Frame),
        }
    }
}

/// Why a session could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReadSessionError {
    #[error("cannot read {file}: {message}")]
    File { file: String, message: String },
    #[error("the file holds no session")]
    NoSession,
}

/// The lines of one part, read.
#[derive(Debug)]
pub struct Lines<T> {
    pub values: Vec<T>,
    /// The last line had no line end and did not read: cut, as by a crash.
    pub cut: bool,
    /// The other lines that did not read.
    pub damaged: Vec<Damaged>,
}

/// The values of the lines of `text`. A last line without its line end
/// that does not read is cut; any other that does not read is damaged.
/// Both are left out.
pub fn lines<T: DeserializeOwned>(text: &str, part: Part) -> Lines<T> {
    let ended = text.ends_with('\n');
    let all: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    let mut read = Lines { values: Vec::with_capacity(all.len()), cut: false, damaged: Vec::new() };
    for (index, line) in all.iter().enumerate() {
        match serde_json::from_str(line) {
            Ok(value) => read.values.push(value),
            Err(_) if index + 1 == all.len() && !ended => read.cut = true,
            Err(error) => read.damaged.push(Damaged { part, line: index + 1, message: error.to_string() }),
        }
    }
    read
}

impl Session {
    /// Takes the lines of `part` from `text`.
    fn take(&mut self, part: Part, text: &str) {
        let cut = match part {
            Part::Events => {
                let read = lines(text, part);
                self.events = read.values;
                self.damaged.extend(read.damaged);
                read.cut
            }
            Part::Input => {
                let read = lines(text, part);
                self.feeds = read.values;
                self.damaged.extend(read.damaged);
                read.cut
            }
            Part::Files => {
                let read = lines::<FileLine>(text, part);
                self.files = read.values.into_iter().map(|file| (file.path, file.text)).collect();
                self.damaged.extend(read.damaged);
                read.cut
            }
        };
        if cut {
            self.cut.push(part);
        }
    }
}

/// The session in `folder`.
#[cfg(not(target_arch = "wasm32"))]
pub fn folder(folder: &std::path::Path) -> Result<Session, ReadSessionError> {
    let read = |path: &std::path::Path| {
        std::fs::read_to_string(path)
            .map_err(|error| ReadSessionError::File { file: path.display().to_string(), message: error.to_string() })
    };
    let mut session = Session::default();
    session.take(Part::Events, &read(&folder.join("events.jsonl"))?);
    let input = folder.join("input.jsonl");
    if input.exists() {
        session.take(Part::Input, &read(&input)?);
    }
    if let Ok(planes) = std::fs::read_dir(folder.join("planes")) {
        let mut files: Vec<(String, String)> = planes
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".ron"))
            .map(|entry| {
                let text = read(&entry.path())?;
                Ok((format!("planes/{}", entry.file_name().to_string_lossy()), text))
            })
            .collect::<Result<_, ReadSessionError>>()?;
        files.sort();
        session.files = files;
    }
    Ok(session)
}

/// The session in a downloaded file.
pub fn bundle(text: &str) -> Result<Session, ReadSessionError> {
    let mut session = Session::default();
    let mut part: Option<Part> = None;
    let mut chunk = String::new();
    for line in text.split_inclusive('\n') {
        if let Ok(Section { section, dropped }) = serde_json::from_str::<Section>(line.trim_end()) {
            if let Some(part) = part {
                session.take(part, &chunk);
            }
            if section == Part::Events {
                session.dropped = dropped;
            }
            part = Some(section);
            chunk.clear();
        } else {
            chunk.push_str(line);
        }
    }
    let Some(part) = part else { return Err(ReadSessionError::NoSession) };
    session.take(part, &chunk);
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::event::Event;

    const WHOLE: &str = "{\"t\":0.0,\"frame\":0,\"clock\":\"10:00:00\",\"kind\":\"lightened\"}\n";

    #[test]
    fn a_cut_last_line_is_left_out_and_reported() {
        let cut = format!("{WHOLE}{WHOLE}{}", &WHOLE[..20]);
        let read = lines::<Entry>(&cut, Part::Events);
        assert_eq!(read.values.len(), 2);
        assert!(read.cut && read.damaged.is_empty());
        assert_eq!(read.values[1].event(), &Event::Lightened);
        assert!(matches!(bundle("nothing"), Err(ReadSessionError::NoSession)));
    }

    /// Finding 9 of the review R10: one bad line in the middle cost the
    /// whole session.
    #[test]
    fn a_damaged_line_in_the_middle_is_left_out_and_named_and_the_rest_reads() {
        let broken = format!("{WHOLE}{}\n{WHOLE}{WHOLE}", &WHOLE[..20]);
        let read = lines::<Entry>(&broken, Part::Events);
        assert_eq!(read.values.len(), 3, "the lines before and after it read");
        assert!(!read.cut);
        assert_eq!(read.damaged.len(), 1);
        assert_eq!((read.damaged[0].part, read.damaged[0].line), (Part::Events, 2));

        let file = format!("{{\"section\":\"events\",\"dropped\":40}}\n{broken}{{\"section\":\"input\"}}\n");
        let session = bundle(&file).expect("reads");
        assert_eq!(session.events.len(), 3);
        assert_eq!(session.dropped, 40);
        let notes = session.notes();
        assert!(notes[0].contains("dropped the first 40 lines"), "{notes:?}");
        assert!(notes[1].starts_with("Line 2 of the event log is damaged and left out: "), "{notes:?}");
    }
}
