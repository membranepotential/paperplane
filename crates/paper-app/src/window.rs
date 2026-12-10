//! The window shell: winit events to the core, the core's frames to the
//! screen. The same code runs natively and in the browser; `web.rs` adds
//! what only the page has.
//!
//! Input reaches the core in points: egui-winit divides by the window's
//! scale factor, so a finger path turns the camera alike at any pixel ratio.
//! The shell draws only when something changes: on input, while egui
//! animates, and when the GPU connects. `frames` records who asked for each
//! frame.
//!
//! When the GPU does not draw a frame, `graphics::faults` says what to do,
//! and the window does it: draw again, draw with less, tell the player, or
//! connect to the GPU anew by the path of the start. The core, and with it
//! the player's plane, stays. Where the window stands with the GPU is one
//! value, `faults::Link`: only a connected window has a GPU to draw on.
//!
//! No press outlives the window's focus: when no release can follow, the
//! shell ends every press itself ([`ends_every_press`]).
//!
//! The window hands the core the platform's storage once it is open
//! ([`platform_storage`]), and has the plane in work written whenever the
//! program may end without another frame: the window closes, the page
//! hides or is left (D52). Natively a plane file dropped onto the window
//! opens.

use std::sync::Arc;

use paper_render::{BackendChoice, Gpu, GpuError, Quality, RenderError, Renderer, WindowSurface};
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy, OwnedDisplayHandle};
use winit::window::{Window, WindowId};

use crate::core::{Core, FrameInput};
use crate::frames::{Cause, Frames};
use crate::graphics::Graphics;
use crate::graphics::faults::{self, Link, Reaction, Streak};
use crate::journal::event::{Event, GpuFault};
use crate::journal::{Opening, Recorder};
use crate::pictures::PictureTextures;
use crate::state::KeepWork;
use crate::storage::text::Place;
use crate::storage::{Files, Store};
use crate::ui::text;

/// What reaches the event loop about the GPU from outside a frame.
#[derive(Debug)]
pub enum GpuEvent {
    /// Connecting has finished. It is asynchronous in the browser.
    Connected(Box<Result<Connection, GpuError>>),
    /// The browser took the WebGL context away. It comes as soon as the
    /// page hears of it, before the context can come back.
    #[cfg(target_arch = "wasm32")]
    ContextLost,
    /// The browser gave the WebGL context back.
    #[cfg(target_arch = "wasm32")]
    ContextRestored,
    /// The test interface's `loseDevice()`: destroy the device, outside a
    /// frame, as a driver reset does.
    #[cfg(target_arch = "wasm32")]
    LoseDevice,
}

/// A connected GPU, the window's surface, and what they draw with.
#[derive(Debug)]
pub struct Connection {
    gpu: Gpu,
    surface: WindowSurface,
    graphics: Graphics,
}

/// What the window draws with on a connected GPU besides its surface. It
/// is built anew with each connection, by [`Drawing::new`]; the test of a
/// lost device (`tests/gpu_faults.rs`) builds it the same way.
pub struct Drawing {
    pub renderer: Renderer,
    /// The textures of the gallery's pictures.
    pub pictures: PictureTextures,
}

impl std::fmt::Debug for Drawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Drawing").field("pictures", &self.pictures).finish_non_exhaustive()
    }
}

impl Drawing {
    /// The renderer on `gpu` for a target of `format`, at the quality the
    /// adapter deserves (`Graphics::quality`), and with less if the GPU ran
    /// out of memory before (`Core::lightened`). The core learns of the GPU
    /// through `recorder`; `replacing` says that it drew with an earlier
    /// one, whose textures are gone.
    pub fn new(
        recorder: &mut Recorder,
        core: &mut Core,
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        graphics: Graphics,
        replacing: bool,
    ) -> Drawing {
        let mut renderer = Renderer::new(gpu, format);
        renderer.set_quality(gpu, graphics.quality());
        if core.lightened() {
            lighten(gpu, &mut renderer);
        }
        recorder.set_graphics(core, graphics);
        if replacing {
            recorder.gpu_replaced(core);
        }
        Drawing { renderer, pictures: PictureTextures::default() }
    }
}

/// How the window starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowOptions {
    /// Inner size in points.
    pub size: [f64; 2],
    pub backend: BackendChoice,
    /// Use the sizes for touch screens from the start. Without it they
    /// come with the first touch, or in the browser with a coarse pointer.
    pub touch: bool,
    /// Print for each frame who asked for it, on the terminal. The browser
    /// ignores it: there the test interface has the same lines.
    pub frame_causes: bool,
    /// Whether the plane in work opens as it was kept and is kept from now
    /// on (D52). Not after a start that named a step or a plane.
    pub keep_work: KeepWork,
}

pub struct Shell {
    proxy: EventLoopProxy<GpuEvent>,
    options: WindowOptions,
    core: Core,
    /// Every call into the core goes through it: the session journal.
    recorder: Recorder,
    window: Option<Arc<Window>>,
    /// Egui-winit's view of the window, from the first connection on. It
    /// stays when the GPU is replaced.
    egui: Option<egui_winit::State>,
    /// Where the window stands with the GPU, and what it draws with while
    /// it is connected.
    link: Link<Running>,
    /// What the frames before left behind for `graphics::faults`.
    streak: Streak,
    /// The touches that are down, to end them with the window's focus.
    touches: Touches,
    /// When egui asked for the next frame.
    next_frame: Option<Instant>,
    last_time: Option<f64>,
    /// Who asked for the last frames.
    frames: Frames,
    /// How long the last frames took to draw, for the browser's test
    /// interface.
    #[cfg(target_arch = "wasm32")]
    draw_times: crate::web::DrawTimes,
}

