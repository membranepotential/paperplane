//! The native sink (D65): a folder per session in the platform's state
//! folder, written by a thread of its own, so that no frame waits for the
//! disk.
//!
//! | System | Sessions |
//! |---|---|
//! | Linux and other Unix | `$XDG_STATE_HOME/paperplane/sessions`, else `~/.local/state/paperplane/sessions` |
//! | Windows | `%LOCALAPPDATA%\Paperplane\sessions` |
//! | macOS | `~/Library/Logs/Paperplane/sessions` |
//!
//! A session's folder is named by its local start, such as
//! `2026-12-10T15-03-22`, and holds `events.jsonl`, `input.jsonl` (mode
//! "full") and `planes/`. The file `latest` next to the folders names the
//! newest one.

use std::ffi::OsString;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::retention::{self, Found, Limits};
use super::sink::{Record, Sink, line};
use super::time::{self, Wall};
use super::{About, Journal, Mode};
use crate::storage::StoreError;
use crate::storage::folder::{store_error, write_atomically};

/// The writer flushes every line at most this long after it got it: a
/// crash or a kill loses at most this much of the journal. Urgent events
/// ([`super::Event::urgent`]) go out at once.
pub const FLUSH_EVERY: Duration = Duration::from_secs(1);
/// How long the writer sleeps when nothing waits to be flushed.
const IDLE: Duration = Duration::from_secs(3600);
/// How long [`Sink::flush`] waits for the writer.
const FLUSH_WAIT: Duration = Duration::from_secs(1);
/// The file next to the session folders that names the newest.
pub const LATEST: &str = "latest";

/// The folder that holds the session folders on this system, from the
/// environment `env` gives. `None` if the environment names none.
pub fn sessions_folder(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name: &str| env(name).map(PathBuf::from).filter(|path| path.is_absolute());
    let app = if cfg!(windows) {
        absolute("LOCALAPPDATA").map(|folder| folder.join("Paperplane"))
    } else if cfg!(target_os = "macos") {
        absolute("HOME").map(|home| home.join("Library/Logs/Paperplane"))
    } else {
        // XDG base directory specification: state data such as logs and
        // history; a relative value is invalid and ignored.
        let state = absolute("XDG_STATE_HOME").or_else(|| absolute("HOME").map(|home| home.join(".local/state")));
        state.map(|state| state.join("paperplane"))
    };
    app.map(|app| app.join("sessions"))
}

/// The newest session's folder under `sessions`, as the file [`LATEST`]
/// names it, if it is there.
pub fn latest(sessions: &Path) -> Option<PathBuf> {
    let name = fs::read_to_string(sessions.join(LATEST)).ok()?;
    let folder = sessions.join(name.trim());
    (!name.trim().is_empty() && folder.is_dir()).then_some(folder)
}

/// Opens the journal of a session that starts now in `mode`: a new folder
/// under `sessions`, old sessions removed. Returns the journal and the
/// session's folder.
pub fn open(mode: Mode, sessions: &Path) -> Result<(Journal, PathBuf), StoreError> {
    if mode == Mode::Off {
        return Ok((Journal::off(), PathBuf::new()));
    }
    let wall = Wall::local();
    let about = About::now(mode, format!("{} {}", std::env::consts::OS, std::env::consts::ARCH), wall);
    let (sink, folder) = FolderSink::start(sessions, wall, time::unix_now())?;
    Ok((Journal::new(sink, about), folder))
}

/// The sink into a session's folder.
#[derive(Debug)]
pub struct FolderSink {
    to_writer: Option<Sender<Message>>,
    writer: Option<JoinHandle<()>>,
    trouble: Arc<Mutex<Option<String>>>,
}

#[derive(Debug)]
enum Message {
    /// Boxed: a record holds a step, whose line of two alignments (D108)
    /// makes it some hundred bytes.
    Record(Box<Record>),
    /// Flush, and say so on the sender if there is one to wait.
    Flush(Option<Sender<()>>),
}

