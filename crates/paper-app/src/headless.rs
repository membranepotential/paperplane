//! The headless runner: drives the core with scripted input and renders
//! frames to images with the real renderer, without a window. Tests,
//! `--screenshot` and coding agents use it.
//!
//! ```no_run
//! use paper_app::headless::Headless;
//!
//! let mut app = Headless::new(390.0, 844.0).scale(3.0).touch(true);
//! app.tap("step-shape")?;
//! app.tap("sheet-grip")?;
//! app.advance(0.5);
//! assert!(app.is_visible("sheet-body"));
//! app.snapshot()?.save_png(std::path::Path::new("shape-phone.png"))?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Positions are in points, from the window's top left corner. Every action
//! runs the frames it needs, at 60 frames per second.

use std::time::Duration;

use egui::epaint::MarginF32;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase, Vec2};
use paper_render::{Camera, Gpu, GpuError, ImageError, Renderer, RgbaImage, UiFrame};

use crate::core::{Core, FrameInput, SceneFrame};
use crate::journal::{Journal, Recorder};
use crate::pictures::{PictureJob, PictureTextures, PictureWork};
use crate::plane::Origin;
use crate::state::{App, Step};
use crate::ui::dump::ShownText;
use crate::ui::registry::Control;

/// Seconds per frame of the runner.
const FRAME_TIME: f64 = 1.0 / 60.0;
/// Frames run after a click or tap: a menu that opens needs one pass to
/// measure itself before it shows, as in a window.
const SETTLE_FRAMES: usize = 2;
/// Frames a drag takes from start to end.
const DRAG_FRAMES: usize = 12;
/// The most pictures a snapshot renders before it draws the frame.
const MAX_PICTURE_FRAMES: usize = 64;

/// A script step failed.
#[derive(Debug, thiserror::Error)]
pub enum ScriptError {
    #[error("no visible control is called {0:?}")]
    NoSuchControl(String),
    #[error("the control {0:?} is disabled")]
    Disabled(String),
}

