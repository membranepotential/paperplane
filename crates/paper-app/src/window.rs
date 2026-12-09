//! The window shell: winit events to the core, the core's frames to the
//! screen. The same code runs natively and in the browser; `web.rs` adds
//! what only the page has.
//!
//! Input reaches the core in points: egui-winit divides by the window's
//! scale factor, so a finger path turns the camera alike at any pixel ratio.
//! The shell draws only when something changes: on input, while egui
//! animates, and when the GPU connects.

use std::sync::Arc;

use paper_render::{BackendChoice, Gpu, GpuError, Renderer, Scene, WindowSurface};
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::{Window, WindowId};

use crate::core::{Core, FrameInput};

/// The result of connecting to the GPU. Connecting is asynchronous in the
/// browser, so it arrives as an event.
pub type Connected = Result<(Gpu, WindowSurface), GpuError>;

/// How the window starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowOptions {
    /// Inner size in points.
    pub size: [f64; 2],
    pub backend: BackendChoice,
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
        Shell { proxy, options, core, window: None, running: None, next_frame: None, last_time: None }
    }

    fn redraw(&mut self, window: &Window, event_loop: &ActiveEventLoop) {
        let Some(running) = &mut self.running else { return };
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
        let dt = self.last_time.map_or(0.0, |last| (time - last).max(0.0));
        self.last_time = Some(time);
        raw.predicted_dt = dt as f32;
        let input = FrameInput {
            raw,
            size: running.surface.size(),
            scale: pixels_per_point(window),
            dt,
            touch: coarse_pointer(),
        };
        let frame = self.core.frame(input);
        running.egui.handle_platform_output(window, frame.platform);
        let scene = Scene { camera: frame.camera, plane: frame.plane, overlay: &frame.overlay };
        // The interface moves into the renderer, which applies its textures.
        running.renderer.render_to_surface(&running.gpu, &mut running.surface, &scene, frame.view_rect, Some(frame.ui));
        let after = frame.repaint_after;
        #[cfg(target_arch = "wasm32")]
        crate::web::publish(&self.core, &running.gpu);

        if after.is_zero() {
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
        // The event loop is gone only when the program ends, so a failed
        // send has nobody left to tell.
        #[cfg(not(target_arch = "wasm32"))]
        let _ = proxy.send_event(pollster::block_on(connecting));
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let _ = proxy.send_event(connecting.await);
        });
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, connected: Connected) {
        let Some(window) = &self.window else { return };
        match connected {
            Ok((gpu, surface)) => {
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
        if let Some(running) = &mut self.running {
            if matches!(event, WindowEvent::Focused(false)) {
                release_pointer(&mut running.egui, self.core.egui_ctx());
            }
            if running.egui.on_window_event(&window, &event).repaint {
                window.request_redraw();
            }
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => window.request_redraw(),
            WindowEvent::RedrawRequested => self.redraw(&window, event_loop),
            _ => {}
        }
    }
}

/// Ends a drag when the window loses focus: the release would never arrive,
/// and the camera would keep turning with the next mouse move.
fn release_pointer(egui: &mut egui_winit::State, ctx: &egui::Context) {
    let (down, at) = ctx.input(|input| (input.pointer.primary_down(), input.pointer.latest_pos()));
    let events = &mut egui.egui_input_mut().events;
    if let (true, Some(pos)) = (down, at) {
        events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
    }
    events.push(egui::Event::PointerGone);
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