impl FolderSink {
    /// Makes the folder of a session that started at `unix` under
    /// `sessions`, names it in `latest`, and starts the writer, which first
    /// removes old sessions ([`retention`]).
    pub fn start(sessions: &Path, wall: Wall, unix: i64) -> Result<(FolderSink, PathBuf), StoreError> {
        fs::create_dir_all(sessions).map_err(|error| store_error(&error))?;
        let stamp = wall.civil(unix).file_name();
        let folder = (1..100)
            .map(|n| if n == 1 { stamp.clone() } else { format!("{stamp}-{n}") })
            .map(|name| sessions.join(name))
            .find_map(|folder| match fs::create_dir(&folder) {
                Ok(()) => Some(Ok(folder)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => None,
                Err(error) => Some(Err(store_error(&error))),
            })
            .unwrap_or_else(|| Err(StoreError::Failed(format!("no free name for a session at {stamp}"))))?;
        let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        write_atomically(&sessions.join(LATEST), &format!("{name}\n")).map_err(|error| store_error(&error))?;
        let events = BufWriter::new(fs::File::create(folder.join(EVENTS)).map_err(|error| store_error(&error))?);
        let trouble = Arc::new(Mutex::new(None));
        let (to_writer, inbox) = mpsc::channel();
        let writer = Writer {
            folder: folder.clone(),
            events,
            input: None,
            trouble: Arc::clone(&trouble),
            gone: false,
            hide: Hide::home(|name| std::env::var_os(name)),
        };
        let sessions = sessions.to_owned();
        let handle = std::thread::Builder::new()
            .name("paperplane-journal".into())
            .spawn(move || {
                remove_old(&sessions, &name);
                writer.run(inbox);
            })
            .map_err(|error| store_error(&error))?;
        Ok((FolderSink { to_writer: Some(to_writer), writer: Some(handle), trouble }, folder))
    }
}

impl Sink for FolderSink {
    fn write(&mut self, record: Record) {
        if let Some(to_writer) = &self.to_writer {
            // A writer that ended has said why through `trouble`.
            let _ = to_writer.send(Message::Record(Box::new(record)));
        }
    }

    fn flush(&mut self) {
        let Some(to_writer) = &self.to_writer else { return };
        let (done, wait) = mpsc::channel();
        if to_writer.send(Message::Flush(Some(done))).is_ok() {
            let _ = wait.recv_timeout(FLUSH_WAIT);
        }
    }

    fn hurry(&mut self) {
        if let Some(to_writer) = &self.to_writer {
            let _ = to_writer.send(Message::Flush(None));
        }
    }

