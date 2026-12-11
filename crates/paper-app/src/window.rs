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
//!
//! Its parts: `gpu` connects to the GPU and does what `graphics::faults`
//! decides, `events` says what winit's events mean for egui, and
//! `platform` holds what differs between the native program and the
//! browser.

use std::sync::Arc;

use paper_render::BackendChoice;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::{Window, WindowId};

use crate::core::{Core, FrameInput};
use crate::frames::{Cause, Frames};
use crate::graphics::faults::{self, Link, Reaction, Streak};
use crate::journal::event::{Event, GpuFault};
use crate::journal::{Opening, Recorder};
use crate::state::KeepWork;
use crate::ui::text;

mod events;
mod gpu;
mod platform;

pub(crate) use events::release_events;
use events::{Touches, changes_nothing, ends_every_press, event_name};
pub use gpu::{Connection, Drawing, GpuEvent};
use gpu::{Running, connect};
use platform::{coarse_pointer, hand_over_log, pixels_per_point, platform_storage, seed};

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
        // "Quit Paperplane": as when the window is closed. Only the native
        // menu offers it. The core quits only once it has kept the plane
        // in work, or once the player chose to quit without it; what is
        // left to keep here is nothing, or what could not be kept.
        if self.core.quits() {
            self.keep_now();
            event_loop.exit();
            return;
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
}

impl Shell {
    /// Keeps the plane in work now, and writes the journal out: the window
    /// closes, or the page hides and may never come back.
    fn keep_now(&mut self) {
        self.recorder.keep_now(&mut self.core);
        self.recorder.journal().flush();
    }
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
            // The close button quits as "Quit" in the menu does (D87). The
            // core keeps the plane in work first; if it cannot, it asks,
            // and the frame after this event shows the question.
            WindowEvent::CloseRequested => {
                self.recorder.close_window(&mut self.core);
                if self.core.quits() {
                    self.keep_now();
                    event_loop.exit();
                } else {
                    self.frames.ask(Cause::Event(event_name(&event)));
                    window.request_redraw();
                }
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
