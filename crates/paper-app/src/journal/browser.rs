//! The browser's sink (D65). The event log lives in a [`Ring`] of
//! [`BROWSER_BYTES`] and is copied to `sessionStorage` at most every
//! [`SAVE_EVERY`], at once after an urgent event, and when the page hides,
//! so a reload keeps it; that storage has a quota of its own, apart from
//! `localStorage`, where the saved planes are. The ring is kept there in
//! pieces of [`PIECE_BYTES`], one key each, and a copy writes only the
//! pieces that changed (D81). The input record (`?journal=full`) stays in memory up
//! to [`INPUT_BYTES`] and then stops: a record without its start cannot be
//! replayed. [`download`] hands the whole session to the player as a file.

use std::time::Duration;

use web_time::Instant;

use super::ring::{BROWSER_BYTES, KEPT_FILES, PIECE_BYTES, PageLog, Ring, Stored};
use super::sink::{Record, Sink, bundle, line};
use super::time::{self, Wall};
use super::{About, Journal, Mode};
use crate::storage::{Outgoing, StoreError};
/// The most bytes of the input record the browser keeps.
pub const INPUT_BYTES: usize = 32 * 1024 * 1024;
/// The ring goes to `sessionStorage` at most this often.
pub const SAVE_EVERY: Duration = Duration::from_secs(2);
/// The key of a piece of the ring in `sessionStorage` is this and the
/// piece's number.
const PIECE_KEY: &str = "paperplane/journal/";
/// The key under which a build before D81 kept the whole ring. A reload
/// into this build reads it once.
const WHOLE_KEY: &str = "paperplane/journal";
/// The key of the number of lines the ring dropped, in `sessionStorage`.
const DROPPED_KEY: &str = "paperplane/journal-dropped";

/// The sink in the browser.
#[derive(Debug)]
pub struct BrowserSink {
    log: PageLog,
    /// The input record, if it is written: its lines and their bytes. It
    /// stops at [`INPUT_BYTES`], and keeps what it has.
    input: Option<(Vec<String>, usize)>,
    files: std::collections::VecDeque<(String, String)>,
    saved: Option<Instant>,
    /// What `sessionStorage` holds of the ring.
    stored: Stored,
    trouble: Option<String>,
}

fn session_storage() -> Result<web_sys::Storage, StoreError> {
    let window = web_sys::window().ok_or(StoreError::Unavailable)?;
    window.session_storage().map_err(|_| StoreError::Forbidden)?.ok_or(StoreError::Unavailable)
}

/// The pieces of the ring that `storage` holds, by their numbers.
fn stored_pieces(storage: &web_sys::Storage) -> Vec<(u64, String)> {
    let keys: Vec<String> =
        (0..storage.length().unwrap_or(0)).filter_map(|index| storage.key(index).ok().flatten()).collect();
    keys.iter()
        .filter_map(|key| Some((key.strip_prefix(PIECE_KEY)?.parse().ok()?, storage.get_item(key).ok()??)))
        .collect()
}

impl BrowserSink {
    /// The sink, with the ring of this tab from before a reload.
    pub fn resume(input: bool) -> BrowserSink {
        let storage = session_storage().ok();
        let item = |key: &str| storage.as_ref().and_then(|storage| storage.get_item(key).ok().flatten());
        let dropped = item(DROPPED_KEY).and_then(|count| count.parse().ok()).unwrap_or(0);
        let pieces = storage.as_ref().map(stored_pieces).unwrap_or_default();
        let whole = item(WHOLE_KEY).filter(|_| pieces.is_empty());
        let (ring, stored) = match whole {
            // Written in pieces at the first save, which follows at once
            // with the `session` event.
            Some(text) => (Ring::from_text(&text, BROWSER_BYTES, PIECE_BYTES), Stored::default()),
            None => {
                let stored = Stored::read(pieces.iter().map(|(number, _)| *number));
                (Ring::from_pieces(pieces, BROWSER_BYTES, PIECE_BYTES), stored)
            }
        };
        if let Some(storage) = &storage {
            let _ = storage.remove_item(WHOLE_KEY);
        }
        BrowserSink {
            log: PageLog::resume(ring, dropped),
            input: input.then(|| (Vec::new(), 0)),
            files: Default::default(),
            saved: None,
            stored,
            trouble: None,
        }
    }

