//! The connection to the GPU, and the window surface the renderer draws on.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use wgpu::rwh::HasDisplayHandle;

/// Adapter, device and queue. One per program; renderers borrow it.
///
/// After the device is open, no GPU error panics: the device hands every
/// error to this value, and the calls that draw return it as a
/// [`RenderError`] (see there for what to do about each).
#[derive(Debug)]
pub struct Gpu {
    adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    faults: Arc<Mutex<Faults>>,
}

/// What the device has reported and no call has returned yet.
#[derive(Default)]
struct Faults {
    /// The first error since the last one was returned.
    error: Option<RenderError>,
    /// Set when the device is lost. It stays lost.
    lost: Option<RenderError>,
    /// Whom to tell when the device is lost ([`Gpu::on_lost`]). Taken
    /// when it is told.
    wake: Option<Wake>,
}

/// A callback for a lost device. The device may report the loss on
/// another thread.
type Wake = Box<dyn FnOnce() + Send>;

impl std::fmt::Debug for Faults {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Faults")
            .field("error", &self.error)
            .field("lost", &self.lost)
            .field("wake", &self.wake.is_some())
            .finish()
    }
}

/// The faults behind a lock. A panic while it was held cannot leave them
/// half written, so a poisoned lock is used as it is.
fn faults(lock: &Mutex<Faults>) -> MutexGuard<'_, Faults> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Records that the device is lost, the first cause only, and tells
/// whoever waits for it. The callback runs after the lock is released: it
/// may ask the [`Gpu`] again at once.
fn lose(lock: &Mutex<Faults>, error: RenderError) {
    let wake = {
        let mut faults = faults(lock);
        faults.lost.get_or_insert(error);
        faults.wake.take()
    };
    if let Some(wake) = wake {
        wake();
    }
}

/// What went wrong on the GPU after the device was opened. The calls that
/// draw return it: [`Renderer::render_to_surface`](crate::Renderer::render_to_surface),
/// [`Renderer::render_to_texture`](crate::Renderer::render_to_texture) and,
/// inside an [`ImageError`](crate::ImageError), the calls that draw an image.
/// They also return what an earlier call that returns nothing has caused,
/// such as [`Renderer::new`](crate::Renderer::new); [`Gpu::take_error`]
/// reads it directly.
///
/// In the browser with WebGPU the device reports errors a moment after the
/// call, so an error may come back from the frame after the one that caused
/// it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    /// The GPU has no memory left for a texture or a buffer. The frame is
    /// missing or incomplete. Free what can be freed and ask for less: drop
    /// scene textures, choose [`Quality::Low`](crate::Quality::Low), lower
    /// [`Renderer::set_max_pixels_per_point`](crate::Renderer::set_max_pixels_per_point),
    /// then draw again.
    #[error("the GPU is out of memory: {0}")]
    OutOfMemory(String),
    /// The device is gone: the driver was reset, the GPU was removed, or the
    /// browser took the context away. Every later call returns this again
    /// and draws nothing. Drop the renderer, the window surface and this
    /// [`Gpu`], open a new one and build them anew, or ask the player to
    /// start the program again.
    #[error("the GPU device is lost ({reason:?}): {message}")]
    DeviceLost { reason: wgpu::DeviceLostReason, message: String },
    /// The GPU refused a call: a fault in this crate, or a limit of the
    /// driver. The frame may be incomplete. Report it and keep drawing; if
    /// every frame returns it, treat it like a lost device.
    #[error("the GPU refused a call: {0}")]
    Rejected(String),
}

/// What became of a frame for a window.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    /// The frame was drawn and handed to the window.
    Drawn,
    /// The window had no frame to draw into. Nothing is wrong.
    Skipped(SkipReason),
}

/// Why a window had no frame to draw into, and what to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    /// The window is hidden or minimised. Draw again when it shows.
    Occluded,
    /// The window system did not hand out a frame in time. Draw the next
    /// frame as usual.
    Timeout,
    /// The surface no longer fitted the window, as during a resize. It has
    /// been configured anew: draw again.
    Outdated,
    /// The window system took the surface away. It has been configured
    /// anew: draw again. If this repeats, the window is gone; build the
    /// [`Gpu`] and the surface anew.
    Lost,
}

