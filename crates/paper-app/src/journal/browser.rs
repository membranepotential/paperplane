//! The browser's sink (D65). The event log lives in a [`Ring`] of
//! [`RING_BYTES`] and is copied to `sessionStorage` at most every
//! [`SAVE_EVERY`] and when the page hides, so a reload keeps it; that
//! storage has a quota of its own, apart from `localStorage`, where the
//! saved planes are. The input record (`?journal=full`) stays in memory up
//! to [`INPUT_BYTES`] and then stops: a record without its start cannot be
//! replayed. [`download`] hands the whole session to the player as a file.

use std::time::Duration;

use web_time::Instant;

use super::ring::Ring;
use super::sink::{Record, Sink, bundle, line};
use super::time::{self, Wall};
use super::{About, Journal, Mode};
use crate::storage::{Outgoing, StoreError};

/// The most bytes of the event log the browser keeps.
pub const RING_BYTES: usize = 1024 * 1024;
/// The most bytes of the input record the browser keeps.
pub const INPUT_BYTES: usize = 32 * 1024 * 1024;
/// The most kept states the browser keeps; the oldest go first.
pub const KEPT_FILES: usize = 100;
/// The ring goes to `sessionStorage` at most this often.
pub const SAVE_EVERY: Duration = Duration::from_secs(2);
/// The key of the ring in `sessionStorage`.
const KEY: &str = "paperplane/journal";

/// The sink in the browser.
#[derive(Debug)]
pub struct BrowserSink {
    ring: Ring,
    /// The input record, if it is written, and whether it ran full.
    input: Option<(Vec<String>, usize)>,
    files: std::collections::VecDeque<(String, String)>,
    saved: Option<Instant>,
    trouble: Option<StoreError>,
}

fn session_storage() -> Result<web_sys::Storage, StoreError> {
    let window = web_sys::window().ok_or(StoreError::Unavailable)?;
    window.session_storage().map_err(|_| StoreError::Forbidden)?.ok_or(StoreError::Unavailable)
}

impl BrowserSink {
    /// The sink, with the ring of this tab from before a reload.
    pub fn resume(input: bool) -> BrowserSink {
        let before = session_storage().ok().and_then(|storage| storage.get_item(KEY).ok().flatten());
        BrowserSink {
            ring: before.map_or_else(|| Ring::new(RING_BYTES), |text| Ring::from_text(&text, RING_BYTES)),
            input: input.then(|| (Vec::new(), 0)),
            files: Default::default(),
            saved: None,
            trouble: None,
        }
    }

    fn save(&mut self) {
        self.saved = Some(Instant::now());
        let saved = session_storage()
            .and_then(|storage| storage.set_item(KEY, &self.ring.text()).map_err(|_| StoreError::Full));
        if let Err(error) = saved {
            self.trouble.get_or_insert(error);
        }
    }
}

impl Sink for BrowserSink {
    fn write(&mut self, record: Record) {
        match record {
            Record::Event(entry) => {
                self.ring.push(line(&entry));
                if self.saved.is_none_or(|saved| saved.elapsed() >= SAVE_EVERY) {
                    self.save();
                }
            }
            Record::Feed(feed) => {
                if let Some((lines, bytes)) = &mut self.input {
                    let line = line(&feed);
                    if *bytes + line.len() + 1 > INPUT_BYTES {
                        self.input = None;
                        self.trouble.get_or_insert(StoreError::Full);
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

    fn trouble(&self) -> Option<StoreError> {
        self.trouble.clone()
    }

    fn whole(&self) -> Option<String> {
        let feeds = self.input.iter().flat_map(|(lines, _)| lines.iter().map(String::as_str));
        let files = self.files.iter().map(|(path, text)| (path.as_str(), text.as_str()));
        Some(bundle(self.ring.lines(), feeds, files))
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
