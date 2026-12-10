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
use super::read::Session;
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
    /// A replay of `feeds`, whose first is the opening.
    pub fn new(feeds: Vec<Feed>) -> Result<Replay, ReplayError> {
        Replay::recorded(feeds, Journal::off())
    }

    /// A replay of `feeds` that keeps its own `journal`, as the window
    /// does: on the build that recorded the feeds it writes the same
    /// events.
    pub fn recorded(feeds: Vec<Feed>, journal: Journal) -> Result<Replay, ReplayError> {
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
                let output = self.recorder.frame(&mut self.core, record.input());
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
/// later formats added: the notice of the first frame, the rows of the step
/// list, the keys of a frame that types text, the shape a throw left the
/// hand in; and it wrote `saved_as` for an opened file and named a control
/// behind an open dialog as pressed. Against such a log the check compares
/// only what both formats write alike: what the core did.
fn compared(entry: &Entry, format: u32) -> Option<(u64, serde_json::Value)> {
    const NEWER: [&str; 6] = ["notice", "saved_as", "pressed", "key", "typed", "trouble"];
    const ADDED: [&str; 5] = ["row", "rows", "after_row", "part", "release"];
    if !entry.event().replayed() {
        return None;
    }
    let mut value = serde_json::to_value(entry.event()).ok()?;
    if format < super::event::FORMAT {
        if value["kind"].as_str().is_some_and(|kind| NEWER.contains(&kind)) {
            return None;
        }
        if let Some(fields) = value.as_object_mut() {
            fields.retain(|key, _| !ADDED.contains(&key.as_str()));
        }
    }
    Some((entry.frame(), value))
}

/// Compares the events a replay writes with the recorded ones as it goes:
/// those a replay writes again ([`Event::replayed`]), in order, each in
/// the same frame. The first difference is the [`Divergence`].
#[derive(Debug)]
pub struct Check {
    /// The format of the recorded log.
    format: u32,
    recorded: Vec<(u64, serde_json::Value)>,
    /// The next recorded event to meet.
    next: usize,
    replayed: MemoryLog,
    /// The replayed lines compared so far.
    seen: usize,
    divergence: Option<Divergence>,
}

impl Check {
    /// A check of a replay against `recorded`, the events of the page load
    /// whose input record it plays, and the journal the replay keeps.
    pub fn new(recorded: &[Entry]) -> (Check, Journal) {
        let (sink, replayed) = MemorySink::new();
        let journal = Journal::new(sink, About::now(Mode::Events, "a replay".into(), Wall::UTC));
        let format = match recorded.first().map(Entry::event) {
            Some(Event::Session(about)) => about.format,
            _ => super::event::FORMAT,
        };
        let recorded = recorded.iter().filter_map(|entry| compared(entry, format)).collect();
        (Check { format, recorded, next: 0, replayed, seen: 0, divergence: None }, journal)
    }

    pub fn divergence(&self) -> Option<&Divergence> {
        self.divergence.as_ref()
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
        for (frame, again) in lines.iter().filter_map(|entry| compared(entry, self.format)) {
            match self.recorded.get(self.next) {
                Some((at, recorded)) if *at == frame && *recorded == again => self.next += 1,
                Some((at, recorded)) if *at == frame && recorded["kind"] == again["kind"] => {
                    let kind = again["kind"].as_str().unwrap_or("event");
                    let (path, was, is) = first_difference(recorded, &again, String::new());
                    let what =
                        format!("{kind} at frame {frame} differs in {path}: the record has {was}, the replay {is}");
                    return Some(Divergence { frame, what });
                }
                Some((at, recorded)) => {
                    let what =
                        format!("the record has at frame {at} {recorded}; the replay wrote at frame {frame} {again}");
                    return Some(Divergence { frame: frame.min(*at), what });
                }
                None => {
                    let what = format!("the replay wrote at frame {frame} {again}; the record has no more");
                    return Some(Divergence { frame, what });
                }
            }
        }
        // Once a frame runs, the frames before it are over.
        if let Played::Frame { number, .. } = played
            && let Some((at, recorded)) = self.recorded.get(self.next).filter(|(at, _)| at < number)
        {
            let what = format!("the record has at frame {at} {recorded}; the replay wrote nothing");
            return Some(Divergence { frame: *at, what });
        }
        None
    }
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
    /// `frame-000412.png` or `at-14-30-12.png`.
    pub wanted: BTreeMap<u64, String>,
    /// The moments that name no frame of the input record, and why.
    pub skipped: Vec<String>,
}

/// The frames `moments` name in `session`: in its last page load, the one
/// whose input record the file holds (see [`super::read::page_loads`]).
pub fn frames_of(session: &Session, moments: &[Moment]) -> Frames {
    let events = session.last_load();
    let mut frames = Frames::default();
    for moment in moments {
        match moment {
            Moment::ThrowEnds => {
                for entry in events {
                    if let Event::Landed { throw, .. } = entry.event() {
                        frames.wanted.insert(entry.frame(), format!("throw-{}.png", throw.get()));
                    }
                }
            }
            Moment::Frame(number) => {
                frames.wanted.insert(*number, format!("frame-{number:06}.png"));
            }
            Moment::Clock(clock) => match frame_at_clock(events, &session.feeds, clock) {
                Some(number) => {
                    frames.wanted.insert(number, format!("at-{}.png", clock.replace(':', "-")));
                }
                None => frames.skipped.push(format!("{clock}: before the start of the input record")),
            },
        }
    }
    if session.events.len() > events.len() {
        frames.skipped.push(format!(
            "the file holds {} page loads; only the last one has an input record, and its frames count from 1",
            super::read::page_loads(&session.events).len()
        ));
    }
    frames
}

/// Seconds since midnight of a time of day "14:30:12" or "14:30".
fn seconds_of_day(clock: &str) -> Option<i64> {
    let mut parts = clock.trim().split(':').map(|part| part.parse::<i64>().ok());
    let hours = parts.next()??;
    let minutes = parts.next()??;
    let seconds = parts.next().unwrap_or(Some(0))?;
    ((0..24).contains(&hours) && (0..60).contains(&minutes) && (0..61).contains(&seconds))
        .then_some(hours * 3600 + minutes * 60 + seconds)
}

/// The first frame at or after the time of day `clock`: from the last
/// event of `events` at or before it, the program's clock says how far on
/// it is, counted in the frames of `feeds`.
fn frame_at_clock(events: &[Entry], feeds: &[Feed], clock: &str) -> Option<u64> {
    let wanted = seconds_of_day(clock)?;
    let before = events
        .iter()
        .rev()
        .filter_map(|entry| Some((entry, seconds_of_day(entry.clock())?)))
        .find(|(_, at)| *at <= wanted)?;
    let t = before.0.t() + (wanted - before.1) as f64;
    let mut elapsed = 0.0;
    let mut number = 0;
    for feed in feeds {
        if let Feed::Frame(record) = feed {
            number += 1;
            elapsed += record.dt.max(0.0);
            if elapsed >= t {
                return Some(number);
            }
        }
    }
    (number > 0).then_some(number)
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
    let Frames { wanted, mut skipped } = frames_of(session, moments);
    std::fs::create_dir_all(out).map_err(|error| PicturesError::Folder(error.to_string()))?;
    let gpu = pollster::block_on(Gpu::headless()).map_err(PicturesError::NoGpu)?;
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let mut textures = PictureTextures::default();
    let mut delta = egui::TexturesDelta::default();
    let (mut check, journal) = Check::new(session.last_load());
    let mut replay = Replay::recorded(session.feeds.clone(), journal)?;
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
    Ok(Pictures { written, divergence, skipped })
}