#[derive(Debug, thiserror::Error)]
pub enum GpuError {
    #[error("no suitable GPU adapter: {0}")]
    NoAdapter(#[from] wgpu::RequestAdapterError),
    #[error("the GPU adapter refused to open a device: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
    #[error("cannot create a surface for the window: {0}")]
    CreateSurface(#[from] wgpu::CreateSurfaceError),
    #[error("the GPU adapter cannot draw to this window")]
    SurfaceUnsupported,
}

impl Gpu {
    /// Opens the high-performance GPU without a window, for images.
    ///
    /// The environment variable `WGPU_BACKEND` (for example `gl`) picks the
    /// backend, which lets the WebGL2 code path be checked natively.
    pub async fn headless() -> Result<Gpu, GpuError> {
        let instance = wgpu::Instance::new(native(wgpu::InstanceDescriptor::new_without_display_handle_from_env()));
        let adapter = instance.request_adapter(&adapter_options(None)).await?;
        Gpu::open(adapter).await
    }

    /// Opens the high-performance GPU for a window and creates the window's
    /// surface. `display` is the windowing system's display connection.
    ///
    /// With [`BackendChoice::Auto`] the browser prefers WebGPU and falls back
    /// to WebGL2 when WebGPU is missing or runs only on a CPU fallback adapter.
    pub async fn with_window<D>(
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        display: D,
        size: [u32; 2],
        backend: BackendChoice,
    ) -> Result<(Gpu, WindowSurface), GpuError>
    where
        D: HasDisplayHandle + std::fmt::Debug + Clone + Send + Sync + 'static,
    {
        let instance = instance_for_window(display, backend).await;
        let surface = instance.create_surface(window)?;
        let adapter = instance.request_adapter(&adapter_options(Some(&surface))).await?;
        let gpu = Gpu::open(adapter).await?;
        let surface = WindowSurface::new(&gpu, surface, size)?;
        Ok((gpu, surface))
    }

    async fn open(adapter: wgpu::Adapter) -> Result<Gpu, GpuError> {
        // Natively too, ask only for what WebGL2 offers (D15). A shader or
        // pipeline that would fail in the browser then fails here first.
        let required_limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let descriptor = wgpu::DeviceDescriptor { label: Some("paperplane"), required_limits, ..Default::default() };
        let (device, queue) = adapter.request_device(&descriptor).await?;
        // Without these, wgpu panics on an error, and says nothing when the
        // device is lost.
        let reported = Arc::new(Mutex::new(Faults::default()));
        let sink = Arc::clone(&reported);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            let error = match error {
                wgpu::Error::OutOfMemory { .. } => RenderError::OutOfMemory(error.to_string()),
                wgpu::Error::Validation { .. } | wgpu::Error::Internal { .. } => {
                    RenderError::Rejected(error.to_string())
                }
            };
            faults(&sink).error.get_or_insert(error);
        }));
        let sink = Arc::clone(&reported);
        device.set_device_lost_callback(move |reason, message| {
            lose(&sink, RenderError::DeviceLost { reason, message });
        });
        Ok(Gpu { adapter, device, queue, faults: reported })
    }

    /// Calls `wake` once when the device is lost, at once if it is lost
    /// already. The loss can come while nothing is drawn, as when a driver
    /// resets while the window sleeps; `wake` lets the window notice it
    /// then, without waiting for the next input. A later call replaces an
    /// earlier `wake` that has not run yet.
    ///
    /// Natively wgpu notices a loss when the device is polled, which every
    /// call that draws does; in the browser the device says so itself.
    /// `wake` may run on another thread.
    pub fn on_lost(&self, wake: impl FnOnce() + Send + 'static) {
        let mut faults = faults(&self.faults);
        if faults.lost.is_some() {
            drop(faults);
            wake();
        } else {
            faults.wake = Some(Box::new(wake));
        }
    }

    /// The loss of the device, once it is known: the same
    /// [`RenderError::DeviceLost`] every call that draws returns from then
    /// on. A window that knows this draws nothing more on the device.
    pub fn lost(&self) -> Option<RenderError> {
        // Natively the device says that it is lost when it is polled. This
        // poll does not wait; in the browser it does nothing.
        let _ = self.device.poll(wgpu::PollType::Poll);
        faults(&self.faults).lost.clone()
    }

    /// The first error the device has reported since the last call of this,
    /// or since a drawing call returned one. A lost device is returned every
    /// time.
    pub fn take_error(&self) -> Option<RenderError> {
        let mut faults = faults(&self.faults);
        let error = faults.error.take();
        faults.lost.clone().or(error)
    }

    /// Whether the device is known to be lost. A call that draws then
    /// records no commands: egui-wgpu panics when it cannot write its
    /// buffers on a lost device.
    pub(crate) fn is_lost(&self) -> bool {
        self.lost().is_some()
    }

    /// [`Gpu::take_error`] as the result of a call that draws.
    pub(crate) fn check(&self) -> Result<(), RenderError> {
        self.take_error().map_or(Ok(()), Err)
    }

    /// The size the renderer makes of a size asked for, in pixels: each side
    /// at least 1 and at most [`Gpu::max_texture_side`]. This one rule holds
    /// for images, scene textures and window surfaces; each tells the size
    /// it got.
    pub fn fit(&self, size: [u32; 2]) -> [u32; 2] {
        size.map(|side| side.clamp(1, self.max_texture_side()))
    }

    /// Destroys the device, as a driver reset does: from now on every call
    /// returns `RenderError::DeviceLost`, and [`Gpu::on_lost`] is told at
    /// once. For tests of what follows a lost device, natively and through
    /// the browser's test interface.
    ///
    /// The loss counts from this call on, not from when the device reports
    /// it: in the browser that comes a moment later, and a frame drawn on
    /// the destroyed device in between stops Firefox's animation frames.
    pub fn destroy(&self) {
        self.device.destroy();
        let message = "destroyed by the program".to_owned();
        lose(&self.faults, RenderError::DeviceLost { reason: wgpu::DeviceLostReason::Destroyed, message });
    }

    /// Name and backend of the adapter in use.
    pub fn adapter_info(&self) -> wgpu::AdapterInfo {
        self.adapter.get_info()
    }

    /// The largest width or height of a texture the device supports, in
    /// pixels: at least 2048 under WebGL2, often 8192 or 16384. A
    /// [`SceneTexture`](crate::SceneTexture) is never larger.
    pub fn max_texture_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    pub(crate) fn adapter(&self) -> &wgpu::Adapter {
        &self.adapter
    }
}

