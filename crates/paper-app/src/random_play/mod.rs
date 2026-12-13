//! The random player: a test that plays the whole program through the
//! headless runner with actions nobody scripted, and checks after every
//! frame what must always hold.
//!
//! - [`actions`] draws the next action from a seed and the last frame.
//! - [`checks`] says what is wrong after a frame or an action.
//! - [`shrink`] cuts a failing list of actions down.
//! - [`known`] lists the defects found and not fixed yet, each with its
//!   regression test.
//! - This module runs actions against [`Headless`], one frame at a time,
//!   and holds the standing run over a few seeds and the hunt over many
//!   (ignored).
//! - [`replay_check`] records the standing runs with the session journal and
//!   replays each into a fresh core: a standing check of determinism (D64).
//!
//! A failure prints the seed, the check, and the short list of actions as
//! Rust code to paste into a regression test. Defects that are known and
//! not fixed yet are listed in [`known::KNOWN`]; the standing run lets exactly
//! those pass, so that a new defect still fails it.
//!
//! Run the hunt with, for example:
//!
//! ```text
//! PAPERPLANE_RANDOM_SEEDS=0..500 PAPERPLANE_RANDOM_LENGTH=200 PAPERPLANE_RANDOM_THREADS=6 \
//!     cargo test -p paper-app --release --lib random_play::hunt -- --ignored --nocapture
//! ```

mod actions;
mod checks;
mod known;
mod replay_check;
mod shrink;

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2};

pub use self::actions::{Action, Device, Dice, Drag, Gesture, Held, Middle, Place, Seen, WINDOWS, Window, control};
use self::checks::{Check, Finding, Watch};
use self::known::KNOWN;
use crate::headless::Headless;
use crate::journal::event::Screen;
use crate::journal::feed::{OpeningPlane, Start};
use crate::journal::{Journal, Opening, Recorder};
use crate::plane::Origin;
use crate::state::{KeepWork, Stage};
use crate::storage::text::Place as StorePlace;
use crate::storage::{Files, MemoryFiles, MemoryStore, PlaneFile, PlaneName, Store};
use crate::throw_stage::ToldPhase;

/// How a run starts: the window, and the plane opened in the Fold step, or
/// the gallery for `None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setup {
    pub window: Window,
    pub plane: Option<Origin>,
}

impl Setup {
    /// The setup of the run of `seed`: the seeds go round the windows, and
    /// every other round opens a plane of the gallery in the Fold step.
    pub fn of(seed: u64) -> Setup {
        let window = WINDOWS[(seed % WINDOWS.len() as u64) as usize];
        let origins: Vec<Origin> = Origin::all().collect();
        let round = seed / WINDOWS.len() as u64;
        let plane = (round % 2 == 1).then(|| origins[((round / 2) % origins.len() as u64) as usize]);
        Setup { window, plane }
    }

    /// The opening of the run, as the command line would make it.
    fn opening(self) -> Opening {
        let start = match self.plane {
            None => Start::Gallery,
            Some(origin) => {
                Start::Plane { plane: OpeningPlane::Gallery { id: origin.id().to_owned() }, step: Screen::Fold }
            }
        };
        Opening { start, ..Opening::classic_dart() }
    }

    /// The runner of the run, every call recorded by `journal`, as in the
    /// window.
    fn open(self, journal: Journal) -> Headless {
        let [width, height] = self.window.size;
        let opening = self.opening();
        let mut core = opening.core().expect("the gallery's planes open");
        let mut recorder = Recorder::new(journal);
        recorder.open(&opening, &core);
        let (store, files, place) = storage();
        recorder.attach_storage(&mut core, store, files, place, 1, KeepWork::Restore);
        Headless::recorded(core, recorder, width, height).scale(self.window.scale).touch(self.window.touch)
    }
}

/// Storage in memory, as the window gives the platform's: a store that a
/// few saved planes fill, and a folder of plane files to open, one of which
/// is no plane. So the player reaches the menu's entries about saving, the
/// shelf, the list of files, the plane in work kept, and the sentences of
/// the notice strip, also those about a full store and a file that does not
/// open. Nothing goes to the disk.
fn storage() -> (Box<dyn Store>, Box<dyn Files>, StorePlace) {
    let name = PlaneName::new("Shared dart").expect("a name");
    let dart = PlaneFile { name, program: paper_fold::Preset::ClassicDart.program() }.to_text();
    (
        Box::new(MemoryStore::with_room(64 * 1024)),
        Box::new(MemoryFiles::listing(&[("Shared dart.paperplane", &dart), ("Notes.paperplane", "no plane")])),
        StorePlace::Folder("/data/paperplane".to_owned()),
    )
}

