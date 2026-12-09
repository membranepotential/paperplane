//! The window and its event loop: input to the stage, frames to the renderer.

use std::sync::Arc;

use glam::DVec2;
use paper_render::{Gpu, GpuError, Renderer, UiFrame, WindowSurface};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use crate::gesture::{Gestures, PointerId};
use crate::viewer::Viewer;

/// The result of connecting to the GPU. Connecting is asynchronous in the
/// browser, so it arrives as an event.
pub type Connected = Result<(Gpu, WindowSurface), GpuError>;

/// Pixels of a touchpad scroll that count as one wheel notch.
const PIXELS_PER_NOTCH: f64 = 40.0;

pub struct App {
    proxy: EventLoopProxy<Connected>,
    window: Option<Arc<Window>>,
    running: Option<Running>,
    viewer: Viewer,
    gestures: Gestures,
    /// Last mouse position in physical pixels; a click happens there.
    cursor: DVec2,
}

/// Everything that exists once the GPU is connected.
struct Running {
    gpu: Gpu,
    surface: WindowSurface,
    renderer: Renderer,
    egui: egui_winit::State,
    adapter: String,
}

impl App {
    pub fn new(proxy: EventLoopProxy<Connected>) -> Self {
        App {
            proxy,
            window: None,
            running: None,
            viewer: Viewer::default(),
            gestures: Gestures::default(),
            cursor: DVec2::ZERO,
        }
    }

    fn redraw(&mut self, window: &Window) {
        let Some(running) = &mut self.running else { return };
        // Follow the window's size here rather than on resize events: in the
        // browser the first resize arrives before the GPU is connected.
        let size = window.inner_size();
        if [size.width, size.height] != running.surface.size() {
            running.surface.resize(&running.gpu, [size.width, size.height]);
        }
        let ctx = running.egui.egui_ctx().clone();
        let input = running.egui.take_egui_input(window);
        let output = ctx.run_pass(input, |ctx| self.viewer.ui(ctx, &running.adapter));
        running.egui.handle_platform_output(window, output.platform_output);
        let ui = UiFrame {
            primitives: ctx.tessellate(output.shapes, output.pixels_per_point),
            textures_delta: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
        };

        let geometry = self.viewer.fixture.geometry();
        let overlay = self.viewer.overlay();
        let scene = self.viewer.scene(&geometry, &overlay);
        running.renderer.render_to_surface(&running.gpu, &mut running.surface, &scene, Some(ui));
        // Draw continuously: the panel shows the frame time.
        window.request_redraw();
    }

    fn pointer_moved(&mut self, id: PointerId, at: DVec2) {
        if let Some(change) = self.gestures.move_to(id, at) {
            self.viewer.move_camera(change);
        }
    }
}

impl ApplicationHandler<Connected> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes().with_title("paperplane");
        #[cfg(target_arch = "wasm32")]
        let attributes = {
            use winit::platform::web::WindowAttributesExtWebSys;
            attributes.with_append(true)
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
        let connecting = Gpu::with_window(window, event_loop.owned_display_handle(), [size.width, size.height]);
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
                let info = gpu.adapter_info();
                let adapter = format!("{} ({:?})", info.name, info.backend);
                let renderer = Renderer::new(&gpu, surface.format());
                let egui = egui_winit::State::new(
                    egui::Context::default(),
                    egui::ViewportId::ROOT,
                    window,
                    Some(window.scale_factor() as f32),
                    window.theme(),
                    None,
                );
                crate::style::apply(egui.egui_ctx());
                self.running = Some(Running { gpu, surface, renderer, egui, adapter });
                window.request_redraw();
            }
            Err(error) => {
                crate::report(&format!("cannot use the GPU: {error}"));
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone() else { return };
        // The panel gets the event first. Releases always reach the camera,
        // so a drag never gets stuck.
        let consumed = self.running.as_mut().is_some_and(|running| {
            let response = running.egui.on_window_event(&window, &event);
            if response.repaint {
                window.request_redraw();
            }
            response.consumed
        });
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            // The next redraw picks up the new size.
            WindowEvent::Resized(_) => window.request_redraw(),
            WindowEvent::RedrawRequested => self.redraw(&window),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = DVec2::new(position.x, position.y);
                if !consumed {
                    self.pointer_moved(PointerId::Mouse, self.cursor);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => match state {
                ElementState::Pressed if !consumed => self.gestures.press(PointerId::Mouse, self.cursor),
                ElementState::Pressed => {}
                ElementState::Released => self.gestures.release(PointerId::Mouse),
            },
            WindowEvent::MouseWheel { delta, .. } if !consumed => self.viewer.scroll(match delta {
                MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                MouseScrollDelta::PixelDelta(offset) => offset.y / PIXELS_PER_NOTCH,
            }),
            WindowEvent::Touch(touch) => {
                let id = PointerId::Touch(touch.id);
                let at = DVec2::new(touch.location.x, touch.location.y);
                match touch.phase {
                    TouchPhase::Started if !consumed => self.gestures.press(id, at),
                    TouchPhase::Moved if !consumed => self.pointer_moved(id, at),
                    TouchPhase::Ended | TouchPhase::Cancelled => self.gestures.release(id),
                    TouchPhase::Started | TouchPhase::Moved => {}
                }
            }
            _ => {}
        }
    }
}