    /// Writes the pieces of the ring that changed since the last save, and
    /// removes those it dropped.
    fn save(&mut self) {
        self.saved = Some(Instant::now());
        let save = self.log.save(&mut self.stored);
        let saved = session_storage().and_then(|storage| {
            for (number, text) in &save.write {
                storage.set_item(&format!("{PIECE_KEY}{number}"), text).map_err(|_| StoreError::Full)?;
            }
            for number in save.remove {
                storage.remove_item(&format!("{PIECE_KEY}{number}")).map_err(|_| StoreError::Forbidden)?;
            }
            storage.set_item(DROPPED_KEY, &self.log.dropped().to_string()).map_err(|_| StoreError::Full)
        });
        if let Err(error) = saved {
            self.trouble.get_or_insert_with(|| format!("cannot keep the event log in this tab: {error}"));
        }
    }
}

impl Sink for BrowserSink {
    fn write(&mut self, record: Record) {
        match record {
            Record::Event(entry) => {
                self.log.push(line(&entry));
                if self.saved.is_none_or(|saved| saved.elapsed() >= SAVE_EVERY) {
                    self.save();
                }
            }
            Record::Feed(feed) => {
                if let Some((lines, bytes)) = &mut self.input {
                    let line = line(&feed);
                    if *bytes + line.len() + 1 > INPUT_BYTES {
                        // A record without its start cannot be replayed:
                        // it keeps its start and stops.
                        if self.trouble.is_none() {
                            let mib = INPUT_BYTES / (1024 * 1024);
                            self.trouble = Some(format!("the input record reached its {mib} MiB and stops here"));
                        }
                        *bytes = INPUT_BYTES;
                    } else {
                        *bytes += line.len() + 1;
                        lines.push(line);
                    }
                }
            }
            Record::File { path, text } => {
                if self.files.len() == KEPT_FILES {
                    self.files.pop_front();
                }
                self.files.push_back((path, text));
            }
        }
    }

    fn flush(&mut self) {
        self.save();
    }

    /// `sessionStorage` is written at once: a reload or a crash of the tab
    /// right after the event keeps it. Only the pieces that changed are
    /// written, mostly the last (D81).
    fn hurry(&mut self) {
        self.save();
    }

    fn trouble(&self) -> Option<String> {
        self.trouble.clone()
    }

    fn whole(&self) -> Option<String> {
        let feeds = self.input.iter().flat_map(|(lines, _)| lines.iter().map(String::as_str));
        let files = self.files.iter().map(|(path, text)| (path.as_str(), text.as_str()));
        let (events, dropped) = self.log.download();
        Some(bundle(events, dropped, feeds, files))
    }
}

/// Opens the journal of this page in `mode`: the event log always, the
/// input record with [`Mode::Full`].
pub fn open(mode: Mode) -> Journal {
    // Through `Reflect`: the `Navigator` binding is not among the crate's
    // `web-sys` features, and this is its one use.
    let agent = web_sys::window()
        .and_then(|window| js_sys::Reflect::get(&window, &"navigator".into()).ok())
        .and_then(|navigator| js_sys::Reflect::get(&navigator, &"userAgent".into()).ok())
        .and_then(|agent| agent.as_string())
        .unwrap_or_else(|| "a browser".to_owned());
    let about = About::now(mode, agent, Wall::local());
    Journal::new(BrowserSink::resume(mode == Mode::Full), about)
}

/// Reads `text`, a downloaded session log, as `paperplane --journal-summary`
/// reads it ([`super::read::bundle`]). For the browser tests: returns what
/// it holds as JSON, `{"kinds": [...], "feeds": n, "files": n, "cut": n}`
/// with the kind of every event in order, or `{"error": "..."}`.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = paperplaneReadSessionLog)]
pub fn read_session_log(text: &str) -> String {
    let answer = match super::read::bundle(text) {
        Ok(session) => {
            let kinds: Vec<serde_json::Value> = session
                .events
                .iter()
                .map(|entry| {
                    serde_json::to_value(entry.event()).map_or(serde_json::Value::Null, |event| event["kind"].clone())
                })
                .collect();
            serde_json::json!({
                "kinds": kinds,
                "feeds": session.feeds.len(),
                "files": session.files.len(),
                "cut": session.cut.len(),
                "damaged": session.damaged.len(),
                "dropped": session.dropped,
                "loads": super::read::page_loads(&session.events).len(),
            })
        }
        Err(error) => serde_json::json!({ "error": error.to_string() }),
    };
    answer.to_string()
}

/// Hands the whole session to the player as a download, named by its time.
pub fn download(journal: &Journal) -> Result<(), StoreError> {
    let text = journal.whole().ok_or(StoreError::Unavailable)?;
    let stamp = Wall::local().civil(time::unix_now()).file_name();
    crate::storage::browser::download(&Outgoing { file_name: format!("paperplane-session-{stamp}.jsonl"), text })
}