/// Everything on the GPU. It goes with the GPU when the device is lost.
struct Running {
    gpu: Gpu,
    surface: WindowSurface,
    drawing: Drawing,
}

impl std::fmt::Debug for Shell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shell")
            .field("core", &self.core)
            .field("link", &self.link)
            .field("streak", &self.streak)
            .field("frames", &self.frames)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Running").field("gpu", &self.gpu).field("surface", &self.surface).finish_non_exhaustive()
    }
}

impl Shell {
    /// The shell of `core`, which started as `opening` says. `recorder`
    /// journals the session.
    pub fn new(
        proxy: EventLoopProxy<GpuEvent>,
        mut recorder: Recorder,
        opening: &Opening,
        core: Core,
        options: WindowOptions,
    ) -> Self {
        recorder.open(opening, &core);
        Shell {
            proxy,
            options,
            core,
            recorder,
            window: None,
            egui: None,
            link: Link::default(),
            streak: Streak::default(),
            touches: Touches::default(),
            next_frame: None,
            last_time: None,
            frames: Frames::default(),
            #[cfg(target_arch = "wasm32")]
            draw_times: crate::web::DrawTimes::default(),
        }
    }

    fn redraw(&mut self, window: &Arc<Window>, event_loop: &ActiveEventLoop) {
        // A device known to be lost gets no frame: Firefox stops the page's
        // animation frames once one is drawn on a destroyed device. The
        // loss woke the window (`Gpu::on_lost`); it connects anew.
        if let Some(lost) = self.link.running().and_then(|running| running.gpu.lost()) {
            let (streak, reaction) = faults::react(self.streak, self.core.lightened(), &Err(lost.clone()));
            self.streak = streak;
            self.carry_out(reaction, Some(lost), window, event_loop);
            return;
        }
        let (Some(Running { gpu, surface, drawing }), Some(egui)) = (self.link.running(), &mut self.egui) else {
            return;
        };
        #[cfg(target_arch = "wasm32")]
        let started = Instant::now();
        // Follow the window's size here rather than on resize events: in the
        // browser the first resize arrives before the GPU is connected.
        let size = window.inner_size();
        if [size.width, size.height] != surface.size() {
            surface.resize(gpu, [size.width, size.height]);
        }
        let mut raw = egui.take_egui_input(window);
        #[cfg(target_arch = "wasm32")]
        {
            raw.safe_area_insets = Some(egui::SafeAreaInsets(crate::web::safe_area()));
        }
        let time = raw.time.unwrap_or(0.0);
        // After a pause this is the whole pause; the core cuts it down for
        // the screens, and egui's own animations get the same cut.
        let dt = self.last_time.map_or(0.0, |last| (time - last).max(0.0));
        self.last_time = Some(time);
        raw.predicted_dt = dt.min(crate::screen::MAX_DT) as f32;
        let input = FrameInput {
            raw,
            size: surface.size(),
            scale: pixels_per_point(window),
            dt,
            touch: self.options.touch || coarse_pointer(),
        };
        let frame = self.recorder.frame(&mut self.core, input);
        if frame.hand_over_log {
            hand_over_log(&self.core, self.recorder.journal());
        }
        // Egui knows which places in the program asked for this frame.
        self.frames.drawn(self.core.egui_ctx().repaint_causes().into_iter().map(Cause::from));
        // The browser has the same lines in its test interface.
        #[cfg(not(target_arch = "wasm32"))]
        if self.options.frame_causes
            && let Some(line) = self.frames.last_line()
        {
            eprintln!("frame {line}");
        }
        egui.handle_platform_output(window, frame.platform);
        drawing.renderer.set_setting(frame.scene.setting);
        // The interface moves into the renderer, which applies its textures.
        let drawn = drawing.renderer.render_to_surface(
            gpu,
            surface,
            &frame.scene.scene(),
            frame.scene.view_rect,
            Some(frame.ui),
        );
        let after = frame.repaint_after;
        let (streak, reaction) = faults::react(self.streak, self.core.lightened(), &drawn);
        self.streak = streak;
        drawing.pictures.free(&mut drawing.renderer, &frame.pictures.free);
        // One picture per frame, after the frame: the interface never waits
        // for a row of pictures, and the next frame shows the new one. Not
        // on a GPU that just failed; the slot asks again.
        let job = frame.pictures.job.filter(|_| drawn.is_ok());
        let pictured = job.is_some();
        let mut picture_reaction = (None, Reaction::Rest);
        if let Some(job) = job {
            let rendered = drawing.pictures.render(gpu, &mut drawing.renderer, &job);
            if let Err(error) = &rendered {
                let (streak, reaction) = faults::react_to_picture(self.streak, error);
                self.streak = streak;
                picture_reaction = (Some(error.clone()), reaction);
            }
            self.recorder.picture_ready(&mut self.core, job, rendered);
        }
        self.recorder.journal().frame_done();
        self.link.after_frame(&drawn);
        let retry = self.carry_out(reaction, drawn.err(), window, event_loop);
        let retry = self.carry_out(picture_reaction.1, picture_reaction.0, window, event_loop) || retry;
        // The rule is in `frames`: the next frame now, or a sleep.
        let then = self.frames.after_frame(after, pictured, retry);
        #[cfg(target_arch = "wasm32")]
        {
            self.draw_times.add(started.elapsed());
            crate::web::publish(&self.core, &self.draw_times, &self.frames, then);
        }
        if then.draw_now {
            window.request_redraw();
        }
        self.next_frame = then.wake_after.and_then(|after| Instant::now().checked_add(after));
        self.schedule(event_loop);
    }

