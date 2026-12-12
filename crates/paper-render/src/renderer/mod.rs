//! GPU state and the passes: shadows, scene with the overlay lines, present.
//! [`Renderer`] owns everything on the GPU and draws a frame in three
//! passes; the parts it is made of live in the submodules:
//!
//! - `shadow`: the sun, the shadow atlas and the light's projections;
//! - `frame`: the uniform block every scene pipeline reads;
//! - `paper`: the paper meshes on the GPU and what keeping them costs;
//! - `pipelines`: bind group layouts, pipelines and target formats;
//! - `targets`: render targets per size, outputs, scene textures;
//! - `buffers`: growing vertex buffers and the overlay lines.
//!
//! Everything here stays within WebGL2: no compute shaders, no storage
//! buffers, one colour target per pass.

mod buffers;
mod frame;
mod paper;
mod pipelines;
mod shadow;
mod targets;

use crate::hall::{self, BENCH, HALL};
use crate::{
    Colour, FrameOutcome, Ghost, Gpu, OverlayLine, PlacedPlane, Quality, RenderError, Scene, Setting, ViewRect,
    WindowSurface,
};

use buffers::{LineInstance, VertexBuffer};
pub(crate) use frame::MOTION_ROOM;
use frame::{FrameBlock, FrameContext, FrameUniform, GhostLook};
pub use paper::PaperWork;
use paper::{GhostCache, PaperCache, PaperContext};
pub(crate) use pipelines::SceneColour;
use pipelines::{DEPTH_FORMAT, Layouts, Pipelines, SCENE_TEXTURE_FORMAT, create_pipelines};
pub use shadow::sun_direction;
pub(crate) use shadow::{
    HALL_SHADOW_HEIGHT, PLANE_SHADOW_LEVEL_STEP, PLANE_SHADOW_LEVELS, PLANE_SHADOW_PAD, PLANE_SHADOW_SIZE,
    SHADOW_ATLAS_SIZE, SHADOW_DEPTH, SHADOW_FOCUS, SHADOW_SOFTNESS,
};
use shadow::{HallShadow, PlaneShadowLevel};
pub use targets::SceneTexture;
pub(crate) use targets::{Encoding, Output, Purpose};
use targets::{KeptTargets, Targets};

/// Scale from the scene's linear light to the range the tone mapper expects.
/// The scene shaders apply it before they write, so that a target without
/// float formats (8 bits per channel on some WebGL2 devices) clips only what
/// the tone mapper would compress anyway.
pub(crate) const EXPOSURE: f64 = 0.62;

/// The colour the scene starts from. The hall covers every pixel, so this
/// only shows if something is missing.
const CLEAR_COLOUR: wgpu::Color = wgpu::Color { r: 0.6, g: 0.57, b: 0.52, a: 1.0 };

/// The egui output of one frame, drawn on top of the scene.
#[derive(Debug)]
pub struct UiFrame {
    pub primitives: Vec<egui::ClippedPrimitive>,
    pub textures_delta: egui::TexturesDelta,
    pub pixels_per_point: f32,
}

/// Draws a [`Scene`] into a window surface or an image. Holds all GPU state:
/// pipelines, the hall mesh, the cached paper mesh and the render targets.
pub struct Renderer {
    output_format: wgpu::TextureFormat,
    scene_colour: SceneColour,
    /// The samples per pixel the GPU can give the scene.
    max_samples: u32,
    quality: Quality,
    layouts: Layouts,
    /// The frame uniform for what is no paper; its motions are never read.
    frame: FrameBlock,
    shading_group: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    hall_shadow: HallShadow,
    pipelines: Pipelines,
    hall: VertexBuffer,
    /// The parts of the hall that cast shadows: arches and purlins.
    hall_casters: VertexBuffer,
    /// The workbench, drawn and casting in [`Setting::Workbench`].
    bench: VertexBuffer,
    setting: Setting,
    paper: Option<PaperCache>,
    paper_work: PaperWork,
    ghost: Option<GhostCache>,
    lines: VertexBuffer,
    /// The targets of the last sizes drawn, the current one first.
    targets: KeptTargets,
    egui: egui_wgpu::Renderer,
    /// The ids of scene textures that were dropped, and the end that each
    /// scene texture gets a copy of.
    released: std::sync::mpsc::Receiver<egui::TextureId>,
    release: std::sync::mpsc::Sender<egui::TextureId>,
    present_sampler: wgpu::Sampler,
    max_pixels_per_point: f32,
    /// Draws the share of the sun that the plane lets reach each point
    /// instead of the picture, for the check against rays cast on the CPU
    /// (`shadow_reference_test.rs`).
    plane_shadow_only: bool,
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer")
            .field("output_format", &self.output_format)
            .field("scene_colour", &self.scene_colour)
            .field("max_samples", &self.max_samples)
            .field("quality", &self.quality)
            .finish_non_exhaustive()
    }
}

