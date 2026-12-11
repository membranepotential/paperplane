//! The window and the GPU: connecting to it, what the window draws with
//! on it, and what the window does when a frame fails.

use std::sync::Arc;

use paper_render::{BackendChoice, Gpu, GpuError, Quality, RenderError, Renderer, WindowSurface};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy, OwnedDisplayHandle};
use winit::window::Window;

use super::Shell;
use super::events::new_egui_state;
use crate::core::Core;
use crate::frames::Cause;
use crate::graphics::Graphics;
use crate::graphics::faults::{Link, Reaction};
use crate::journal::Recorder;
use crate::journal::event::{Event, GpuFault};
use crate::pictures::PictureTextures;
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

/// Everything on the GPU. It goes with the GPU when the device is lost.
pub(super) struct Running {
    pub(super) gpu: Gpu,
    pub(super) surface: WindowSurface,
    pub(super) drawing: Drawing,
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Running").field("gpu", &self.gpu).field("surface", &self.surface).finish_non_exhaustive()
    }
}

impl Shell {
    /// Does what `graphics::faults` decided about a frame. `error` is the
    /// renderer's, if it gave one. Returns whether the window draws again.
    pub(super) fn carry_out(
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
    pub(super) fn reconnect_or_give_up(&self, window: &Arc<Window>, event_loop: &ActiveEventLoop) {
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
    pub(super) fn connected(&mut self, connection: Connection, window: &Arc<Window>) {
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
/// Draws with less: the GPU is short of memory.
fn lighten(gpu: &Gpu, renderer: &mut Renderer) {
    renderer.set_quality(gpu, Quality::Low);
    renderer.set_max_pixels_per_point(1.0);
}

/// Connects to the GPU for `window` and sends the result to the event
/// loop: at the start, after a lost device, and in the browser when a lost
/// WebGL context comes back.
pub(super) fn connect(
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