    fn schedule(&self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(match self.next_frame {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }

    /// Does what `graphics::faults` decided about a frame. `error` is the
    /// renderer's, if it gave one. Returns whether the window draws again.
    fn carry_out(
        &mut self,
        reaction: Reaction,
        error: Option<RenderError>,
        window: &Arc<Window>,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        let message = || error.as_ref().map_or_else(String::new, ToString::to_string);
        let fault = match reaction {
            Reaction::Rest | Reaction::DrawAgain => None,
            Reaction::Report => error.as_ref().map(|_| GpuFault::Refused { message: message() }),
            Reaction::Lighten | Reaction::TellOutOfMemory => Some(GpuFault::OutOfMemory { message: message() }),
            Reaction::Reconnect => Some(GpuFault::Lost { message: message() }),
        };
        if let Some(fault) = fault {
            self.recorder.journal().emit(Event::Gpu { fault });
        }
        match reaction {
            Reaction::Rest | Reaction::DrawAgain => {}
            Reaction::Report => {
                if let Some(error) = error {
                    crate::report(&format!("the GPU refused a call, and the window draws on: {error}"));
                }
            }
            Reaction::Lighten => {
                if let Some(Running { gpu, drawing, .. }) = self.link.running() {
                    drawing.pictures.clear(&mut drawing.renderer);
                    lighten(gpu, &mut drawing.renderer);
                }
                self.recorder.lighten(&mut self.core);
            }
            Reaction::TellOutOfMemory => self.recorder.tell_out_of_memory(&mut self.core),
            Reaction::Reconnect => {
                // Everything on the GPU goes with it. Egui-winit and the
                // core stay; the core learns of the new GPU when it is there.
                // A frame and its picture may both say so: one loss.
                if self.link.lose() {
                    self.reconnect_or_give_up(window, event_loop);
                }
            }
        }
        reaction.draws_again()
    }

    /// After the GPU went: connects anew by the path of the start, or tells
    /// the player that the window gave up, as `self.link` says.
    fn reconnect_or_give_up(&self, window: &Arc<Window>, event_loop: &ActiveEventLoop) {
        match self.link {
            Link::Connecting(_) => {
                #[cfg(target_arch = "wasm32")]
                crate::web::set_status(Some(text::RECONNECTING));
                connect(self.proxy.clone(), window.clone(), event_loop.owned_display_handle(), self.options.backend);
            }
            Link::GaveUp => {
                self.recorder.journal().emit(Event::Gpu { fault: GpuFault::GaveUp });
                crate::report_fatal(text::graphics_gone());
                event_loop.exit();
            }
            Link::Connected(..) | Link::Waiting(_) => {}
        }
    }

    /// A connection the window asked for has arrived: builds what it draws
    /// with, and draws.
    fn connected(&mut self, connection: Connection, window: &Arc<Window>) {
        let Connection { gpu, surface, graphics } = connection;
        // Made for a WebGL context that is lost again, or too late.
        if !matches!(self.link, Link::Connecting(_)) {
            return;
        }
        let replacing = self.egui.is_some();
        let drawing = Drawing::new(&mut self.recorder, &mut self.core, &gpu, surface.format(), graphics, replacing);
        if !replacing {
            self.egui = Some(new_egui_state(self.core.egui_ctx(), window));
        }
        // A loss while the window sleeps wakes it: the frame it asks for
        // finds the device lost, and the window connects anew.
        let wake = Arc::clone(window);
        gpu.on_lost(move || wake.request_redraw());
        if self.link.connected(Running { gpu, surface, drawing }).is_err() {
            return;
        }
        self.streak = self.streak.connected();
        #[cfg(target_arch = "wasm32")]
        crate::web::set_status(None);
        self.frames.ask(Cause::Connected);
        window.request_redraw();
    }
}

impl Shell {
    /// Keeps the plane in work now, and writes the journal out: the window
    /// closes, or the page hides and may never come back.
    fn keep_now(&mut self) {
        self.recorder.keep_now(&mut self.core);
        self.recorder.journal().flush();
    }
}

/// The player asked in the panel "Session log" for the log of `core`, which
/// `journal` writes: natively its folder opens in the file manager, in the
/// browser it downloads.
fn hand_over_log(core: &Core, journal: &crate::journal::Journal) {
    let handed = match core.session_log() {
        crate::journal::SessionLog::Off => Ok(()),
        #[cfg(not(target_arch = "wasm32"))]
        crate::journal::SessionLog::Folder { folder } => {
            journal.flush();
            crate::storage::folder::SharedFolder::at(folder.into()).show()
        }
        #[cfg(target_arch = "wasm32")]
        crate::journal::SessionLog::Browser => crate::journal::browser::download(journal),
        // A log of the other platform never reaches this one.
        #[allow(unreachable_patterns)]
        _ => Ok(()),
    };
    if let Err(error) = handed {
        crate::report(&format!("cannot hand over the session log: {error}"));
    }
}

/// Draws with less: the GPU is short of memory.
fn lighten(gpu: &Gpu, renderer: &mut Renderer) {
    renderer.set_quality(gpu, Quality::Low);
    renderer.set_max_pixels_per_point(1.0);
}

/// Connects to the GPU for `window` and sends the result to the event
/// loop: at the start, after a lost device, and in the browser when a lost
/// WebGL context comes back.
pub(crate) fn connect(
    proxy: EventLoopProxy<GpuEvent>,
    window: Arc<Window>,
    display: OwnedDisplayHandle,
    backend: BackendChoice,
) {
    let size = window.inner_size();
    let connecting = Gpu::with_window(window, display, [size.width, size.height], backend);
    let connection = |(gpu, surface): (Gpu, WindowSurface)| {
        let graphics = Graphics::from_info(&gpu.adapter_info());
        Connection { gpu, surface, graphics }
    };
    // The event loop is gone only when the program ends, so a failed
    // send has nobody left to tell.
    #[cfg(not(target_arch = "wasm32"))]
    let _ = proxy.send_event(GpuEvent::Connected(Box::new(pollster::block_on(connecting).map(connection))));
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        let connected = match connecting.await.map(connection) {
            // WebGPU in Chromium tells wgpu no adapter name.
            Ok(mut connection) if connection.graphics.adapter.is_empty() => {
                let name = crate::web::webgpu_adapter_name().await;
                connection.graphics = connection.graphics.with_name(&name);
                Ok(connection)
            }
            other => other,
        };
        let _ = proxy.send_event(GpuEvent::Connected(Box::new(connected)));
    });
}

