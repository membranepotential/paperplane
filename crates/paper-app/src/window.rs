//! The window shell: winit events to the core, the core's frames to the
//! screen. The same code runs natively and in the browser; `web.rs` adds
//! what only the page has.
//!
//! Input reaches the core in points: egui-winit divides by the window's
//! scale factor, so a finger path turns the camera alike at any pixel ratio.
//! The shell draws only when something changes: on input, while egui
//! animates, and when the GPU connects.

use std::collections::VecDeque;
use std::sync::Arc;

use paper_render::{BackendChoice, Gpu, GpuError, Renderer, WindowSurface};
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::{Window, WindowId};

use crate::core::{Core, FrameInput};
use crate::graphics::Graphics;
use crate::pictures::PictureJob;

/// The result of connecting to the GPU. Connecting is asynchronous in the
/// browser, so it arrives as an event.
pub type Connected = Result<Connection, GpuError>;

/// A connected GPU, the window's surface, and what they draw with.
#[derive(Debug)]
pub struct Connection {
    gpu: Gpu,
    surface: WindowSurface,
    graphics: Graphics,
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
}

#[derive(Debug)]
pub struct Shell {
    proxy: EventLoopProxy<Connected>,
    options: WindowOptions,
    core: Core,
    window: Option<Arc<Window>>,
    running: Option<Running>,
    /// When egui asked for the next frame.
    next_frame: Option<Instant>,
    last_time: Option<f64>,
    /// Pictures the gallery asked for and that are not rendered yet.
    picture_jobs: VecDeque<PictureJob>,
    /// How long the last frames took to draw, for the browser's test
    /// interface.
    #[cfg(target_arch = "wasm32")]
    draw_times: crate::web::DrawTimes,
}

/// Everything that exists once the GPU is connected.
struct Running {
    gpu: Gpu,
    surface: WindowSurface,
    renderer: Renderer,
    egui: egui_winit::State,
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Running").field("gpu", &self.gpu).field("surface", &self.surface).finish_non_exhaustive()
    }
}

impl Shell {
    pub fn new(proxy: EventLoopProxy<Connected>, core: Core, options: WindowOptions) -> Self {
        Shell {
            proxy,
            options,
            core,
            window: None,
            running: None,
            next_frame: None,
            last_time: None,
            picture_jobs: VecDeque::new(),
            #[cfg(target_arch = "wasm32")]
            draw_times: crate::web::DrawTimes::default(),
        }
    }

    fn redraw(&mut self, window: &Window, event_loop: &ActiveEventLoop) {
        let Some(running) = &mut self.running else { return };
        #[cfg(target_arch = "wasm32")]
        let started = Instant::now();
        // Follow the window's size here rather than on resize events: in the
        // browser the first resize arrives before the GPU is connected.
        let size = window.inner_size();
        if [size.width, size.height] != running.surface.size() {
            running.surface.resize(&running.gpu, [size.width, size.height]);
        }
        let mut raw = running.egui.take_egui_input(window);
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
            size: running.surface.size(),
            scale: pixels_per_point(window),
            dt,
            touch: self.options.touch || coarse_pointer(),
        };
        let frame = self.core.frame(input);
        running.egui.handle_platform_output(window, frame.platform);
        running.renderer.set_setting(frame.scene.setting);
        // The interface moves into the renderer, which applies its textures.
        running.renderer.render_to_surface(
            &running.gpu,
            &mut running.surface,
            &frame.scene.scene(),
            frame.scene.view_rect,
            Some(frame.ui),
        );
        let after = frame.repaint_after;
        self.picture_jobs.extend(frame.picture_jobs);
        let pictured = picture(&mut self.core, running, &mut self.picture_jobs);
        #[cfg(target_arch = "wasm32")]
        {
            self.draw_times.add(started.elapsed());
            crate::web::publish(&self.core, &self.draw_times);
        }