/// A run that broke a check.
#[derive(Debug, Clone)]
pub struct Failure {
    pub seed: Option<u64>,
    pub setup: Setup,
    /// The actions up to and including the one in which the check failed.
    pub actions: Vec<Action>,
    pub finding: Finding,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(seed) = self.seed {
            writeln!(f, "seed {seed}")?;
        }
        writeln!(f, "check {:?}: {}", self.finding.check, self.finding.detail)?;
        writeln!(f, "let setup = {:?};", self.setup)?;
        writeln!(f, "let actions = [")?;
        for action in &self.actions {
            writeln!(f, "    {},", actions::Code(action))?;
        }
        write!(f, "];")
    }
}

/// Whether a run lets the defects of [`KNOWN`] pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tolerate {
    Known,
    Nothing,
}

/// The program under the random player: the runner, and what the checks
/// remember.
struct Player {
    app: Headless,
    watch: Watch,
    tolerate: Tolerate,
    /// The program as the last check of the plane saw it.
    checked_program: Option<paper_fold::FoldProgram>,
}

/// Seconds the program may keep asking for frames without input before it
/// counts as never resting, after a flight, a replay or a series ended;
/// with them it gets [`REST_IN_FLIGHT`] in all.
const REST_WITHIN: f64 = 5.0;
const REST_IN_FLIGHT: f64 = 150.0;
/// The time of a frame of the headless runner, which the window has at 60
/// frames a second.
const FRAME: f64 = 1.0 / 60.0;
/// The processor time of one physics step of a flight in the random
/// player's frame time: F2 measured 25 to 47 µs natively on a quiet machine
/// (D77). See [`Player::late`].
const STEP_TIME: f64 = 50e-6;
/// A program asks for its next frame within this time while it animates;
/// anything later counts as rest.
const AWAKE: Duration = Duration::from_secs(1);
/// The shortest time between two frames of a blinking text cursor.
const BLINK: Duration = Duration::from_millis(300);

type Checked = Result<(), Finding>;

impl Player {
    fn new(setup: Setup, tolerate: Tolerate) -> Player {
        Player::recorded(setup, tolerate, Journal::off())
    }

    fn recorded(setup: Setup, tolerate: Tolerate, journal: Journal) -> Player {
        Player { app: setup.open(journal), watch: Watch::default(), tolerate, checked_program: None }
    }

    /// What the last frame showed, for drawing the next action.
    fn seen(&self) -> Seen {
        let core = self.app.core();
        let [width, height] = self.app.pixel_size().map(|pixels| pixels as f32 / self.app.pixels_per_point());
        let layout = core.layout();
        Seen {
            window: Vec2::new(width, height),
            touch: layout.is_some_and(|layout| layout.metrics.touch),
            controls: core
                .controls()
                .iter()
                .map(|(id, control)| (id.as_str().to_owned(), control.rect, control.enabled))
                .collect(),
            marks: core.controls().marks().iter().map(|(at, _)| *at).collect(),
            surfaces: core.controls().surfaces().to_vec(),
            view: self.app.control("view").map(|view| view.rect),
            step: self.app.step(),
        }
    }

    /// Runs `frame`, which runs one frame with input (two for a new window
    /// size), and the checks after it. A window comes back for the input
    /// only once the last frame's work is done: if that took longer than a
    /// frame, the time first passes in a frame without input ([`Player::late`]).
    fn frame(&mut self, frame: impl FnOnce(&mut Headless)) -> Checked {
        let late = self.late();
        if late > 0.0 {
            self.checked(|app| app.pause(late))?;
        }
        self.checked(frame)
    }

    /// One frame without input, `extra` seconds later than the window would
    /// come back for it.
    fn tick(&mut self, extra: f64) -> Checked {
        let after = self.late() + extra;
        self.checked(|app| app.pause(after))
    }