impl ApplicationHandler<GpuEvent> for Shell {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        #[cfg(target_arch = "wasm32")]
        crate::web::count_wake();
        if let StartCause::ResumeTimeReached { .. } = cause {
            // The time has passed: leaving `WaitUntil` set to it would wake
            // the browser's event loop again at once, and again, until the
            // frame comes (winit's web runner schedules a time in the past
            // with a delay of 0).
            self.next_frame = None;
            self.schedule(event_loop);
            if let Some(window) = &self.window {
                self.frames.ask(Cause::Timer);
                window.request_redraw();
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes().with_title(crate::ui::text::APP_NAME);
        #[cfg(not(target_arch = "wasm32"))]
        let attributes = {
            let [width, height] = self.options.size;
            attributes.with_inner_size(winit::dpi::LogicalSize::new(width, height))
        };
        // In the browser the page's CSS sizes the canvas: an inner size would
        // become an inline style that stops it from filling the window.
        #[cfg(target_arch = "wasm32")]
        let attributes = {
            use winit::platform::web::WindowAttributesExtWebSys;
            let canvas = crate::web::canvas();
            let append = canvas.is_none();
            attributes.with_canvas(canvas).with_append(append)
        };
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                crate::report(&format!("cannot open a window: {error}"));
                event_loop.exit();
                return;
            }
        };
        self.window = Some(window.clone());
        let (store, files, place) = platform_storage(&window);
        self.recorder.attach_storage(&mut self.core, store, files, place, seed(), self.options.keep_work);
        // WebGL loses its context with a driver reset, and gets it back.
        // Both reach the window as events, the loss before the context can
        // come back (winit hands an event sent from the page's own code
        // over in a microtask).
        #[cfg(target_arch = "wasm32")]
        {
            let send = |event: fn() -> GpuEvent| {
                let proxy = self.proxy.clone();
                // The event loop is gone only when the page is.
                move || {
                    let _ = proxy.send_event(event());
                }
            };
            crate::web::watch_webgl_context(
                &window,
                send(|| GpuEvent::ContextLost),
                send(|| GpuEvent::ContextRestored),
            );
            crate::web::offer_lose_device(send(|| GpuEvent::LoseDevice));
            crate::web::offer_session_log(self.recorder.journal().clone());
        }
        connect(self.proxy.clone(), window, event_loop.owned_display_handle(), self.options.backend);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: GpuEvent) {
        let Some(window) = self.window.clone() else { return };
        match event {
            GpuEvent::Connected(connected) => match *connected {
                Ok(connection) => self.connected(connection, &window),
                Err(error) => {
                    let failed = self.link.failed();
                    if failed.is_some() {
                        self.recorder.journal().emit(Event::Gpu { fault: GpuFault::GaveUp });
                    }
                    match failed {
                        Some(reconnects) if reconnects.after_a_loss() => {
                            crate::report(&error.to_string());
                            crate::report_fatal(text::graphics_gone());
                            event_loop.exit();
                        }
                        Some(_) => {
                            crate::report_fatal(&text::no_graphics(&error.to_string()));
                            event_loop.exit();
                        }
                        // A connection the window no longer waits for.
                        None => {}
                    }
                }
            },
            // Everything on the GPU goes at once: WebGL ignores deletes
            // while the context is lost, and warns of each one after it is
            // back. Nothing is drawn until then.
            #[cfg(target_arch = "wasm32")]
            GpuEvent::ContextLost => {
                self.link.context_lost();
                crate::web::set_status(Some(text::RECONNECTING));
            }
            #[cfg(target_arch = "wasm32")]
            GpuEvent::ContextRestored => {
                self.link.context_restored();
                self.reconnect_or_give_up(&window, event_loop);
            }
            #[cfg(target_arch = "wasm32")]
            GpuEvent::LoseDevice => {
                if let Some(running) = self.link.running() {
                    running.gpu.destroy();
                }
            }
        }
    }

    /// The browser keeps the page for its back button: it may never come
    /// back.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.keep_now();
    }

    /// The page is left, or the window closed: the session log says that
    /// the program closed in order.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.keep_now();
        self.recorder.end();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone() else { return };
        // A frame is not input. Egui-winit answers every window event it
        // does not know with "repaint", also this one; passing it on would
        // make each frame ask for the next, and the window would never
        // sleep.
        if matches!(event, WindowEvent::RedrawRequested) {
            self.redraw(&window, event_loop);
            return;
        }
        if let Some(egui) = &mut self.egui {
            self.touches.follow(&event);
            // No release follows these. Without one the camera would keep
            // turning with the next pointer move, and a press held behind
            // a panel would hold back all input behind it.
            if ends_every_press(&event) {
                let at = match &event {
                    WindowEvent::Touch(touch) => {
                        // Winit counts positions in the pixels of its own
                        // scale factor, and egui-winit divides by the same.
                        let scale = egui_winit::pixels_per_point(self.core.egui_ctx(), &window);
                        let at = touch.location.to_logical::<f32>(f64::from(scale));
                        Some(egui::pos2(at.x, at.y))
                    }
                    _ => None,
                };
                egui.egui_input_mut().events.extend(release_events(self.core.egui_ctx(), at));
                // Egui-winit forgets a touch only when it is cancelled; it
                // would keep the others, and with the first one the pointer
                // that a touch moves.
                for cancel in self.touches.cancel_all() {
                    let _ = egui.on_window_event(&window, &cancel);
                }
            }
            // Egui-winit gets every event, so that it keeps what it knows
            // of the window. It answers most of them with "repaint".
            if egui.on_window_event(&window, &event).repaint && !changes_nothing(&event) {
                self.frames.ask(Cause::Event(event_name(&event)));
                window.request_redraw();
            }
        }
        match event {
            WindowEvent::CloseRequested => {
                self.keep_now();
                event_loop.exit();
            }
            // A hidden page may be ended without another frame, as a phone
            // does with a tab in the background.
            WindowEvent::Occluded(true) => self.keep_now(),
            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::DroppedFile(path) => {
                let file_name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                let text = crate::storage::folder::read_file(&path);
                self.recorder.open_file(&mut self.core, crate::storage::Picked { file_name, text });
                self.frames.ask(Cause::Event(event_name(&WindowEvent::DroppedFile(path))));
                window.request_redraw();
            }
            // Also before the GPU is connected, when egui-winit is not there yet.
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.frames.ask(Cause::Event(event_name(&event)));
                window.request_redraw();
            }
            _ => {}
        }
    }
}

