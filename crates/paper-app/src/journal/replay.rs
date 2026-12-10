//! The input record played into a fresh core (D64). On the build that
//! wrote it, the core reaches the same state after every frame; the test
//! `tests/journal_replay.rs` checks that. [`pictures`] replays a session
//! with a GPU and writes the frames a reader asks for: the end of every
//! throw, a frame by its number, or a moment by its time of day.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use paper_render::{Gpu, Renderer, UiFrame};

use super::event::Event;
use super::feed::{Feed, OpeningError};
use super::read::Session;
use super::tape::{Answers, Miss, PlayedFiles, PlayedStore, SharedAnswers};
use super::{Journal, Recorder};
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

/// The frames `moments` name in `session`, each with the name of its
/// picture, such as `throw-3.png`, `frame-000412.png` or `at-14-30-12.png`.
pub fn frames_of(session: &Session, moments: &[Moment]) -> BTreeMap<u64, String> {
    let mut frames = BTreeMap::new();
    for moment in moments {
        match moment {
            Moment::ThrowEnds => {
                for entry in &session.events {
                    if let Event::Landed { throw, .. } = entry.event() {
                        frames.insert(entry.frame(), format!("throw-{}.png", throw.get()));
                    }
                }
            }
            Moment::Frame(number) => {
                frames.insert(*number, format!("frame-{number:06}.png"));
            }
            Moment::Clock(clock) => {
                if let Some(number) = frame_at_clock(session, clock) {
                    frames.insert(number, format!("at-{}.png", clock.replace(':', "-")));
                }
            }
        }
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
/// event at or before it, the program's clock says how far on it is.
fn frame_at_clock(session: &Session, clock: &str) -> Option<u64> {
    let wanted = seconds_of_day(clock)?;
    let before = session
        .events
        .iter()
        .rev()
        .filter_map(|entry| Some((entry, seconds_of_day(entry.clock())?)))
        .find(|(_, at)| *at <= wanted)?;
    let t = before.0.t() + (wanted - before.1) as f64;
    let mut elapsed = 0.0;
    let mut number = 0;
    for feed in &session.feeds {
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

/// Replays `session` with a GPU and writes a picture of each frame
/// `moments` name into `out`, as the window showed it. Returns the files
/// written, by frame.
pub fn pictures(session: &Session, moments: &[Moment], out: &Path) -> Result<Vec<(u64, PathBuf)>, PicturesError> {
    let wanted = frames_of(session, moments);
    std::fs::create_dir_all(out).map_err(|error| PicturesError::Folder(error.to_string()))?;
    let gpu = pollster::block_on(Gpu::headless()).map_err(PicturesError::NoGpu)?;
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let mut textures = PictureTextures::default();
    let mut delta = egui::TexturesDelta::default();
    let mut replay = Replay::new(session.feeds.clone())?;
    let mut written = Vec::new();
    loop {
        let mut render = |job: &PictureJob, recorded: Rendered| match recorded {
            Ok(_) => textures.render(&gpu, &mut renderer, job),
            Err(error) => Err(error),
        };
        let Some(played) = replay.step(&mut render) else { break };
        let Played::Frame { number, size, mut output, .. } = played else { continue };
        delta.append(std::mem::take(&mut output.ui.textures_delta));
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
        let path = out.join(name);
        image.save_png(&path)?;
        written.push((number, path));
        if wanted.last_key_value().is_some_and(|(last, _)| number >= *last) {
            break;
        }
    }
    // Changes after the last picture: no frame draws them any more.
    delta.clear();
    Ok(written)
}