    /// How much later than [`FRAME`] the window comes back after the last
    /// frame: by the time of the physics steps that a frame of "Throw it 20
    /// times" ran beyond it, at [`STEP_TIME`] each (D80). The real program
    /// gives a frame the time since the one before, and the series sets its
    /// steps by that (`throw_stage::series_budget`). Steps are what the frame
    /// did, so the same seed gives the same run on every machine; the time
    /// the frame was measured to take steers nothing.
    fn late(&self) -> f64 {
        self.series_steps().map_or(0.0, |steps| (steps as f64 * STEP_TIME - FRAME).max(0.0))
    }

    /// The physics steps the last frame of "Throw it 20 times" ran, while a
    /// series runs.
    fn series_steps(&self) -> Option<usize> {
        match self.app.core().app().stage() {
            Stage::Throw(stage) => stage.series_steps(),
            _ => None,
        }
    }

    /// Runs `frame` and the checks after it.
    fn checked(&mut self, frame: impl FnOnce(&mut Headless)) -> Checked {
        let start = work_time();
        frame(&mut self.app);
        let took = work_time().saturating_sub(start);
        let found = checks::after_frame(&self.app, &mut self.watch, took);
        self.first_new(found)
    }

    /// The first finding that is not a known defect, if the run lets those pass.
    fn first_new(&self, found: Vec<Finding>) -> Checked {
        let known =
            |finding: &Finding| self.tolerate == Tolerate::Known && KNOWN.iter().any(|known| known.covers(finding));
        match found.into_iter().find(|finding| !known(finding)) {
            Some(finding) => Err(finding),
            None => Ok(()),
        }
    }

    fn wait(&mut self, seconds: f32) -> Checked {
        let frames = ((seconds * 60.0).ceil() as usize).max(1);
        for _ in 0..frames {
            self.tick(0.0)?;
        }
        Ok(())
    }

    fn down(&mut self, device: Device, finger: u64, at: Pos2) -> Checked {
        match device {
            Device::Mouse => self.frame(|app| app.press(at)),
            Device::Finger => self.frame(|app| app.finger_down(finger, at)),
        }
    }

    fn to(&mut self, device: Device, finger: u64, at: Pos2) -> Checked {
        match device {
            Device::Mouse => self.frame(|app| app.move_to(at)),
            Device::Finger => self.frame(|app| app.finger_to(finger, at)),
        }
    }

    fn up(&mut self, device: Device, finger: u64, at: Pos2) -> Checked {
        match device {
            Device::Mouse => self.frame(|app| app.release(at)),
            Device::Finger => self.frame(|app| app.finger_up(finger, at)),
        }
    }

    fn key(&mut self, key: Key, pressed: bool, repeat: bool, modifiers: Modifiers) -> Checked {
        self.frame(|app| app.send([Event::Key { key, physical_key: None, pressed, repeat, modifiers }]))
    }

    /// The modifier keys held from now on. One frame.
    fn modifiers(&mut self, modifiers: Modifiers) -> Checked {
        self.frame(|app| app.send([Event::ModifiersChanged(modifiers)]))
    }

    /// Where `place` is now; `None` for a control that is not on screen.
    fn locate(&self, place: &Place) -> Option<Pos2> {
        match place {
            Place::Control { name, at: [x, y] } => {
                let rect = self.app.control(name)?.rect;
                Some(rect.min + rect.size() * Vec2::new(*x, *y))
            }
            Place::Window([x, y]) => Some(Pos2::new(*x, *y)),
        }
    }