/// The platform's store and plane files: the data folder and the folder of
/// plane files natively, `localStorage`, the download and the file picker
/// in the browser. A system without a data folder gets a store that says
/// so whenever it is used.
#[cfg(not(target_arch = "wasm32"))]
fn platform_storage(_window: &Arc<Window>) -> (Box<dyn Store>, Box<dyn Files>, Place) {
    use crate::storage::MemoryStore;
    use crate::storage::folder::{FolderStore, SharedFolder};
    let (store, place): (Box<dyn Store>, Place) = match FolderStore::platform() {
        Ok(store) => {
            let place = Place::Folder(store.root().display().to_string());
            (Box::new(store), place)
        }
        Err(_) => (Box::new(MemoryStore::unavailable()), Place::default()),
    };
    // Without a documents folder, the folder of plane files is where the
    // program was started.
    let shared = SharedFolder::platform().unwrap_or_else(|| SharedFolder::at("Paperplane".into()));
    (store, Box::new(shared), place)
}

/// In the browser a picked file is read after the frame that opened the
/// picker; reading it wakes the window.
#[cfg(target_arch = "wasm32")]
fn platform_storage(window: &Arc<Window>) -> (Box<dyn Store>, Box<dyn Files>, Place) {
    use crate::storage::browser::{BrowserFiles, BrowserStore};
    let wake = Arc::clone(window);
    let files = BrowserFiles::new(move || wake.request_redraw());
    (Box::new(BrowserStore::platform()), Box::new(files), Place::Browser)
}

/// A seed for the ids of new saved planes (D51), from the system's random
/// numbers, so that two programs on one store, such as two tabs of one
/// browser, draw ids of their own. Natively std's hash keys come from the
/// system's random source.
#[cfg(not(target_arch = "wasm32"))]
fn seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::hash::RandomState::new().build_hasher().finish()
}

/// A seed for the ids of new saved planes (D51), from the browser's random
/// numbers (`crypto.getRandomValues`). Std's own random source on this
/// target gives the same numbers in every page. A browser without `crypto`
/// gets the time and `Math.random` instead.
#[cfg(target_arch = "wasm32")]
fn seed() -> u64 {
    let mut bytes = [0_u8; 8];
    let crypto = web_sys::window().and_then(|window| window.crypto().ok());
    if crypto.is_some_and(|crypto| crypto.get_random_values_with_u8_array(&mut bytes).is_ok()) {
        return u64::from_le_bytes(bytes);
    }
    let time = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    (time as u64) ^ ((js_sys::Math::random() * 2f64.powi(53)) as u64).rotate_left(32)
}