#[derive(Debug, thiserror::Error)]
pub enum SnapshotError {
    #[error("no graphics adapter: {0}")]
    NoGpu(#[source] GpuError),
    #[error(transparent)]
    Image(#[from] ImageError),
}

/// The program in a window that does not exist.
#[derive(Debug)]
pub struct Headless {
    core: Core,
    /// The frames and the pictures go through it, as in the window: the
    /// session journal, off unless [`Headless::recorded`] made the runner.
    recorder: Recorder,
    size: Vec2,
    scale: f32,
    touch: bool,
    time: f64,
    events: Vec<Event>,
    /// The touch that also moves egui's pointer, as egui-winit does.
    pointer_touch: Option<u64>,
    /// Whether the window has the keyboard focus.
    focused: bool,
    /// Insets the next frame tells egui, as a browser does when they change.
    safe_area: Option<egui::SafeAreaInsets>,
    /// Texture changes since the last rendered frame: egui sends each once.
    textures: egui::TexturesDelta,
    /// The 3D part of the last frame.
    scene: Option<SceneFrame>,
    /// The picture the last frame asked for; a snapshot renders it, and
    /// the ones that follow.
    picture_job: Option<PictureJob>,
    /// The textures of the pictures, once a snapshot has opened the GPU.
    pictures: PictureTextures,
    /// When the last frame asked for the next one.
    repaint_after: Duration,
    gpu: Option<(Gpu, Renderer)>,
}

impl Headless {
    /// A window of `width` by `height` points at a pixel ratio of 1, with the
    /// Classic dart in the Fold step.
    pub fn new(width: f32, height: f32) -> Self {
        let dart = Origin::Preset(paper_fold::Preset::ClassicDart);
        Headless::with_core(Core::new(App::new(dart)), width, height)
    }

    /// The program as it starts without options: in the plane gallery.
    pub fn start(width: f32, height: f32) -> Self {
        Headless::with_core(Core::new(App::start()), width, height)
    }

    pub fn with_core(core: Core, width: f32, height: f32) -> Self {
        Headless::recorded(core, Recorder::default(), width, height)
    }

    /// The runner of `core`, with every frame and every picture recorded
    /// by `recorder`, as the window does. The recorder has heard how the
    /// core started (`Recorder::open`), and the storage attached to it.
    pub fn recorded(mut core: Core, recorder: Recorder, width: f32, height: f32) -> Self {
        core.record_texts();
        let mut headless = Headless {
            core,
            recorder,
            size: Vec2::new(width, height),
            scale: 1.0,
            touch: false,
            time: 0.0,
            events: Vec::new(),
            pointer_touch: None,
            focused: true,
            safe_area: None,
            textures: egui::TexturesDelta::default(),
            scene: None,
            picture_job: None,
            pictures: PictureTextures::default(),
            repaint_after: Duration::ZERO,
            gpu: None,
        };
        // Two frames: the first lays out, the second knows where everything is.
        headless.frames(2);
        headless
    }

    /// Physical pixels per point, like a phone's device pixel ratio.
    pub fn scale(mut self, scale: f32) -> Self {
        self.set_scale(scale);
        self
    }

    /// Whether the platform reports a touch screen.
    pub fn touch(mut self, touch: bool) -> Self {
        self.touch = touch;
        self.frames(2);
        self
    }

    pub fn core(&self) -> &Core {
        &self.core
    }

    pub fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    pub fn journal(&self) -> &Journal {
        self.recorder.journal()
    }

    /// The parts of the window the device covers, in points: the notch and
    /// the home bar of a phone.
    pub fn safe_area(mut self, insets: MarginF32) -> Self {
        self.safe_area = Some(egui::SafeAreaInsets(insets));
        self.frames(2);
        self
    }

    /// The step that is open. `None` in the gallery.
    pub fn step(&self) -> Option<Step> {
        self.core.step()
    }

    /// The camera of the last frame.
    pub fn camera(&self) -> Option<Camera> {
        self.scene.as_ref().map(|scene| scene.camera)
    }

    /// The 3D part of the last frame: camera, paper and lines.
    pub fn scene(&self) -> Option<&SceneFrame> {
        self.scene.as_ref()
    }

    /// How many pictures the last frame asked for that no snapshot has
    /// rendered yet.
    pub fn pending_pictures(&self) -> usize {
        self.core.pending_pictures()
    }

    /// Every piece of text the last frame drew.
    pub fn texts(&self) -> &[ShownText] {
        self.core.texts()
    }

    /// True if the last frame drew `text` as one piece.
    pub fn shows_text(&self, text: &str) -> bool {
        self.texts().iter().any(|shown| shown.text == text)
    }

    /// How long the last frame lets the window sleep before it wants the
    /// next one. A window shell draws again sooner only on input.
    pub fn repaint_after(&self) -> Duration {
        self.repaint_after
    }

    /// The control called `name` as drawn in the last frame.
    pub fn control(&self, name: &str) -> Option<Control> {
        self.core.controls().get(name)
    }

    pub fn is_visible(&self, name: &str) -> bool {
        self.control(name).is_some()
    }

    /// Physical pixels per point.
    pub fn pixels_per_point(&self) -> f32 {
        self.scale
    }

    /// The size of the window in physical pixels.
    pub fn pixel_size(&self) -> [u32; 2] {
        [(self.size.x * self.scale).round() as u32, (self.size.y * self.scale).round() as u32]
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.size = Vec2::new(width, height);
        self.frames(2);
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
        self.frames(2);
    }

    /// Lets `seconds` pass, a frame at a time.
    pub fn advance(&mut self, seconds: f64) {
        self.frames((seconds / FRAME_TIME).ceil().max(1.0) as usize);
    }

    /// One frame after `seconds` in which nothing was drawn, as when the
    /// window was hidden.
    pub fn pause(&mut self, seconds: f64) {
        self.time += seconds;
        let mut input = self.input();
        input.dt += seconds;
        self.run(input);
    }

    /// Clicks the control called `name` with the mouse, in its middle.
    pub fn click(&mut self, name: &str) -> Result<(), ScriptError> {
        let at = self.target(name)?;
        self.mouse_move(at);
        self.mouse_button(at, true);
        self.mouse_button(at, false);
        self.frames(SETTLE_FRAMES);
        Ok(())
    }

    /// Taps the control called `name` with a finger.
    pub fn tap(&mut self, name: &str) -> Result<(), ScriptError> {
        let at = self.target(name)?;
        self.touch_event(0, TouchPhase::Start, at);
        self.touch_event(0, TouchPhase::End, at);
        self.frames(SETTLE_FRAMES);
        Ok(())
    }

    /// Taps the control called `name` with a finger that stays down for
    /// `seconds`. With 0 the finger comes down and goes up within one frame,
    /// as on a device that draws slowly.
    pub fn tap_lasting(&mut self, name: &str, seconds: f64) -> Result<(), ScriptError> {
        let at = self.target(name)?;
        self.push_touch(0, TouchPhase::Start, at);
        if seconds > 0.0 {
            self.advance(seconds);
        }
        self.push_touch(0, TouchPhase::End, at);
        self.frames(SETTLE_FRAMES);
        Ok(())
    }

    /// Presses `key` and lets it go.
    pub fn key(&mut self, key: Key) {
        self.key_down(key);
        self.key_up(key);
    }

    /// `key` goes down and stays down until [`Headless::key_up`], as while
    /// the player holds Space to charge a throw. One frame.
    pub fn key_down(&mut self, key: Key) {
        self.key_event(key, true);
    }

    /// `key` goes up. One frame.
    pub fn key_up(&mut self, key: Key) {
        self.key_event(key, false);
    }

    fn key_event(&mut self, key: Key, pressed: bool) {
        self.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
        self.frames(1);
    }

    /// One frame with `events` as egui gets them from the platform, for
    /// input that no other action makes: modifier keys held
    /// (`Event::ModifiersChanged`), a key with modifiers, a key repeat,
    /// typed text, a zoom gesture, a wheel turn without the frames that
    /// [`Headless::scroll`] lets pass.
    pub fn send(&mut self, events: impl IntoIterator<Item = Event>) {
        self.events.extend(events);
        self.frames(1);
    }

    /// The mouse goes to `to`. One frame.
    pub fn move_to(&mut self, to: Pos2) {
        self.events.push(Event::PointerMoved(to));
        self.frames(1);
    }

    /// As [`Headless::move_to`].
    pub fn mouse_move(&mut self, to: Pos2) {
        self.move_to(to);
    }

    /// The mouse goes to `at` and its left button goes down and stays down
    /// until [`Headless::release`]. One frame.
    pub fn press(&mut self, at: Pos2) {
        self.press_button(PointerButton::Primary, at);
    }

    /// The mouse goes to `at` and its left button goes up. One frame.
    pub fn release(&mut self, at: Pos2) {
        self.release_button(PointerButton::Primary, at);
    }

    /// [`Headless::press`] with another button, such as the right one.
    pub fn press_button(&mut self, button: PointerButton, at: Pos2) {
        self.events.push(Event::PointerMoved(at));
        self.button_event(button, at, true);
    }

    /// [`Headless::release`] with another button.
    pub fn release_button(&mut self, button: PointerButton, at: Pos2) {
        self.events.push(Event::PointerMoved(at));
        self.button_event(button, at, false);
    }

    /// The mouse leaves the window. A button that is down stays down, as in
    /// a window. One frame.
    pub fn pointer_leaves(&mut self) {
        self.events.push(Event::PointerGone);
        self.frames(1);
    }

    /// The window loses the keyboard focus (`false`) or gets it back. A lost
    /// focus ends a press, as in the window shell: no release follows it.
    /// One frame.
    pub fn set_focused(&mut self, focused: bool) {
        if !focused {
            self.events.extend(crate::window::release_events(self.core.egui_ctx(), None));
            self.pointer_touch = None;
        }
        self.focused = focused;
        self.events.push(Event::WindowFocused(focused));
        self.frames(1);
    }

    /// Finger number `finger` comes down at `at` and stays until
    /// [`Headless::finger_up`]. The first finger down also moves egui's
    /// pointer, as in a browser; a second one only touches. One frame.
    pub fn finger_down(&mut self, finger: u64, at: Pos2) {
        self.touch_event(finger, TouchPhase::Start, at);
    }

    /// Finger number `finger` moves to `at`. One frame.
    pub fn finger_to(&mut self, finger: u64, at: Pos2) {
        self.touch_event(finger, TouchPhase::Move, at);
    }

    /// Finger number `finger` lifts at `at`. One frame.
    pub fn finger_up(&mut self, finger: u64, at: Pos2) {
        self.touch_event(finger, TouchPhase::End, at);
    }

    /// The system takes finger number `finger` away at `at`, as for a
    /// system gesture: no release follows. One frame.
    pub fn finger_cancelled(&mut self, finger: u64, at: Pos2) {
        self.touch_event(finger, TouchPhase::Cancel, at);
    }

    /// Drags with the left mouse button.
    pub fn drag(&mut self, from: Pos2, to: Pos2) {
        self.mouse_move(from);
        self.mouse_button(from, true);
        for i in 1..=DRAG_FRAMES {
            self.events.push(Event::PointerMoved(from.lerp(to, i as f32 / DRAG_FRAMES as f32)));
            self.frames(1);
        }
        self.mouse_button(to, false);
    }

    /// Turns the mouse wheel over `at`: positive `points` scroll up.
    pub fn scroll(&mut self, at: Pos2, points: f32) {
        self.mouse_move(at);
        self.events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, points),
            phase: TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        // Egui spreads wheel steps over a few frames.
        self.advance(0.5);
    }

    /// Drags one finger from `from` to `to`.
    pub fn touch_drag(&mut self, from: Pos2, to: Pos2) {
        self.touch_event(0, TouchPhase::Start, from);
        for i in 1..=DRAG_FRAMES {
            self.touch_event(0, TouchPhase::Move, from.lerp(to, i as f32 / DRAG_FRAMES as f32));
        }
        self.touch_event(0, TouchPhase::End, to);
    }

    /// A finger goes down at `from`, moves to `to`, and the system takes
    /// the touch away there, as for a system gesture: no release follows.
    pub fn touch_cancelled(&mut self, from: Pos2, to: Pos2) {
        self.touch_event(0, TouchPhase::Start, from);
        for i in 1..=DRAG_FRAMES {
            self.touch_event(0, TouchPhase::Move, from.lerp(to, i as f32 / DRAG_FRAMES as f32));
        }
        self.touch_event(0, TouchPhase::Cancel, to);
    }

    /// Two fingers around `centre`, their distance going from `from` to `to`
    /// points while their middle moves by `shift`.
    pub fn pinch(&mut self, centre: Pos2, from: f32, to: f32, shift: Vec2) {
        let fingers = |span: f32, middle: Pos2| [middle - Vec2::X * span / 2.0, middle + Vec2::X * span / 2.0];
        let [a, b] = fingers(from, centre);
        self.touch_event(0, TouchPhase::Start, a);
        self.touch_event(1, TouchPhase::Start, b);
        let mut last = [a, b];
        for i in 1..=DRAG_FRAMES {
            let t = i as f32 / DRAG_FRAMES as f32;
            let [a, b] = fingers(from + (to - from) * t, centre + shift * t);
            self.push_touch(0, TouchPhase::Move, a);
            self.push_touch(1, TouchPhase::Move, b);
            self.frames(1);
            last = [a, b];
        }
        self.touch_event(1, TouchPhase::End, last[1]);
        self.touch_event(0, TouchPhase::End, last[0]);
    }

    /// The graphics adapter of the last snapshot, such as `NVIDIA GeForce GTX 1650 (Vulkan)`.
    pub fn adapter(&self) -> Option<String> {
        self.gpu.as_ref().map(|(gpu, _)| {
            let info = gpu.adapter_info();
            format!("{} ({:?})", info.name, info.backend)
        })
    }

    /// Renders the current state, as the window would show it. This runs
    /// one more frame, the one it renders.
    ///
    /// Without a graphics adapter it still runs that frame before it
    /// returns [`SnapshotError::NoGpu`], so that what a test reads after a
    /// snapshot, such as the text list of a reference, is the same on a
    /// machine without a GPU: a held charge or a flight would otherwise
    /// stand one frame earlier there.
    pub fn snapshot(&mut self) -> Result<RgbaImage, SnapshotError> {
        if self.gpu.is_none() {
            match pollster::block_on(Gpu::headless()) {
                Ok(gpu) => {
                    let renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
                    self.gpu = Some((gpu, renderer));
                }
                Err(error) => {
                    self.frames(1);
                    return Err(SnapshotError::NoGpu(error));
                }
            }
        }
        // One picture per frame, as in a window, until every picture the
        // screen shows is rendered. A screen that asked for a new picture
        // every frame would never be done; the bound ends that.
        for _ in 0..MAX_PICTURE_FRAMES {
            let Some(job) = self.picture_job.take() else { break };
            let (gpu, renderer) = self.gpu.as_mut().expect("opened above");
            let texture = self.pictures.render(gpu, renderer, &job);
            self.recorder.picture_ready(&mut self.core, job, texture);
            self.frames(1);
        }
        let input = self.input();
        let size = self.pixel_size();
        let mut frame = self.recorder.frame(&mut self.core, input);
        self.picture_work(std::mem::take(&mut frame.pictures));
        let mut textures = std::mem::take(&mut self.textures);
        textures.append(std::mem::take(&mut frame.ui.textures_delta));
        let ui = UiFrame {
            primitives: std::mem::take(&mut frame.ui.primitives),
            textures_delta: textures,
            pixels_per_point: frame.ui.pixels_per_point,
        };
        let (gpu, renderer) = self.gpu.as_mut().expect("opened above");
        renderer.set_setting(frame.scene.setting);
        let image = renderer.render_frame_to_image(gpu, &frame.scene.scene(), frame.scene.view_rect, size, Some(ui))?;
        Ok(image)
    }

    fn target(&self, name: &str) -> Result<Pos2, ScriptError> {
        let control = self.control(name).ok_or_else(|| ScriptError::NoSuchControl(name.to_owned()))?;
        if !control.enabled {
            return Err(ScriptError::Disabled(name.to_owned()));
        }
        Ok(control.rect.center())
    }

    fn mouse_button(&mut self, at: Pos2, pressed: bool) {
        self.button_event(PointerButton::Primary, at, pressed);
    }

    fn button_event(&mut self, button: PointerButton, at: Pos2, pressed: bool) {
        self.events.push(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
        self.frames(1);
    }

    fn touch_event(&mut self, finger: u64, phase: TouchPhase, at: Pos2) {
        self.push_touch(finger, phase, at);
        self.frames(1);
    }

    /// A touch event, and for the first finger down the pointer events
    /// egui-winit and the window shell add, so that tests see what a phone
    /// browser causes.
    fn push_touch(&mut self, finger: u64, phase: TouchPhase, at: Pos2) {
        if phase == TouchPhase::Cancel {
            // The window shell ends the press that egui-winit leaves open.
            self.events.extend(crate::window::release_events(self.core.egui_ctx(), Some(at)));
        }
        self.events.push(Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(finger),
            phase,
            pos: at,
            force: None,
        });
        if self.pointer_touch.is_none_or(|first| first == finger) {
            match phase {
                TouchPhase::Start => {
                    self.pointer_touch = Some(finger);
                    self.events.push(Event::PointerMoved(at));
                    self.events.push(Event::PointerButton {
                        pos: at,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    });
                }
                TouchPhase::Move => self.events.push(Event::PointerMoved(at)),
                TouchPhase::End | TouchPhase::Cancel => {
                    self.pointer_touch = None;
                    if phase == TouchPhase::End {
                        self.events.push(Event::PointerButton {
                            pos: at,
                            button: PointerButton::Primary,
                            pressed: false,
                            modifiers: Modifiers::NONE,
                        });
                    }
                    self.events.push(Event::PointerGone);
                }
            }
        }
    }

    fn input(&mut self) -> FrameInput {
        self.time += FRAME_TIME;
        let raw = egui::RawInput {
            time: Some(self.time),
            predicted_dt: FRAME_TIME as f32,
            events: std::mem::take(&mut self.events),
            focused: self.focused,
            safe_area_insets: self.safe_area.take(),
            ..Default::default()
        };
        FrameInput { raw, size: self.pixel_size(), scale: self.scale, dt: FRAME_TIME, touch: self.touch }
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            let input = self.input();
            self.run(input);
        }
    }

    fn run(&mut self, input: FrameInput) {
        let frame = self.recorder.frame(&mut self.core, input);
        self.scene = Some(frame.scene);
        self.repaint_after = frame.repaint_after;
        self.textures.append(frame.ui.textures_delta);
        self.picture_work(frame.pictures);
    }

    /// Keeps the picture to render for the next snapshot, and frees the
    /// textures no screen shows. Without a GPU no texture exists yet.
    fn picture_work(&mut self, work: PictureWork) {
        self.picture_job = work.job;
        if let Some((_, renderer)) = &mut self.gpu {
            self.pictures.free(renderer, &work.free);
        }
    }
}

impl Drop for Headless {
    fn drop(&mut self) {
        // Texture changes that were never rendered need no GPU to go.
        self.textures.clear();
    }
}