    /// Does `action`, a frame at a time, and checks every frame.
    fn perform(&mut self, action: &Action) -> Checked {
        match action {
            Action::Point(place, gesture) => match self.locate(place) {
                Some(at) => self.gesture(at, gesture)?,
                None => self.tick(0.0)?,
            },
            Action::Key { key, held, repeats } => {
                let modifiers = held.modifiers();
                self.modifiers(modifiers)?;
                self.key(*key, true, false, modifiers)?;
                for _ in 0..*repeats {
                    self.key(*key, true, true, modifiers)?;
                }
                self.key(*key, false, false, modifiers)?;
                self.modifiers(Modifiers::NONE)?;
            }
            Action::HoldKey(key, seconds) => {
                self.key(*key, true, false, Modifiers::NONE)?;
                self.wait(*seconds)?;
                self.key(*key, false, false, Modifiers::NONE)?;
            }
            Action::Type { field, text } => {
                if let Some(at) = self.locate(&control(field, [0.5, 0.5])) {
                    let device = if self.app.core().layout().is_some_and(|layout| layout.metrics.touch) {
                        Device::Finger
                    } else {
                        Device::Mouse
                    };
                    self.down(device, 0, at)?;
                    self.up(device, 0, at)?;
                    let text = text.clone();
                    self.frame(|app| app.send([Event::Text(text)]))?;
                }
            }
            Action::Name { text } => {
                // All of the field's text is replaced, or taken away.
                self.modifiers(Modifiers::COMMAND)?;
                self.key(Key::A, true, false, Modifiers::COMMAND)?;
                self.key(Key::A, false, false, Modifiers::COMMAND)?;
                self.modifiers(Modifiers::NONE)?;
                if text.is_empty() {
                    self.key(Key::Backspace, true, false, Modifiers::NONE)?;
                    self.key(Key::Backspace, false, false, Modifiers::NONE)?;
                } else {
                    let text = text.clone();
                    self.frame(|app| app.send([Event::Text(text)]))?;
                }
            }
            Action::Wait(seconds) => self.wait(*seconds)?,
            Action::Pause(seconds) => self.tick(f64::from(*seconds))?,
            Action::Resize([width, height]) => self.frame(|app| app.resize(*width, *height))?,
            Action::Scale(scale) => self.frame(|app| app.set_scale(*scale))?,
            Action::Focus(focused) => self.frame(|app| app.set_focused(*focused))?,
            Action::PointerLeaves => self.frame(Headless::pointer_leaves)?,
            Action::UndoRedo => self.undo_redo()?,
            Action::Rest => self.rest()?,
        }
        self.check_plane()
    }