impl Renderer {
    /// The output format for images.
    pub const IMAGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

    /// A renderer that draws into targets of `output_format`: the
    /// [`WindowSurface::format`] of a window, or [`Renderer::IMAGE_FORMAT`].
    pub fn new(gpu: &Gpu, output_format: wgpu::TextureFormat) -> Self {
        Self::with_scene_colour(gpu, output_format, SceneColour::of(gpu.adapter()))
    }

    /// [`Renderer::new`] with a scene target of the given kind, which the
    /// device must support.
    pub(crate) fn with_scene_colour(gpu: &Gpu, output_format: wgpu::TextureFormat, scene_colour: SceneColour) -> Self {
        let device = &gpu.device;
        let max_samples = scene_colour.max_samples(gpu.adapter());

        let layouts = Layouts::new(device);
        let frame = FrameBlock::new(gpu, &layouts.frame);

        let shadow_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shadow maps"),
                size: wgpu::Extent3d { width: SHADOW_ATLAS_SIZE, height: SHADOW_ATLAS_SIZE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shading_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shading"),
            layout: &layouts.shading,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&shadow_sampler) },
            ],
        });

        let quality = Quality::default();
        let samples = if quality.multisamples() { max_samples } else { 1 };
        let pipelines = create_pipelines(device, &layouts, output_format, scene_colour, samples);
        let hall_mesh = hall::hall_mesh(&HALL);
        let hall_casters = hall::casters(&hall_mesh);
        let (release, released) = std::sync::mpsc::channel();

        Renderer {
            output_format,
            scene_colour,
            max_samples,
            quality,
            layouts,
            frame,
            shading_group,
            shadow_view,
            hall_shadow: HallShadow::new(),
            pipelines,
            hall: VertexBuffer::new(gpu, "hall", &hall_mesh),
            hall_casters: VertexBuffer::new(gpu, "hall casters", &hall_casters),
            bench: VertexBuffer::new(gpu, "workbench", &hall::bench_mesh(&BENCH)),
            setting: Setting::default(),
            paper: None,
            paper_work: PaperWork::default(),
            ghost: None,
            lines: VertexBuffer::new::<LineInstance>(gpu, "overlay lines", &[]),
            targets: KeptTargets::default(),
            egui: egui_wgpu::Renderer::new(device, output_format, egui_wgpu::RendererOptions::default()),
            released,
            release,
            present_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("present"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            max_pixels_per_point: Self::DEFAULT_MAX_PIXELS_PER_POINT,
            plane_shadow_only: false,
        }
    }

    /// From the next frame on, the paper and the hall show the share of the
    /// sun that the plane lets reach them, as a grey that comes back from
    /// [`Renderer::render_to_image`] as given (0 black, 1 white), instead of
    /// their colours.
    #[cfg(test)]
    pub(crate) fn show_plane_shadow_only(&mut self, on: bool) {
        self.plane_shadow_only = on;
    }

    /// Chooses where the scene takes place, from the next frame on. The
    /// default is [`Setting::Hall`].
    pub fn set_setting(&mut self, setting: Setting) {
        self.setting = setting;
    }

    /// Where the scene takes place.
    pub fn setting(&self) -> Setting {
        self.setting
    }

    /// Chooses how much work the renderer spends on each pixel, from the
    /// next frame on. The default is [`Quality::High`]. Changing it builds
    /// the pipelines anew, which takes a moment; setting the current level
    /// costs nothing.
    pub fn set_quality(&mut self, gpu: &Gpu, quality: Quality) {
        if quality == self.quality {
            return;
        }
        self.quality = quality;
        // Only the sample count needs new pipelines; the rest is uniform.
        let samples = self.samples();
        self.pipelines = create_pipelines(&gpu.device, &self.layouts, self.output_format, self.scene_colour, samples);
        // Their sample count may have changed.
        self.targets.clear();
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    /// The samples per pixel of the scene.
    fn samples(&self) -> u32 {
        if self.quality.multisamples() { self.max_samples } else { 1 }
    }

    /// Shows `ghost` in every scene drawn from now on, into a window, an
    /// image or a scene texture, until it is set to `None`. Building the
    /// ghost's mesh takes as long as that of a plane; setting the same
    /// geometry again with only another pose or colour costs nothing.
    pub fn set_ghost(&mut self, gpu: &Gpu, ghost: Option<Ghost>) {
        let previous = self.ghost.take().map(|ghost| ghost.mesh);
        let mut on = PaperContext { gpu, frame_layout: &self.layouts.frame, work: &mut self.paper_work };
        self.ghost = ghost.map(|ghost| {
            let Ghost { plane, fill, outline, opacity } = ghost;
            let rgb = |c: Colour, alpha: f64| [c.r as f32, c.g as f32, c.b as f32, alpha.clamp(0.0, 1.0) as f32];
            GhostCache {
                mesh: PaperCache::update(previous, &mut on, plane.geometry, plane.exaggeration),
                look: GhostLook { pose: plane.pose, fill: rgb(fill, opacity), outline: rgb(outline, 1.0) },
            }
        });
    }

    /// The default of [`Renderer::set_max_pixels_per_point`].
    pub const DEFAULT_MAX_PIXELS_PER_POINT: f32 = 2.0;

    /// Caps the resolution of the 3D scene on screens with many pixels per
    /// point, such as phones with a device pixel ratio of 3: the scene is
    /// drawn with at most `limit` pixels per point of the interface and
    /// scaled up, while the egui panels keep the full resolution. A limit
    /// below 1, and NaN, count as 1. The pixels per point come from the
    /// [`UiFrame`]; a frame without one counts as 1 pixel per point.
    pub fn set_max_pixels_per_point(&mut self, limit: f32) {
        self.max_pixels_per_point = limit.max(1.0);
    }

    /// The size of the scene's targets for an output of `size` pixels.
    fn scene_size(&self, size: [u32; 2], pixels_per_point: f32) -> [u32; 2] {
        let scale = (self.max_pixels_per_point / pixels_per_point).min(1.0) * self.quality.scale();
        size.map(|side| ((side as f32 * scale).round() as u32).max(1))
    }

    /// Draws one frame into the window and presents it: the camera's view
    /// fitted into `view_rect`, the interface on top. Tells whether the
    /// frame was drawn, or why the window had none to draw into (see
    /// [`SkipReason`](crate::SkipReason) for what to do), or what the GPU
    /// reported (see [`RenderError`]).
    pub fn render_to_surface(
        &mut self,
        gpu: &Gpu,
        surface: &mut WindowSurface,
        scene: &Scene,
        view_rect: ViewRect,
        ui: Option<UiFrame>,
    ) -> Result<FrameOutcome, RenderError> {
        let mut ui = ui;
        // egui sends each texture change only once, so apply it even when
        // the surface has no frame for us; otherwise the panel loses its font.
        let freed = ui.as_mut().map(|ui| self.upload_textures(gpu, &mut ui.textures_delta)).unwrap_or_default();
        let outcome = match surface.acquire(gpu) {
            Ok(frame) => {
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor { format: Some(surface.format()), ..Default::default() });
                let (size, encoding) = (surface.size(), Encoding::Hardware);
                let output = Output { view: &view, size, encoding, purpose: Purpose::Window };
                self.draw(gpu, scene, view_rect, output, ui.as_ref());
                gpu.queue.present(frame);
                FrameOutcome::Drawn
            }
            Err(reason) => FrameOutcome::Skipped(reason),
        };
        for id in &freed {
            self.egui.free_texture(id);
        }
        gpu.check().map(|()| outcome)
    }

    /// Lets egui forget the scene textures that were dropped.
    fn free_released(&mut self) {
        for id in self.released.try_iter() {
            self.egui.free_texture(&id);
        }
    }

    /// Uploads new and changed egui textures and returns the ones to free
    /// once the frame is drawn. Leaves `delta` empty, as epaint requires
    /// before it is dropped.
    fn upload_textures(&mut self, gpu: &Gpu, delta: &mut egui::TexturesDelta) -> Vec<egui::TextureId> {
        for (id, deltas) in std::mem::take(&mut delta.set) {
            for image in &deltas {
                self.egui.update_texture(&gpu.device, &gpu.queue, id, image);
            }
        }
        std::mem::take(&mut delta.free).into_iter().collect()
    }

    /// Draws one frame into an image of `size` pixels, fitted to what the
    /// GPU can draw ([`Gpu::fit`]); the image tells its size.
    ///
    /// Native only: reading pixels back needs a blocking wait for the GPU,
    /// which the browser does not allow.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_to_image(
        &mut self,
        gpu: &Gpu,
        scene: &Scene,
        size: [u32; 2],
    ) -> Result<crate::RgbaImage, crate::ImageError> {
        self.render_frame_to_image(gpu, scene, ViewRect::FULL, size, None)
    }

    /// Draws one frame into an image as a window would show it: the camera's
    /// view fitted into `view_rect` and the interface on top, if given.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_frame_to_image(
        &mut self,
        gpu: &Gpu,
        scene: &Scene,
        view_rect: ViewRect,
        size: [u32; 2],
        ui: Option<UiFrame>,
    ) -> Result<crate::RgbaImage, crate::ImageError> {
        use crate::ImageError;
        use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb};
        let mut ui = ui;
        // As for a window: textures change only once, so apply them first.
        let freed = ui.as_mut().map(|ui| self.upload_textures(gpu, &mut ui.textures_delta)).unwrap_or_default();
        let swap_red_blue = match self.output_format {
            Rgba8Unorm | Rgba8UnormSrgb => false,
            Bgra8Unorm | Bgra8UnormSrgb => true,
            other => return Err(crate::ImageError::UnreadableFormat(other)),
        };
        let [width, height] = gpu.fit(size);
        let extent = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("image"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.output_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let (size, encoding) = ([width, height], Encoding::Hardware);
        self.draw(
            gpu,
            scene,
            view_rect,
            Output { view: &view, size, encoding, purpose: Purpose::Picture },
            ui.as_ref(),
        );
        for id in &freed {
            self.egui.free_texture(id);
        }
        gpu.check()?;
        // A device that is lost says so only when it is waited for; that,
        // not the failed readback, is then the cause.
        let mut pixels =
            targets::read_back(gpu, &texture).map_err(|error| gpu.take_error().map_or(error, ImageError::Gpu))?;
        if swap_red_blue {
            pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel.swap(0, 2));
        }
        Ok(crate::RgbaImage::new(width, height, pixels).expect("four bytes per pixel by construction"))
    }

    /// A texture of `size` pixels that egui can show, fitted to what the GPU
    /// can draw ([`Gpu::fit`]). It holds nothing until
    /// [`Renderer::render_to_texture`] draws into it, which also returns
    /// what went wrong here, if anything.
    pub fn create_scene_texture(&mut self, gpu: &Gpu, size: [u32; 2]) -> SceneTexture {
        self.free_released();
        let [width, height] = gpu.fit(size);
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene texture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SCENE_TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let id = self.egui.register_native_texture(&gpu.device, &view, wgpu::FilterMode::Linear);
        SceneTexture { id, texture, view, released: self.release.clone() }
    }

    /// Draws `scene` into `texture`, which egui then shows. The camera's
    /// view fills the texture; the scene's resolution follows the texture's
    /// size and the [`Quality`], not [`Renderer::set_max_pixels_per_point`].
    /// Call it before the frame that shows the texture is drawn: both go to
    /// the GPU in order.
    pub fn render_to_texture(&mut self, gpu: &Gpu, scene: &Scene, texture: &SceneTexture) -> Result<(), RenderError> {
        let (size, encoding) = (texture.size(), Encoding::Shader);
        let output = Output { view: &texture.view, size, encoding, purpose: Purpose::Picture };
        self.draw(gpu, scene, ViewRect::FULL, output, None);
        gpu.check()
    }

    /// Frees `texture` at once: its memory on the GPU, and its id in egui.
    /// Dropping the texture does the same, only that egui forgets the id
    /// when this renderer is next used.
    pub fn free_scene_texture(&mut self, texture: SceneTexture) {
        drop(texture);
        self.free_released();
    }

    /// The sizes whose render targets are kept, the one in use first, each
    /// with the bytes it takes.
    #[cfg(test)]
    pub(crate) fn kept_targets(&self) -> Vec<([u32; 2], u64)> {
        self.targets.sizes()
    }

    /// The pixels of a scene texture, read back. For tests only: the
    /// browser cannot wait for them.
    #[cfg(test)]
    pub(crate) fn read_scene_texture(&self, gpu: &Gpu, texture: &SceneTexture) -> crate::RgbaImage {
        let [width, height] = texture.size();
        let pixels = targets::read_back(gpu, &texture.texture).expect("readback works");
        crate::RgbaImage::new(width, height, pixels).expect("four bytes per pixel")
    }

    /// True if egui can show `id` through this renderer.
    #[cfg(test)]
    pub(crate) fn knows_texture(&self, id: egui::TextureId) -> bool {
        self.egui.texture(&id).is_some()
    }

    pub(crate) fn draw(&mut self, gpu: &Gpu, scene: &Scene, view_rect: ViewRect, output: Output, ui: Option<&UiFrame>) {
        // The caller returns the lost device as its error.
        if gpu.is_lost() {
            return;
        }
        self.free_released();
        if let Some(plane) = &scene.plane {
            self.update_paper(gpu, plane);
        }
        let size = output.size;
        let scene_size = self.scene_size(size, ui.map_or(1.0, |ui| ui.pixels_per_point));
        // Line widths are given in output pixels.
        self.update_lines(gpu, scene.overlay, scene_size[0] as f32 / size[0].max(1) as f32);
        let samples = self.samples();
        let (colour, layout, sampler) = (self.scene_colour, &self.layouts.present, &self.present_sampler);
        let create = || Targets::new(gpu, scene_size, colour, samples, layout, sampler);
        self.targets.select(scene_size, output.purpose, create);
        let paper = scene.plane.and(self.paper.as_ref());
        let context = FrameContext {
            hall_shadow: &self.hall_shadow,
            setting: self.setting,
            quality: self.quality,
            scene_colour: self.scene_colour,
            plane: paper.and_then(|paper| paper.bounds),
            ghost: self.ghost.as_ref().map(|ghost| &ghost.look),
            plane_shadow_only: self.plane_shadow_only,
        };
        let uniform = FrameUniform::new(&context, scene, view_rect, scene_size);
        let ghost = self.ghost.as_ref().map(|ghost| &ghost.mesh);
        for block in
            [Some(&self.frame), paper.map(|paper| &paper.block), ghost.map(|ghost| &ghost.block)].into_iter().flatten()
        {
            block.write_frame(gpu, &uniform);
        }

        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: size,
            pixels_per_point: ui.map_or(1.0, |ui| ui.pixels_per_point),
        };
        let ui_commands = match ui {
            Some(ui) => self.egui.update_buffers(&gpu.device, &gpu.queue, &mut encoder, &ui.primitives, &screen),
            None => Vec::new(),
        };

        self.shadow_pass(&mut encoder, paper);
        self.scene_pass(&mut encoder, paper);
        self.present_pass(&mut encoder, &output, ui.map(|ui| (ui, &screen)));

        gpu.queue.submit(ui_commands.into_iter().chain([encoder.finish()]));
    }

    fn update_paper(&mut self, gpu: &Gpu, plane: &PlacedPlane) {
        let mut on = PaperContext { gpu, frame_layout: &self.layouts.frame, work: &mut self.paper_work };
        self.paper = Some(PaperCache::update(self.paper.take(), &mut on, plane.geometry, plane.exaggeration));
    }

    /// What the paper meshes have cost since this renderer was made.
    pub fn paper_work(&self) -> PaperWork {
        self.paper_work
    }

    fn update_lines(&mut self, gpu: &Gpu, lines: &[OverlayLine], width_scale: f32) {
        let instances: Vec<LineInstance> = lines.iter().map(|line| LineInstance::new(line, width_scale)).collect();
        self.lines.set(gpu, "overlay lines", &instances);
    }

    /// Pass 1: the depth from the light of the hall's arches and purlins,
    /// and of the plane, each into its part of the shadow atlas. The hall's
    /// part never changes, but drawing it again costs little and saves
    /// clearing only the plane's part.
    fn shadow_pass(&self, encoder: &mut wgpu::CommandEncoder, paper: Option<&PaperCache>) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadows"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.shadow_view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.frame.group, &[]);
        pass.set_viewport(0.0, 0.0, SHADOW_ATLAS_SIZE as f32, HALL_SHADOW_HEIGHT as f32, 0.0, 1.0);
        pass.set_pipeline(&self.pipelines.hall_shadow);
        self.hall_casters.draw(&mut pass, None);
        if self.setting == Setting::Workbench {
            self.bench.draw(&mut pass, None);
        }
        if let Some(paper) = paper {
            pass.set_pipeline(&self.pipelines.paper_shadow);
            pass.set_bind_group(0, &paper.block.group, &[]);
            for level in PlaneShadowLevel::all() {
                let ([x, y], side) = (level.corner().map(|texels| texels as f32), level.side() as f32);
                pass.set_viewport(x, y, side, side, 0.0, 1.0);
                paper.buffers.draw(&mut pass);
            }
        }
    }

    /// Pass 2: paper, workbench, hall, then ghost and overlay lines into the
    /// HDR target. What is opaque is drawn front to back, so that the hall,
    /// which fills the picture, is shaded only where nothing covers it. A
    /// multisampled target resolves at the end of the pass and is not
    /// stored, nor is the depth: on tiled GPUs, as in phones, they then never
    /// leave the chip.
    fn scene_pass(&self, encoder: &mut wgpu::CommandEncoder, paper: Option<&PaperCache>) {
        let targets = self.targets.current();
        let (view, resolve_target, store) = match &targets.multisampled {
            Some(multisampled) => (multisampled, Some(&targets.hdr), wgpu::StoreOp::Discard),
            None => (&targets.hdr, None, wgpu::StoreOp::Store),
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(CLEAR_COLOUR), store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                // Reversed depth: 0 is infinitely far.
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(1, &self.shading_group, &[]);
        if let Some(paper) = paper {
            pass.set_pipeline(&self.pipelines.paper);
            pass.set_bind_group(0, &paper.block.group, &[]);
            paper.buffers.draw(&mut pass);
        }
        pass.set_bind_group(0, &self.frame.group, &[]);
        pass.set_pipeline(&self.pipelines.hall);
        if self.setting == Setting::Workbench {
            self.bench.draw(&mut pass, None);
        }
        self.hall.draw(&mut pass, None);
        // Translucent, so after everything it shows.
        if let Some(ghost) = &self.ghost {
            pass.set_pipeline(&self.pipelines.ghost);
            pass.set_bind_group(0, &ghost.mesh.block.group, &[]);
            ghost.mesh.buffers.draw(&mut pass);
        }
        // Last, tested against the scene's depth but not writing it.
        pass.set_bind_group(0, &self.frame.group, &[]);
        pass.set_pipeline(&self.pipelines.lines);
        self.lines.draw(&mut pass, Some(6));
    }

    /// Pass 3: tone mapping into the output, then the egui panels.
    fn present_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        output: &Output,
        ui: Option<(&UiFrame, &egui_wgpu::ScreenDescriptor)>,
    ) {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("present"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            })
            // egui wants a pass it may keep; the encoder is not touched while it lives.
            .forget_lifetime();
        pass.set_pipeline(match output.encoding {
            Encoding::Hardware => &self.pipelines.present,
            Encoding::Shader => &self.pipelines.present_encoded,
        });
        pass.set_bind_group(0, &self.targets.current().present_group, &[]);
        pass.draw(0..3, 0..1);
        if let Some((ui, screen)) = ui {
            self.egui.render(&mut pass, &ui.primitives, screen);
        }
    }
}