/// Which graphics API a window draws with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackendChoice {
    /// In the browser, WebGPU where it runs on a real GPU and WebGL2
    /// otherwise. Natively, what the environment variable `WGPU_BACKEND`
    /// names, or the platform's best API.
    #[default]
    Auto,
    /// WebGPU in the browser, even on a CPU fallback adapter, so that tests
    /// reach the browser's own shader compiler. Natively, the platform's
    /// modern API (Vulkan, Metal or Direct3D 12).
    WebGpu,
    /// WebGL2 in the browser, OpenGL natively: the code path of the fallback.
    WebGl2,
}

/// The instance a window draws with.
#[cfg(not(target_arch = "wasm32"))]
async fn instance_for_window<D>(display: D, backend: BackendChoice) -> wgpu::Instance
where
    D: HasDisplayHandle + std::fmt::Debug + Clone + Send + Sync + 'static,
{
    let mut descriptor = native(wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display)));
    match backend {
        BackendChoice::Auto => {}
        BackendChoice::WebGpu => descriptor.backends = wgpu::Backends::PRIMARY,
        BackendChoice::WebGl2 => descriptor.backends = wgpu::Backends::GL,
    }
    wgpu::Instance::new(descriptor)
}

/// Adjusts the instance options that wgpu derives from the build and the
/// environment.
///
/// Debug builds switch on wgpu's validation of indirect draw calls. On OpenGL
/// that validation needs a compute pipeline, which an OpenGL 3.3 context
/// cannot build, so opening the device fails with "Parent device is lost".
/// The renderer has no indirect draw calls, so the validation is switched off.
fn native(mut descriptor: wgpu::InstanceDescriptor) -> wgpu::InstanceDescriptor {
    descriptor.flags.remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
    descriptor
}

/// The instance a window draws with in the browser.
#[cfg(target_arch = "wasm32")]
async fn instance_for_window<D>(display: D, backend: BackendChoice) -> wgpu::Instance
where
    D: HasDisplayHandle + std::fmt::Debug + Clone + Send + Sync + 'static,
{
    let only = |backends: wgpu::Backends| {
        let mut descriptor = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(display.clone()));
        descriptor.backends = backends;
        wgpu::Instance::new(descriptor)
    };
    match backend {
        BackendChoice::WebGpu => only(wgpu::Backends::BROWSER_WEBGPU),
        BackendChoice::WebGl2 => only(wgpu::Backends::GL),
        BackendChoice::Auto => {
            let descriptor = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(display.clone()));
            let instance = wgpu::util::new_instance_with_webgpu_detection(descriptor).await;
            if webgpu_runs_on_cpu(&instance).await { only(wgpu::Backends::GL) } else { instance }
        }
    }
}

fn adapter_options<'a>(surface: Option<&'a wgpu::Surface<'a>>) -> wgpu::RequestAdapterOptions<'a, 'a> {
    wgpu::RequestAdapterOptions {
        // On laptops with two GPUs the browser and the driver otherwise pick
        // the integrated one, which was 15 times slower in our measurement.
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: surface,
        apply_limit_buckets: false,
    }
}