/// Egui-winit's state for `window`, made at the first connection.
fn new_egui_state(ctx: &egui::Context, window: &Window) -> egui_winit::State {
    let mut egui = egui_winit::State::new(
        ctx.clone(),
        egui::ViewportId::ROOT,
        window,
        Some(window.scale_factor() as f32),
        window.theme(),
        None,
    );
    // Egui-winit starts without the focus and waits for winit to say
    // otherwise. Winit said so while the GPU was still connecting, when
    // there was nobody to hear it: the browser focuses the canvas as it
    // creates it. Without this the program took itself for unfocused until
    // the player left the page and came back, and a throw by aim and hold
    // was called off one frame after the press.
    if window.has_focus() {
        let _ = egui.on_window_event(window, &WindowEvent::Focused(true));
    }
    egui
}

/// True for the window events egui-winit answers with "repaint" although
/// nothing the program draws can differ after them:
///
/// - `CursorEntered` says only that the pointer is over the window; where,
///   says the `CursorMoved` that follows, and that one asks for a frame.
/// - `TouchpadPressure` is how hard a finger presses a trackpad. Neither
///   egui-winit nor the program reads it, and a trackpad sends it in a
///   stream.
/// - `Occluded(true)` says the window is hidden: nobody sees a frame, and
///   the surface gives none. `Occluded(false)` asks for one.
/// - `CloseRequested` and `Destroyed` end the program.
///
/// Egui-winit itself asks for no frame after `Moved`, `AxisMotion`,
/// `ActivationTokenDone` and the pan, rotation and double-tap gestures.
fn changes_nothing(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::CursorEntered { .. }
            | WindowEvent::TouchpadPressure { .. }
            | WindowEvent::Occluded(true)
            | WindowEvent::CloseRequested
            | WindowEvent::Destroyed
    )
}

/// Winit's name for a window event, for the record of who asked for a frame.
fn event_name(event: &WindowEvent) -> &'static str {
    match event {
        WindowEvent::ActivationTokenDone { .. } => "ActivationTokenDone",
        WindowEvent::Resized(_) => "Resized",
        WindowEvent::Moved(_) => "Moved",
        WindowEvent::CloseRequested => "CloseRequested",
        WindowEvent::Destroyed => "Destroyed",
        WindowEvent::DroppedFile(_) => "DroppedFile",
        WindowEvent::HoveredFile(_) => "HoveredFile",
        WindowEvent::HoveredFileCancelled => "HoveredFileCancelled",
        WindowEvent::Focused(_) => "Focused",
        WindowEvent::KeyboardInput { .. } => "KeyboardInput",
        WindowEvent::ModifiersChanged(_) => "ModifiersChanged",
        WindowEvent::Ime(_) => "Ime",
        WindowEvent::CursorMoved { .. } => "CursorMoved",
        WindowEvent::CursorEntered { .. } => "CursorEntered",
        WindowEvent::CursorLeft { .. } => "CursorLeft",
        WindowEvent::MouseWheel { .. } => "MouseWheel",
        WindowEvent::MouseInput { .. } => "MouseInput",
        WindowEvent::PinchGesture { .. } => "PinchGesture",
        WindowEvent::PanGesture { .. } => "PanGesture",
        WindowEvent::DoubleTapGesture { .. } => "DoubleTapGesture",
        WindowEvent::RotationGesture { .. } => "RotationGesture",
        WindowEvent::TouchpadPressure { .. } => "TouchpadPressure",
        WindowEvent::AxisMotion { .. } => "AxisMotion",
        WindowEvent::Touch(_) => "Touch",
        WindowEvent::ScaleFactorChanged { .. } => "ScaleFactorChanged",
        WindowEvent::ThemeChanged(_) => "ThemeChanged",
        WindowEvent::Occluded(_) => "Occluded",
        WindowEvent::RedrawRequested => "RedrawRequested",
    }
}

/// No press outlives the window's focus. These window events end every
/// press, of each mouse button and each finger, because no release
/// follows them:
///
/// - The window loses the focus (in the browser: `blur`). The button goes
///   up in another window.
/// - The window is hidden (in the browser: the page is, `visibilitychange`).
/// - A touch is cancelled (`pointercancel`): the system took the touches,
///   for a gesture of its own.
/// - In the browser, the pointer leaves the canvas. The canvas keeps a
///   mouse press while the pointer is outside it (pointer capture), so a
///   pointer that leaves with a button down is a pen, or the page lost the
///   capture. Natively the window keeps the press, and a drag goes on
///   outside the window until the button goes up.
fn ends_every_press(event: &WindowEvent) -> bool {
    match event {
        WindowEvent::Focused(false) | WindowEvent::Occluded(true) => true,
        WindowEvent::Touch(touch) => touch.phase == TouchPhase::Cancelled,
        WindowEvent::CursorLeft { .. } => cfg!(target_arch = "wasm32"),
        _ => false,
    }
}

/// Every mouse button egui knows.
const BUTTONS: [egui::PointerButton; 5] = [
    egui::PointerButton::Primary,
    egui::PointerButton::Secondary,
    egui::PointerButton::Middle,
    egui::PointerButton::Extra1,
    egui::PointerButton::Extra2,
];