    fn trouble(&self) -> Option<String> {
        self.trouble.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for FolderSink {
    /// Ends the writer after it has written everything handed over.
    fn drop(&mut self) {
        drop(self.to_writer.take());
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

/// The writer thread's side.
struct Writer {
    folder: PathBuf,
    events: BufWriter<fs::File>,
    /// Made with the first feed.
    input: Option<BufWriter<fs::File>>,
    trouble: Arc<Mutex<Option<String>>>,
    /// The session's folder was deleted or moved: nothing more is written,
    /// so that no stray folder of kept planes comes back in its place.
    gone: bool,
    /// What no file of the session may hold, and what stands for it.
    hide: Hide,
}

impl Writer {
    fn run(mut self, inbox: Receiver<Message>) {
        // When the oldest line not yet flushed must be flushed.
        let mut due: Option<Instant> = None;
        loop {
            let wait = due.map_or(IDLE, |due| due.saturating_duration_since(Instant::now()));
            match inbox.recv_timeout(wait) {
                Ok(Message::Record(record)) => {
                    let written = self.write(*record);
                    self.note(written);
                    due.get_or_insert_with(|| Instant::now() + FLUSH_EVERY);
                }
                Ok(Message::Flush(done)) => {
                    let written = self.flush();
                    self.note(written);
                    due = None;
                    if let Some(done) = done {
                        let _ = done.send(());
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if due.is_some_and(|due| Instant::now() >= due) {
                let written = self.flush();
                self.note(written);
                due = None;
            }
        }
        let written = self.flush();
        self.note(written);
    }

    /// Writes `record`; a failure names the file it concerns.
    fn write(&mut self, record: Record) -> Result<(), String> {
        if self.gone {
            return Ok(());
        }
        match record {
            Record::Event(entry) => writeln!(self.events, "{}", self.hide.line(&entry)).map_err(failed(EVENTS)),
            Record::Feed(feed) => {
                let line = self.hide.line(&feed);
                let input = match &mut self.input {
                    Some(input) => input,
                    None => {
                        let file = fs::File::create(self.folder.join(INPUT)).map_err(failed(INPUT))?;
                        self.input.insert(BufWriter::new(file))
                    }
                };
                writeln!(input, "{line}").map_err(failed(INPUT))
            }
            // A kept state goes to a temporary name and is renamed whole,
            // into the session's folder only: writing it makes its folder.
            Record::File { path, text } => {
                self.still_there()?;
                write_atomically(&self.folder.join(&path), &self.hide.text(&text)).map_err(failed(&path))
            }
        }
    }

    /// Whether the session's event log is still where it began: a file
    /// deleted or moved takes what is written into it without a word.
    fn still_there(&mut self) -> Result<(), String> {
        if self.folder.join(EVENTS).is_file() {
            return Ok(());
        }
        self.gone = true;
        let name = self.folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        Err(format!("cannot write the session's folder {name}: it was deleted or moved"))
    }

    /// Flushes both files, after it made sure they are still there.
    fn flush(&mut self) -> Result<(), String> {
        if self.gone {
            return Ok(());
        }
        self.still_there()?;
        self.events.flush().map_err(failed(EVENTS))?;
        if let Some(input) = &mut self.input {
            input.flush().map_err(failed(INPUT))?;
        }
        Ok(())
    }

    /// Keeps the first failure for [`Sink::trouble`].
    fn note(&self, written: Result<(), String>) {
        if let Err(what) = written {
            self.trouble.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(what);
        }
    }
}

/// What no file of a session may hold (D78): the home folder, whose name
/// is mostly the user's. A session is meant to be given away, and its
/// paths (the session's folder, the store's, the plane files') lie in the
/// home folder; they are written with `~` in its place. A replay needs
/// none of them: the store and the files answer from the record.
#[derive(Debug, Clone, Default)]
pub struct Hide {
    /// The home folder as it is written in a line: plain, and escaped as a
    /// JSON string escapes it, which differs on Windows.
    home: Vec<String>,
}

/// What stands for the home folder in a session's files.
pub const HOME: &str = "~";

impl Hide {
    /// The home folder of the environment `env` gives: `HOME`, on Windows
    /// `USERPROFILE`. Nothing is hidden without one, or for the root.
    pub fn home(env: impl Fn(&str) -> Option<OsString>) -> Hide {
        let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        let home = env(name).map(PathBuf::from).filter(|path| path.is_absolute() && path.parent().is_some());
        let Some(home) = home.and_then(|home| home.to_str().map(|home| home.trim_end_matches(['/', '\\']).to_owned()))
        else {
            return Hide::default();
        };
        let escaped = serde_json::to_string(&home).map(|quoted| quoted.trim_matches('"').to_owned());
        let mut forms = vec![home];
        forms.extend(escaped.ok().filter(|escaped| *escaped != forms[0]));
        Hide { home: forms }
    }

    /// `value` as a line of the event log or the input record.
    fn line<T: serde::Serialize>(&self, value: &T) -> String {
        self.text(&line(value))
    }

    /// `text` with [`HOME`] for the home folder, where it begins a path: a
    /// separator, a quote or the end follows it, not more of a name.
    pub fn text(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for home in &self.home {
            let mut out = String::with_capacity(text.len());
            let mut rest = text.as_str();
            while let Some(at) = rest.find(home.as_str()) {
                let after = &rest[at + home.len()..];
                let whole = after.chars().next().is_none_or(|next| !(next.is_alphanumeric() || "_-.".contains(next)));
                out.push_str(&rest[..at]);
                out.push_str(if whole { HOME } else { home });
                rest = after;
            }
            out.push_str(rest);
            text = out;
        }
        text
    }
}

/// The event log of a session's folder.
const EVENTS: &str = "events.jsonl";
/// The input record of a session's folder.
const INPUT: &str = "input.jsonl";

/// What [`Sink::trouble`] says of a file of the session that could not be
/// written: its path in the session, and the system's reason.
fn failed(file: &str) -> impl FnOnce(io::Error) -> String + '_ {
    move |error| format!("cannot write {file}: {error}")
}

/// Removes the sessions under `sessions` that [`retention::to_remove`]
/// names. A folder that cannot be measured or removed stays.
fn remove_old(sessions: &Path, current: &str) {
    let Ok(entries) = fs::read_dir(sessions) else { return };
    let found: Vec<Found> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| Found { name: entry.file_name().to_string_lossy().into_owned(), bytes: size(&entry.path()) })
        .collect();
    for name in retention::to_remove(&found, current, Limits::DEFAULT) {
        let _ = fs::remove_dir_all(sessions.join(name));
    }
}

/// The bytes of the files in `folder` and below. Links are not followed.
pub fn size(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else { return 0 };
    entries
        .filter_map(Result::ok)
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => size(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |meta| meta.len()),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_home_folder_becomes_a_tilde_where_it_begins_a_path() {
        let hide = Hide::home(|name| (name == "HOME" || name == "USERPROFILE").then(|| OsString::from("/home/ann")));
        let line = r#"{"folder":"/home/ann/.local/state/paperplane","other":"/home/anna/x","text":"in /home/ann"}"#;
        assert_eq!(hide.text(line), r#"{"folder":"~/.local/state/paperplane","other":"/home/anna/x","text":"in ~"}"#);
        assert_eq!(Hide::home(|_| Some(OsString::from("/"))).text("/x"), "/x", "the root hides nothing");
        assert_eq!(Hide::home(|_| None).text("/home/ann"), "/home/ann");
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn the_sessions_folder_follows_the_xdg_rules() {
        let folder = |pairs: &[(&str, &str)]| {
            sessions_folder(|name| pairs.iter().find(|(key, _)| *key == name).map(|(_, value)| OsString::from(value)))
        };
        assert_eq!(folder(&[("HOME", "/home/a")]), Some(PathBuf::from("/home/a/.local/state/paperplane/sessions")));
        assert_eq!(
            folder(&[("HOME", "/home/a"), ("XDG_STATE_HOME", "/state")]),
            Some(PathBuf::from("/state/paperplane/sessions"))
        );
        assert_eq!(
            folder(&[("HOME", "/home/a"), ("XDG_STATE_HOME", "state")]),
            Some(PathBuf::from("/home/a/.local/state/paperplane/sessions")),
            "a relative path is ignored"
        );
        assert_eq!(folder(&[]), None);
    }
}
