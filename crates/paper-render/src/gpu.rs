//! The connection to the GPU, and the window surface the renderer draws on.

use wgpu::rwh::HasDisplayHandle;

/// Adapter, device and queue. One per program; renderers borrow it.
#[derive(Debug)]
pub struct Gpu {
    adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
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
        Ok(Gpu { adapter, device, queue })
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
            width: size[0].max(1),
            height: size[1].max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: capabilities.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: if view_format == format { Vec::new() } else { vec![view_format] },
        };
        surface.configure(&gpu.device, &config);
        Ok(WindowSurface { surface, config })
    }

    /// Follows a change of the window's size in physical pixels.
    pub fn resize(&mut self, gpu: &Gpu, size: [u32; 2]) {
        // A minimised window has no pixels; keep the old size until it returns.
        if size[0] > 0 && size[1] > 0 {
            self.config.width = size[0];
            self.config.height = size[1];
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

    /// The next texture to draw into, or `None` if this frame must be skipped.
    pub(crate) fn acquire(&mut self, gpu: &Gpu) -> Option<wgpu::SurfaceTexture> {
        match self.surface.get_current_texture() {
            // A suboptimal texture still shows correctly; the resize event
            // that usually follows configures the surface anew.
            wgpu::CurrentSurfaceTexture::Success(texture) | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                Some(texture)
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&gpu.device, &self.config);
                None
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => None,
        }
    }
}
