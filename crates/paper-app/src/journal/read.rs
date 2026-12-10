//! A session read back: from its folder natively, or from the file the
//! browser downloaded ([`super::sink::bundle`]). The files are only ever
//! appended to, so a crash leaves at most a cut last line, which the reader
//! leaves out and reports; a bad line anywhere else is an error.

use serde::de::DeserializeOwned;

use super::event::Entry;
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
    #[error("{part:?}, line {line}: {message}")]
    Line { part: Part, line: usize, message: String },
    #[error("the file holds no session")]
    NoSession,
}

/// The values of the lines of `text`. A last line without its line end
/// that does not read is left out, and `cut` says so.
pub fn lines<T: DeserializeOwned>(text: &str, part: Part) -> Result<(Vec<T>, bool), ReadSessionError> {
    let ended = text.ends_with('\n');
    let all: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    let mut values = Vec::with_capacity(all.len());
    for (index, line) in all.iter().enumerate() {
        match serde_json::from_str(line) {
            Ok(value) => values.push(value),
            Err(_) if index + 1 == all.len() && !ended => return Ok((values, true)),
            Err(error) => return Err(ReadSessionError::Line { part, line: index + 1, message: error.to_string() }),
        }
    }
    Ok((values, false))
}

/// The session in `folder`.
#[cfg(not(target_arch = "wasm32"))]
pub fn folder(folder: &std::path::Path) -> Result<Session, ReadSessionError> {
    let read = |path: &std::path::Path| {
        std::fs::read_to_string(path)
            .map_err(|error| ReadSessionError::File { file: path.display().to_string(), message: error.to_string() })
    };
    let mut session = Session::default();
    let (events, cut) = lines(&read(&folder.join("events.jsonl"))?, Part::Events)?;
    session.events = events;
    if cut {
        session.cut.push(Part::Events);
    }
    let input = folder.join("input.jsonl");
    if input.exists() {
        let (feeds, cut) = lines(&read(&input)?, Part::Input)?;
        session.feeds = feeds;
        if cut {
            session.cut.push(Part::Input);
        }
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
    let finish = |part: Option<Part>, chunk: &str, session: &mut Session| -> Result<(), ReadSessionError> {
        match part {
            None => {}
            Some(Part::Events) => {
                let (events, cut) = lines(chunk, Part::Events)?;
                session.events = events;
                if cut {
                    session.cut.push(Part::Events);
                }
            }
            Some(Part::Input) => {
                let (feeds, cut) = lines(chunk, Part::Input)?;
                session.feeds = feeds;
                if cut {
                    session.cut.push(Part::Input);
                }
            }
            Some(Part::Files) => {
                let (files, cut) = lines::<FileLine>(chunk, Part::Files)?;
                session.files = files.into_iter().map(|file| (file.path, file.text)).collect();
                if cut {
                    session.cut.push(Part::Files);
                }
            }
        }
        Ok(())
    };
    for line in text.split_inclusive('\n') {
        if let Ok(Section { section }) = serde_json::from_str::<Section>(line.trim_end()) {
            finish(part, &chunk, &mut session)?;
            part = Some(section);
            chunk.clear();
        } else {
            chunk.push_str(line);
        }
    }
    if part.is_none() {
        return Err(ReadSessionError::NoSession);
    }
    finish(part, &chunk, &mut session)?;
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::event::Event;

    #[test]
    fn a_cut_last_line_is_left_out_and_reported_and_a_bad_line_before_it_is_an_error() {
        let whole = "{\"t\":0.0,\"frame\":0,\"clock\":\"10:00:00\",\"kind\":\"lightened\"}\n";
        let cut = format!("{whole}{whole}{}", &whole[..20]);
        let (entries, was_cut) = lines::<Entry>(&cut, Part::Events).expect("reads to the last whole line");
        assert_eq!(entries.len(), 2);
        assert!(was_cut);
        assert_eq!(entries[1].event(), &Event::Lightened);

        let broken = format!("{whole}{}\n{whole}", &whole[..20]);
        assert!(matches!(lines::<Entry>(&broken, Part::Events), Err(ReadSessionError::Line { line: 2, .. })));
        assert!(matches!(bundle("nothing"), Err(ReadSessionError::NoSession)));
    }
}