/// True if `instance` is the browser's WebGPU and its best adapter is a CPU
/// fallback, such as SwiftShader in Chromium on Linux. WebGL2 then runs on the
/// real GPU and is much faster.
#[cfg(target_arch = "wasm32")]
async fn webgpu_runs_on_cpu(instance: &wgpu::Instance) -> bool {
    // A WebGL2 instance cannot offer an adapter without a surface, so this
    // only finds adapters when the instance is WebGPU.
    match instance.request_adapter(&adapter_options(None)).await {
        Ok(adapter) => {
            let info = adapter.get_info();
            info.backend == wgpu::Backend::BrowserWebGpu
                && (info.device_type == wgpu::DeviceType::Cpu || info.name.to_lowercase().contains("swiftshader"))
        }
        Err(_) => false,
    }
}

/// A window's surface, configured for the window's size.
#[derive(Debug)]
pub struct WindowSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl WindowSurface {
    fn new(gpu: &Gpu, surface: wgpu::Surface<'static>, size: [u32; 2]) -> Result<Self, GpuError> {
        let capabilities = surface.get_capabilities(gpu.adapter());
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .or_else(|| capabilities.formats.first().copied())
            .ok_or(GpuError::SurfaceUnsupported)?;
        // Browsers offer only linear canvas formats; an sRGB view of them lets
        // the hardware encode the output the same way as natively.
        let view_format = format.add_srgb_suffix();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: gpu.fit(size)[0],
            height: gpu.fit(size)[1],
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: capabilities.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: if view_format == format { Vec::new() } else { vec![view_format] },
        };
        surface.configure(&gpu.device, &config);
        Ok(WindowSurface { surface, config })
    }

    /// Follows a change of the window's size in physical pixels. A window
    /// larger than the GPU can draw gets a surface of the size
    /// [`Gpu::fit`] gives, which the window system scales; [`WindowSurface::size`]
    /// tells it.
    pub fn resize(&mut self, gpu: &Gpu, size: [u32; 2]) {
        // A minimised window has no pixels; keep the old size until it returns.
        if size[0] > 0 && size[1] > 0 {
            [self.config.width, self.config.height] = gpu.fit(size);
            self.surface.configure(&gpu.device, &self.config);
        }
    }

    /// The format the renderer draws in: the surface format as sRGB.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format.add_srgb_suffix()
    }

    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    /// The next texture to draw into, or why this frame must be skipped.
    pub(crate) fn acquire(&mut self, gpu: &Gpu) -> Result<wgpu::SurfaceTexture, SkipReason> {
        match self.surface.get_current_texture() {
            // A suboptimal texture still shows correctly; the resize event
            // that usually follows configures the surface anew.
            wgpu::CurrentSurfaceTexture::Success(texture) | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                Ok(texture)
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&gpu.device, &self.config);
                Err(SkipReason::Outdated)
            }
            // With `Validation`, the device has reported the cause as an
            // error, which the caller returns in place of this reason.
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Validation => {
                self.surface.configure(&gpu.device, &self.config);
                Err(SkipReason::Lost)
            }
            wgpu::CurrentSurfaceTexture::Timeout => Err(SkipReason::Timeout),
            wgpu::CurrentSurfaceTexture::Occluded => Err(SkipReason::Occluded),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::image_test::headless_gpu;

    /// Counts how often the window was woken.
    fn counter() -> (Arc<AtomicUsize>, impl FnOnce() + Send + 'static) {
        let count = Arc::new(AtomicUsize::new(0));
        let woken = Arc::clone(&count);
        (count, move || {
            woken.fetch_add(1, Ordering::SeqCst);
        })
    }

    /// A device destroyed by the program counts as lost at once, and tells
    /// the window once, without a frame in between.
    #[test]
    fn a_destroyed_device_wakes_the_window_at_once() {
        let Some(gpu) = headless_gpu() else { return };
        let (count, wake) = counter();
        gpu.on_lost(wake);
        assert_eq!(gpu.lost(), None);
        gpu.destroy();
        assert_eq!(count.load(Ordering::SeqCst), 1, "told without a frame");
        assert!(matches!(gpu.lost(), Some(RenderError::DeviceLost { reason: wgpu::DeviceLostReason::Destroyed, .. })));
        let (late, wake) = counter();
        gpu.on_lost(wake);
        assert_eq!(late.load(Ordering::SeqCst), 1, "a device lost already wakes at once");
        assert_eq!(count.load(Ordering::SeqCst), 1, "each callback once");
    }

    /// A loss that the device itself reports, as after a driver reset,
    /// reaches the callback through wgpu's own report.
    #[test]
    fn a_loss_the_device_reports_wakes_the_window() {
        let Some(gpu) = headless_gpu() else { return };
        let (count, wake) = counter();
        gpu.on_lost(wake);
        // Past `Gpu::destroy`, so that only wgpu reports the loss.
        gpu.device.destroy();
        assert!(gpu.lost().is_some(), "known once the device is polled");
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }
}