        if after.is_zero() || pictured {
            window.request_redraw();
            self.next_frame = None;
        } else {
            self.next_frame = Instant::now().checked_add(after);
        }
        self.schedule(event_loop);
    }

    fn schedule(&self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(match self.next_frame {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }
}

impl ApplicationHandler<Connected> for Shell {
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            self.next_frame = None;
            if let Some(window) = &self.window {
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

        let size = window.inner_size();
        let connecting = Gpu::with_window(
            window,
            event_loop.owned_display_handle(),
            [size.width, size.height],
            self.options.backend,
        );
        let proxy = self.proxy.clone();
        let connection = |(gpu, surface): (Gpu, WindowSurface)| {
            let graphics = Graphics::from_info(&gpu.adapter_info());
            Connection { gpu, surface, graphics }
        };
        // The event loop is gone only when the program ends, so a failed
        // send has nobody left to tell.
        #[cfg(not(target_arch = "wasm32"))]
        let _ = proxy.send_event(pollster::block_on(connecting).map(connection));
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
            let _ = proxy.send_event(connected);
        });
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, connected: Connected) {
        let Some(window) = &self.window else { return };
        match connected {
            Ok(Connection { gpu, surface, graphics }) => {
                self.core.set_graphics(graphics);
                let renderer = Renderer::new(&gpu, surface.format());
                let egui = egui_winit::State::new(
                    self.core.egui_ctx().clone(),
                    egui::ViewportId::ROOT,
                    window,
                    Some(window.scale_factor() as f32),
                    window.theme(),
                    None,
                );
                self.running = Some(Running { gpu, surface, renderer, egui });
                window.request_redraw();
            }
            Err(error) => {
                crate::report_fatal(&crate::ui::text::no_graphics(&error.to_string()));
                event_loop.exit();
            }
        }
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
        if let Some(running) = &mut self.running {
            // Neither a lost focus nor a cancelled touch is followed by a
            // release. Without one the camera would keep turning with the
            // next pointer move.
            let ended = match &event {
                WindowEvent::Focused(false) => Some(None),
                WindowEvent::Touch(touch) if touch.phase == TouchPhase::Cancelled => {
                    // Winit counts positions in the pixels of its own scale
                    // factor, and egui-winit divides by the same.
                    let scale = egui_winit::pixels_per_point(self.core.egui_ctx(), &window);
                    let at = touch.location.to_logical::<f32>(f64::from(scale));
                    Some(Some(egui::pos2(at.x, at.y)))
                }
                _ => None,
            };
            if let Some(at) = ended {
                running.egui.egui_input_mut().events.extend(release_events(self.core.egui_ctx(), at));
            }
            if running.egui.on_window_event(&window, &event).repaint {
                window.request_redraw();
            }
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => window.request_redraw(),
            _ => {}
        }
    }
}

/// The events that end a press whose release will never arrive: the
/// button goes up and the pointer leaves. `at` is where the press ended, if
/// the platform says; otherwise the button goes up where egui last saw the
/// pointer, if egui holds it down.
pub(crate) fn release_events(ctx: &egui::Context, at: Option<egui::Pos2>) -> Vec<egui::Event> {
    let held_at = ctx.input(|input| {
        let pointer = &input.pointer;
        // Once the pointer is gone, egui still knows where the press began.
        pointer.latest_pos().or(pointer.press_origin()).filter(|_| pointer.primary_down())
    });
    let release = at.or(held_at).map(|pos| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    release.into_iter().chain([egui::Event::PointerGone]).collect()
}

/// Renders one picture the gallery asked for, so that a row of pictures
/// never holds up a frame for long. True if the gallery has something new
/// to show. The browser cannot read a rendered picture back, so there every
/// job fails and the gallery shows the planes without pictures.
fn picture(core: &mut Core, running: &mut Running, jobs: &mut VecDeque<PictureJob>) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(job) = jobs.pop_front() else { return false };
        match job.render(&running.gpu, &mut running.renderer) {
            Ok(image) => core.picture_ready(job.origin, &image),
            Err(error) => {
                crate::report(&format!("cannot render the picture of {}: {error}", job.origin.id()));
                core.picture_failed(job.origin);
            }
        }
        true
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = running;
        let any = !jobs.is_empty();
        jobs.drain(..).for_each(|job| core.picture_failed(job.origin));
        any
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

    use super::release_events;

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
}