    fn gesture(&mut self, at: Pos2, gesture: &Gesture) -> Checked {
        match gesture {
            Gesture::Click(device) => {
                self.down(*device, 0, at)?;
                self.up(*device, 0, at)
            }
            Gesture::DoubleClick(device) => {
                for _ in 0..2 {
                    self.down(*device, 0, at)?;
                    self.up(*device, 0, at)?;
                }
                Ok(())
            }
            Gesture::LongPress(device, seconds) => {
                self.down(*device, 0, at)?;
                self.wait(*seconds)?;
                self.up(*device, 0, at)
            }
            Gesture::Drag(drag) => self.drag(at, drag),
            Gesture::RightClick => {
                self.frame(|app| app.press_button(PointerButton::Secondary, at))?;
                self.frame(|app| app.release_button(PointerButton::Secondary, at))
            }
            Gesture::Wheel(points) => self.frame(|app| {
                app.send([
                    Event::PointerMoved(at),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0.0, *points),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }),
            Gesture::Pinch { from, to } => {
                let fingers = |span: f32| [at - Vec2::X * span / 2.0, at + Vec2::X * span / 2.0];
                let [a, b] = fingers(*from);
                self.down(Device::Finger, 0, a)?;
                self.down(Device::Finger, 1, b)?;
                let mut last = [a, b];
                for step in 1..=6 {
                    let [a, b] = fingers(from + (to - from) * step as f32 / 6.0);
                    self.to(Device::Finger, 0, a)?;
                    self.to(Device::Finger, 1, b)?;
                    last = [a, b];
                }
                self.up(Device::Finger, 1, last[1])?;
                self.up(Device::Finger, 0, last[0])
            }
            Gesture::Zoom(factor) => self.frame(|app| app.send([Event::PointerMoved(at), Event::Zoom(*factor)])),
        }
    }

    fn drag(&mut self, from: Pos2, drag: &Drag) -> Checked {
        let Drag { device, by, frames, held, middle, cancelled } = *drag;
        let to = from + Vec2::new(by[0], by[1]);
        if held != Held::Nothing {
            self.modifiers(held.modifiers())?;
        }
        self.down(device, 0, from)?;
        let frames = frames.max(1);
        let mut second = None;
        for step in 1..=frames {
            if step == frames.div_ceil(2) {
                match middle {
                    Middle::Nothing => {}
                    Middle::SecondFinger => {
                        let at = from + Vec2::new(60.0, 40.0);
                        self.down(Device::Finger, 1, at)?;
                        second = Some(at);
                    }
                    Middle::Time(seconds) => self.wait(seconds)?,
                    Middle::Escape => {
                        self.key(Key::Escape, true, false, Modifiers::NONE)?;
                        self.key(Key::Escape, false, false, Modifiers::NONE)?;
                    }
                }
            }
            self.to(device, 0, from.lerp(to, f32::from(step) / f32::from(frames)))?;
        }
        match (cancelled, device) {
            (false, _) => self.up(device, 0, to)?,
            (true, Device::Finger) => self.frame(|app| app.finger_cancelled(0, to))?,
            (true, Device::Mouse) => {
                self.frame(|app| app.set_focused(false))?;
                self.frame(|app| app.set_focused(true))?;
            }
        }
        if let Some(at) = second {
            self.up(Device::Finger, 1, at)?;
        }
        if held != Held::Nothing {
            self.modifiers(Modifiers::NONE)?;
        }
        Ok(())
    }

    /// Undo and redo, if undo is offered: the program must come back as it was.
    fn undo_redo(&mut self) -> Checked {
        let offered = |app: &Headless, name: &str| app.control(name).is_some_and(|control| control.enabled);
        if !offered(&self.app, "undo") {
            return self.tick(0.0);
        }
        let before = self.app.core().app().plane.program().clone();
        let device = if self.app.core().layout().is_some_and(|layout| layout.metrics.touch) {
            Device::Finger
        } else {
            Device::Mouse
        };
        // The fold screen carries out an edit after it drew its buttons,
        // so their state follows in the next frame.
        let press = |player: &mut Player, name: &str| -> Checked {
            let at = player.locate(&control(name, [0.5, 0.5])).expect("offered");
            player.down(device, 0, at)?;
            player.up(device, 0, at)?;
            player.tick(0.0)
        };
        press(self, "undo")?;
        // Undo may do nothing, as while the menu has the pointer; then
        // there is nothing to redo.
        if self.app.core().app().plane.program() == &before {
            return Ok(());
        }
        if !offered(&self.app, "redo") {
            return Err(Finding::new(Check::UndoRedoChanges, "after undo, redo is not offered"));
        }
        press(self, "redo")?;
        if self.app.core().app().plane.program() != &before {
            return Err(Finding::new(Check::UndoRedoChanges, "undo then redo gives another program"));
        }
        Ok(())
    }

    /// No input until the program sleeps, as the window would: a frame at
    /// once when it asks for one, a later frame after the time it asks for.
    /// A field that has the keyboard blinks its text cursor, a frame each
    /// half second, as long as it has it: that counts as rest.
    ///
    /// The throw screen's scan for the mark "can fold up" (D77) is bounded
    /// work: its frames count apart, up to the most a scan can take
    /// ([`crate::throw_stage::MOST_SCAN_FRAMES`]), so a scan that never
    /// ends is still found.
    fn rest(&mut self) -> Checked {
        // Seconds without input in all, and since the last flight, replay
        // or series was on screen; frames of the scan for the mark.
        let (mut passed, mut still, mut scanning) = (0.0, 0.0, 0_usize);
        loop {
            let after = self.app.repaint_after();
            let blinks = self.app.core().egui_ctx().egui_wants_keyboard_input() && after >= BLINK;
            if after >= AWAKE || blinks {
                return self.first_new(checks::at_rest(&self.app).into_iter().collect());
            }
            let (phase, scans) = match self.app.core().app().stage() {
                Stage::Throw(stage) => (stage.told().map(|told| told.phase), stage.scans_for_mark()),
                _ => (None, false),
            };
            if matches!(phase, Some(ToldPhase::Flying | ToldPhase::Series | ToldPhase::Replay)) {
                still = 0.0;
            }
            if scanning > crate::throw_stage::MOST_SCAN_FRAMES {
                let detail = format!("the scan for the mark \"can fold up\" takes more than {scanning} frames");
                return Err(Finding::new(Check::NeverRests, detail));
            }
            if passed > REST_IN_FLIGHT || still > REST_WITHIN {
                let detail = format!(
                    "still asks for a frame after {after:?} after {still:.1} s without input, in {:?} {phase:?}",
                    self.app.step()
                );
                return Err(Finding::new(Check::NeverRests, detail));
            }
            let seconds = if after.is_zero() { FRAME } else { after.as_secs_f64() };
            if scans {
                scanning += 1;
            } else {
                passed += seconds;
                still += seconds;
            }
            self.tick(if after.is_zero() { 0.0 } else { seconds })?;
        }
    }

    /// The plane against its program, when the program changed.
    fn check_plane(&mut self) -> Checked {
        let plane = &self.app.core().app().plane;
        if self.checked_program.as_ref() == Some(plane.program()) {
            return Ok(());
        }
        let found = checks::after_action(plane);
        self.checked_program = Some(plane.program().clone());
        self.first_new(found.into_iter().collect())
    }
}

/// The message of a panic.
/// The processor time this thread has used so far. A frame is timed by it
/// and not by the clock on the wall, so that a machine busy with other work
/// does not make a frame look slow. Time the thread waits, for the graphics
/// card or for another thread, does not count.
#[cfg(unix)]
fn work_time() -> Duration {
    let used = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    Duration::new(used.tv_sec.unsigned_abs(), used.tv_nsec.unsigned_abs() as u32)
}

/// Where the thread's processor time cannot be read: the time since the
/// first call.
#[cfg(not(unix))]
fn work_time() -> Duration {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a message".to_owned())
}

/// Does `action` and returns the first finding, a panic included.
fn step(player: &mut Player, action: &Action) -> Checked {
    match catch_unwind(AssertUnwindSafe(|| player.perform(action))) {
        Ok(checked) => checked,
        Err(payload) => Err(Finding::new(Check::Panics, panic_message(payload.as_ref()))),
    }
}

/// Plays `length` actions drawn from `seed`. Returns the first failure, as
/// it happened, not shrunk.
pub fn play(seed: u64, length: usize) -> Option<Failure> {
    play_recorded(seed, length, Journal::off()).err()
}

/// [`play`], with every call into the core recorded by `journal`. Returns
/// the player at the end, or the first failure.
fn play_recorded(seed: u64, length: usize, journal: Journal) -> Result<Player, Failure> {
    let setup = Setup::of(seed);
    let mut player = match catch_unwind(AssertUnwindSafe(|| Player::recorded(setup, Tolerate::Known, journal))) {
        Ok(player) => player,
        Err(payload) => {
            let finding = Finding::new(Check::Panics, panic_message(payload.as_ref()));
            return Err(Failure { seed: Some(seed), setup, actions: Vec::new(), finding });
        }
    };
    let mut dice = Dice::seeded(seed);
    let mut done = Vec::with_capacity(length);
    for _ in 0..length {
        let action = actions::draw(&mut dice, &player.seen());
        done.push(action.clone());
        if let Err(finding) = step(&mut player, &action) {
            return Err(Failure { seed: Some(seed), setup, actions: done, finding });
        }
    }
    // The end of a run: the program comes to rest.
    done.push(Action::Rest);
    match step(&mut player, &Action::Rest) {
        Ok(()) => Ok(player),
        Err(finding) => Err(Failure { seed: Some(seed), setup, actions: done, finding }),
    }
}

/// Plays `actions` from `setup`. Returns the first finding.
pub fn replay(setup: Setup, actions: &[Action], tolerate_known: bool) -> Option<Finding> {
    let tolerate = if tolerate_known { Tolerate::Known } else { Tolerate::Nothing };
    let mut player = match catch_unwind(AssertUnwindSafe(|| Player::new(setup, tolerate))) {
        Ok(player) => player,
        Err(payload) => return Some(Finding::new(Check::Panics, panic_message(payload.as_ref()))),
    };
    actions.iter().find_map(|action| step(&mut player, action).err())
}

/// `failure` with its actions cut down to a short list that fails with a
/// finding of the same signature, or `None` if a replay of all its actions
/// does not fail so: a frame slow only while the machine was busy.
pub fn shrunk(failure: Failure) -> Option<Failure> {
    let signature = failure.finding.signature();
    let fails =
        |actions: &[Action]| replay(failure.setup, actions, true).is_some_and(|found| found.signature() == signature);
    if !fails(&failure.actions) {
        return None;
    }
    let actions = shrink::shrink(failure.actions.clone(), fails);
    let finding = replay(failure.setup, &actions, true).unwrap_or(failure.finding.clone());
    Some(Failure { actions, finding, ..failure })
}

/// Seeds and lengths of the standing run: every window, the gallery and a
/// plane of the gallery, in a debug build in well under a minute.
const STANDING_SEEDS: std::ops::Range<u64> = 0..18;
const STANDING_LENGTH: usize = 40;

#[test]
fn the_random_player_breaks_nothing() {
    let start = Instant::now();
    let failures: Vec<Failure> = STANDING_SEEDS
        .filter_map(|seed| {
            let run = Instant::now();
            let failure = play(seed, STANDING_LENGTH);
            println!("seed {seed}: {:.1} s", run.elapsed().as_secs_f64());
            let short = shrunk(failure?);
            if short.is_none() {
                println!("seed {seed}: FLAKY, its failure did not come again in a replay");
            }
            short
        })
        .collect();
    let report: Vec<String> = failures.iter().map(Failure::to_string).collect();
    println!("the random player: {} runs in {:.1} s", STANDING_SEEDS.count(), start.elapsed().as_secs_f64());
    assert!(failures.is_empty(), "{} runs failed:\n\n{}", failures.len(), report.join("\n\n"));
}

/// `SlowFrame` catches a frame that works more than a second on its thread,
/// whatever time the random player gives the frames (D80).
#[test]
fn a_frame_that_works_more_than_a_second_is_slow() {
    let mut player = Player::new(Setup::of(0), Tolerate::Nothing);
    let found = player.frame(|app| {
        let start = work_time();
        while work_time().saturating_sub(start) < Duration::from_millis(1100) {
            std::hint::black_box(start);
        }
        app.advance(0.0);
    });
    assert_eq!(found.map_err(|finding| finding.check), Err(Check::SlowFrame));
}

/// A range of seeds from the environment, as `0..2000`, or `default`.
fn seeds_from_env(default: std::ops::Range<u64>) -> std::ops::Range<u64> {
    let Ok(text) = std::env::var("PAPERPLANE_RANDOM_SEEDS") else { return default };
    let (from, to) = text.split_once("..").expect("PAPERPLANE_RANDOM_SEEDS is a range like 0..2000");
    from.trim().parse().expect("a whole number")..to.trim().parse().expect("a whole number")
}

fn number_from_env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().map_or(default, |text| text.trim().parse().expect("a whole number"))
}