/// The events that end every press whose release will never arrive (see
/// [`ends_every_press`]): each button egui holds down goes up, and the
/// pointer leaves. `at` is where a cancelled touch ended; its press goes
/// up there, also when egui has not seen it yet, since the touch came in
/// the same frame. Otherwise the buttons go up where egui last saw the
/// pointer.
pub(crate) fn release_events(ctx: &egui::Context, at: Option<egui::Pos2>) -> Vec<egui::Event> {
    let (held, last) = ctx.input(|input| {
        let pointer = &input.pointer;
        let held: Vec<_> = BUTTONS.into_iter().filter(|&button| pointer.button_down(button)).collect();
        // Once the pointer is gone, egui still knows where the press began.
        (held, pointer.latest_pos().or(pointer.press_origin()))
    });
    // A touch presses the pointer's primary button.
    let touch = at.map(|_| egui::PointerButton::Primary);
    let up = BUTTONS.into_iter().filter(|button| touch == Some(*button) || held.contains(button));
    let releases = at.or(last).into_iter().flat_map(|pos| {
        up.clone().map(move |button| egui::Event::PointerButton {
            pos,
            button,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        })
    });
    releases.chain([egui::Event::PointerGone]).collect()
}

/// The touches that are down, as winit last reported each. Egui keeps a
/// record of its own, which it does not show; the shell keeps this one to
/// cancel them when every press ends ([`ends_every_press`]).
#[derive(Debug, Default)]
struct Touches(Vec<Touch>);

impl Touches {
    /// Follows a window event.
    fn follow(&mut self, event: &WindowEvent) {
        let WindowEvent::Touch(touch) = event else { return };
        let known = self.0.iter().position(|down| (down.device_id, down.id) == (touch.device_id, touch.id));
        match (touch.phase, known) {
            (TouchPhase::Started, None) => self.0.push(*touch),
            (TouchPhase::Started | TouchPhase::Moved, Some(at)) => self.0[at] = *touch,
            (TouchPhase::Ended | TouchPhase::Cancelled, Some(at)) => {
                self.0.remove(at);
            }
            (TouchPhase::Moved | TouchPhase::Ended | TouchPhase::Cancelled, None) => {}
        }
    }

    /// A cancel for each touch that is down, for egui-winit, which forgets
    /// the touch then. This record forgets them too.
    fn cancel_all(&mut self) -> Vec<WindowEvent> {
        self.0.drain(..).map(|touch| WindowEvent::Touch(Touch { phase: TouchPhase::Cancelled, ..touch })).collect()
    }
}

/// Physical pixels per point of the surface. Natively the window's scale
/// factor; in the browser the canvas's own ratio of pixels to CSS pixels,
/// which differs from `devicePixelRatio` where the browser keeps the canvas
/// at fewer pixels, as Chromium's phone emulation does.
fn pixels_per_point(window: &Window) -> f32 {
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::canvas_pixels_per_point().unwrap_or(window.scale_factor() as f32)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        window.scale_factor() as f32
    }
}

/// True if the main pointer is a finger. Natively the core switches to touch
/// sizes when the first touch arrives.
fn coarse_pointer() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::coarse_pointer()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
    use winit::dpi::{PhysicalPosition, PhysicalSize};
    use winit::event::{DeviceId, Touch, TouchPhase, WindowEvent};

    use super::{BUTTONS, Touches, changes_nothing, ends_every_press, event_name, release_events};

    /// A window event asks for a frame unless nothing drawn can differ
    /// after it. Input and everything about the surface always asks.
    #[test]
    fn only_window_events_that_change_nothing_ask_for_no_frame() {
        let device = DeviceId::dummy();
        let quiet = [
            WindowEvent::CursorEntered { device_id: device },
            WindowEvent::TouchpadPressure { device_id: device, pressure: 0.5, stage: 1 },
            WindowEvent::Occluded(true),
            WindowEvent::CloseRequested,
            WindowEvent::Destroyed,
        ];
        for event in &quiet {
            assert!(changes_nothing(event), "{}", event_name(event));
        }
        let asks = [
            WindowEvent::CursorMoved { device_id: device, position: PhysicalPosition::new(4.0, 5.0) },
            WindowEvent::CursorLeft { device_id: device },
            WindowEvent::Occluded(false),
            WindowEvent::Focused(true),
            WindowEvent::Focused(false),
            WindowEvent::Resized(PhysicalSize::new(640, 480)),
            WindowEvent::RedrawRequested,
        ];
        for event in &asks {
            assert!(!changes_nothing(event), "{}", event_name(event));
        }
        assert_eq!(event_name(&asks[0]), "CursorMoved");
    }

    fn pass(ctx: &egui::Context, events: Vec<Event>) {
        let mut output = ctx.run_pass(RawInput { events, ..Default::default() }, |_| {});
        // No renderer takes the font texture here.
        output.textures_delta.clear();
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn pressed_at(at: Pos2) -> egui::Context {
        let ctx = egui::Context::default();
        pass(&ctx, vec![Event::PointerMoved(at), button(at, true)]);
        assert!(ctx.input(|input| input.pointer.primary_down()));
        ctx
    }

    /// For a cancelled touch egui-winit sends that the pointer is gone, and
    /// no release. Egui then keeps the button down, and the next pointer
    /// move drags whatever was pressed.
    #[test]
    fn a_pointer_that_only_leaves_stays_pressed_in_egui() {
        let ctx = pressed_at(Pos2::new(40.0, 50.0));
        pass(&ctx, vec![Event::PointerGone]);
        assert!(ctx.input(|input| input.pointer.primary_down()), "the reason the shell adds a release");
    }

    #[test]
    fn the_shells_events_end_the_press() {
        let (from, to) = (Pos2::new(40.0, 50.0), Pos2::new(90.0, 60.0));
        // A cancelled touch says where it ended.
        let ctx = pressed_at(from);
        let events = release_events(&ctx, Some(to));
        assert_eq!(events, [button(to, false), Event::PointerGone]);
        pass(&ctx, events.into_iter().chain([Event::PointerGone]).collect());
        assert!(!ctx.input(|input| input.pointer.any_down()));

        // A lost focus does not: the button goes up where egui saw the pointer.
        let ctx = pressed_at(from);
        let events = release_events(&ctx, None);
        assert_eq!(events, [button(from, false), Event::PointerGone]);
        pass(&ctx, events);
        assert!(!ctx.input(|input| input.pointer.any_down()));

        // Also after the pointer has left.
        let ctx = pressed_at(from);
        pass(&ctx, vec![Event::PointerGone]);
        pass(&ctx, release_events(&ctx, None));
        assert!(!ctx.input(|input| input.pointer.any_down()));
    }

    #[test]
    fn nothing_is_released_that_was_not_pressed() {
        let ctx = egui::Context::default();
        pass(&ctx, vec![Event::PointerMoved(Pos2::new(40.0, 50.0))]);
        assert_eq!(release_events(&ctx, None), [Event::PointerGone]);
    }

    /// Review R5: only the primary button went up, and egui kept the right
    /// or middle one down for good. A press held behind a panel then held
    /// back the input behind it.
    #[test]
    fn every_button_egui_holds_goes_up() {
        let at = Pos2::new(40.0, 50.0);
        let press = |button| Event::PointerButton { pos: at, button, pressed: true, modifiers: Modifiers::NONE };
        for button in BUTTONS {
            let ctx = egui::Context::default();
            pass(&ctx, vec![Event::PointerMoved(at), press(button)]);
            assert!(ctx.input(|input| input.pointer.button_down(button)), "{button:?}");
            pass(&ctx, release_events(&ctx, None));
            assert!(!ctx.input(|input| input.pointer.any_down()), "{button:?} goes up");
        }
        let ctx = egui::Context::default();
        pass(&ctx, vec![Event::PointerMoved(at), press(PointerButton::Secondary), press(PointerButton::Middle)]);
        let events = release_events(&ctx, None);
        assert_eq!(events.len(), 3, "two releases and the pointer leaves: {events:?}");
        pass(&ctx, events);
        assert!(!ctx.input(|input| input.pointer.any_down()));
    }

    fn touch(id: u64, phase: TouchPhase, x: f64) -> WindowEvent {
        let location = PhysicalPosition::new(x, 10.0);
        WindowEvent::Touch(Touch { device_id: DeviceId::dummy(), phase, location, force: None, id })
    }

    /// The window events that end every press, as winit gives the ways a
    /// browser loses the pointer: `blur`, a hidden page, `pointercancel`,
    /// and a pointer that leaves the canvas.
    #[test]
    fn the_focus_a_hidden_window_or_a_cancelled_touch_ends_every_press() {
        let device = DeviceId::dummy();
        for event in [WindowEvent::Focused(false), WindowEvent::Occluded(true), touch(1, TouchPhase::Cancelled, 5.0)] {
            assert!(ends_every_press(&event), "{}", event_name(&event));
        }
        let pressing = [
            WindowEvent::Focused(true),
            WindowEvent::Occluded(false),
            touch(1, TouchPhase::Ended, 5.0),
            WindowEvent::CursorMoved { device_id: device, position: PhysicalPosition::new(4.0, 5.0) },
        ];
        for event in &pressing {
            assert!(!ends_every_press(event), "{}", event_name(event));
        }
        // Natively a drag goes on outside the window.
        let left = WindowEvent::CursorLeft { device_id: device };
        assert_eq!(ends_every_press(&left), cfg!(target_arch = "wasm32"));
    }

    /// Every touch that is down is cancelled, where winit last saw it;
    /// one that ended is not.
    #[test]
    fn the_touches_that_are_down_are_cancelled() {
        let mut touches = Touches::default();
        for event in [
            touch(1, TouchPhase::Started, 5.0),
            touch(2, TouchPhase::Started, 6.0),
            touch(3, TouchPhase::Started, 7.0),
            touch(1, TouchPhase::Moved, 8.0),
            touch(3, TouchPhase::Ended, 7.0),
            touch(4, TouchPhase::Moved, 9.0),
        ] {
            touches.follow(&event);
        }
        let cancelled: Vec<_> = touches
            .cancel_all()
            .into_iter()
            .map(|event| match event {
                WindowEvent::Touch(touch) => (touch.id, touch.phase, touch.location.x),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(cancelled, [(1, TouchPhase::Cancelled, 8.0), (2, TouchPhase::Cancelled, 6.0)]);
        assert!(touches.cancel_all().is_empty(), "cancelled once");
    }

    /// A cancelled touch releases its press even when egui has not seen
    /// the press yet, because both came in the same frame.
    #[test]
    fn a_cancelled_touch_ends_its_press_in_the_same_frame() {
        let ctx = egui::Context::default();
        let at = Pos2::new(40.0, 50.0);
        let mut events = vec![Event::PointerMoved(at), button(at, true)];
        events.extend(release_events(&ctx, Some(at)));
        pass(&ctx, events);
        assert!(!ctx.input(|input| input.pointer.any_down()));
    }
}