/// The hunt: many seeds, long runs, spread over threads. Prints every
/// distinct failure once, shrunk, and how often it was met.
#[test]
#[ignore = "the hunt for defects: minutes to hours; see the module documentation"]
fn hunt() {
    let seeds = seeds_from_env(0..200);
    let length = number_from_env("PAPERPLANE_RANDOM_LENGTH", 200);
    let threads = number_from_env("PAPERPLANE_RANDOM_THREADS", 6).max(1);
    let start = Instant::now();
    let all: Vec<u64> = seeds.clone().collect();
    let found = std::sync::Mutex::new(BTreeMap::<String, (usize, Failure)>::new());
    std::thread::scope(|scope| {
        for part in all.chunks(all.len().div_ceil(threads).max(1)) {
            let found = &found;
            scope.spawn(move || {
                for seed in part {
                    let Some(failure) = play(*seed, length) else { continue };
                    let signature = failure.finding.signature();
                    let new = {
                        let mut found = found.lock().expect("no thread panics while it holds the list");
                        let entry = found.entry(signature.clone()).or_insert((0, failure.clone()));
                        entry.0 += 1;
                        entry.0 == 1
                    };
                    if new {
                        let Some(short) = shrunk(failure) else {
                            println!("FLAKY seed {seed}: {signature} did not come again in a replay");
                            found.lock().expect("no thread panics while it holds the list").remove(&signature);
                            continue;
                        };
                        println!("NEW {signature}\n{short}\n");
                        let mut found = found.lock().expect("no thread panics while it holds the list");
                        if let Some(entry) = found.get_mut(&signature) {
                            entry.1 = short;
                        }
                    } else {
                        println!("again seed {seed}: {signature}");
                    }
                }
            });
        }
    });
    let found = found.into_inner().expect("no thread panicked");
    println!(
        "the hunt: {} runs of {length} actions in {:.0} s, {} distinct failures",
        all.len(),
        start.elapsed().as_secs_f64(),
        found.len()
    );
    for (signature, (count, failure)) in &found {
        println!("{count:5} × {signature}  (seed {:?}, {} actions)", failure.seed, failure.actions.len());
    }
}
