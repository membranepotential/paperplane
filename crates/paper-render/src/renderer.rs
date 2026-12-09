//! GPU state and the passes: shadows, scene with the overlay lines, present.
//!
//! Everything here stays within WebGL2: no compute shaders, no storage
//! buffers, one colour target per pass.

use bytemuck::{Pod, Zeroable};
use glam::DMat4;
use glam::dcamera::rh::{proj::directx, view::look_at_mat4};
use paper_fold::PlaneGeometry;
use paper_geom::{DVec2, DVec3};

use crate::hall::{self, BENCH, HALL, HallVertex};
use crate::mesh::{PaperMesh, PaperVertex, Stacking};
use crate::shader::Shader;
use crate::{
    Colour, Exaggeration, Ghost, Gpu, OverlayLine, PlacedPlane, Pose, Quality, Scene, Setting, ViewRect, WindowSurface,
};

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Side of the one depth texture that holds both shadow maps, in texels:
/// the largest WebGL2 allows. One texture rather than two keeps the shading
/// bind group small; with two depth textures in it, wgpu 30 on OpenGL read
/// each map in place of the other.
pub(crate) const SHADOW_ATLAS_SIZE: u32 = 2048;
/// The hall's shadow map: the top half of the atlas.
pub(crate) const HALL_SHADOW_HEIGHT: u32 = 1024;
/// The plane's shadow map: a square below the hall's, at the left. The map
/// is fitted to the plane, so a 30 cm plane gets texels of about 0.4 mm.
pub(crate) const PLANE_SHADOW_SIZE: u32 = 1024;
/// Margin around the plane in its shadow map, in metres: wider than the
/// widest blur of the plane's shadow, so the blur reads empty texels at the
/// border and a receiver outside the map has no shadow to miss.
const PLANE_SHADOW_MARGIN: f64 = 0.06;
/// Depth of the plane shadow map's box along the light, in metres, centred
/// on the plane. Deep enough to reach the floor from a plane near the roof.
pub(crate) const SHADOW_DEPTH: f64 = 40.0;
/// Width of the penumbra per metre between caster and receiver: about the
/// angle the skylights fill, seen from the floor.
pub(crate) const SHADOW_SOFTNESS: f64 = 0.035;
const SCENE_SAMPLES: u32 = 4;
/// Render targets kept for this many output sizes, so that drawing scene
/// textures between the frames of a window does not create targets anew
/// each time: the window, a magnified view and the pictures of a gallery.
const KEPT_TARGETS: usize = 3;
/// The format of a [`SceneTexture`]: what egui-wgpu samples, holding colours
/// with the sRGB curve applied. WebGL2 cannot view such a texture as sRGB,
/// so the present pass applies the curve itself.
const SCENE_TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Scale from the scene's linear light to the range the tone mapper expects.
/// The scene shaders apply it before they write, so that a target without
/// float formats (8 bits per channel on some WebGL2 devices) clips only what
/// the tone mapper would compress anyway.
pub(crate) const EXPOSURE: f64 = 0.62;
/// The colour the scene starts from. The hall covers every pixel, so this
/// only shows if something is missing.
const CLEAR_COLOUR: wgpu::Color = wgpu::Color { r: 0.6, g: 0.57, b: 0.52, a: 1.0 };

/// Unit vector toward the key light: high, from behind the thrower and from
/// the left (-Z), so shadows fall forward and to the right, where the start
/// view sees them.
pub(crate) fn sun_direction() -> DVec3 {
    DVec3::new(-0.8, 1.0, -0.6).normalize()
}

/// A picture of a scene that stays on the GPU, where egui shows it without
/// reading it back: hand [`SceneTexture::id`] to an `egui::Image`. This is
/// how the browser, where reading pixels back is asynchronous, gets pictures
/// for a gallery, and how a magnified view of the scene is drawn in a panel.
///
/// [`Renderer::create_scene_texture`] makes one, [`Renderer::render_to_texture`]
/// draws into it as often as needed, and [`Renderer::free_scene_texture`]
/// frees it. The renderer that made it draws it; egui shows it only through
/// that renderer.
#[derive(Debug)]
pub struct SceneTexture {
    id: egui::TextureId,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl SceneTexture {
    /// The id under which egui knows the picture.
    pub fn id(&self) -> egui::TextureId {
        self.id
    }

    /// Width and height in pixels.
    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }
}

/// How the present pass writes the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Encoding {
    /// The output is an sRGB view, which applies the sRGB curve on write.
    Hardware,
    /// The output is a [`SceneTexture`]; the shader applies the curve.
    Shader,
}

/// Where a frame is drawn to.
pub(crate) struct Output<'a> {
    pub view: &'a wgpu::TextureView,
    pub size: [u32; 2],
    pub encoding: Encoding,
}

/// The egui output of one frame, drawn on top of the scene.
#[derive(Debug)]
pub struct UiFrame {
    pub primitives: Vec<egui::ClippedPrimitive>,
    pub textures_delta: egui::TexturesDelta,
    pub pixels_per_point: f32,
}

/// The per-frame uniform. Matches `Frame` in `shaders/frame.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    light_view_proj: [[f32; 4]; 4],
    plane_model: [[f32; 4]; 4],
    camera_position: [f32; 4],
    sun_direction: [f32; 4],
    viewport: [f32; 4],
    /// Shown thickness of the paper and the width of the darkened band beside
    /// a layer lying on a face, in metres.
    paper: [f32; 4],
    hall_light_view_proj: [[f32; 4]; 4],
    /// Half the side of the plane's shadow map, its texel, and the width and
    /// height of the hall's shadow map, in metres.
    shadow: [f32; 4],
    /// The axis-aligned box around the plane in the world: its middle and
    /// half its size, for the blob below it.
    plane_centre: [f32; 4],
    plane_half: [f32; 4],
    /// The workbench's lamp: its position, and its strength (0 when off).
    lamp: [f32; 4],
    /// The ghost's frame to world, its fill with the opacity, and its
    /// outline.
    ghost_model: [[f32; 4]; 4],
    ghost_fill: [f32; 4],
    ghost_outline: [f32; 4],
    /// Set by [`Quality::uniform`].
    quality: [f32; 4],
}

impl FrameUniform {
    /// For `scene` drawn by `renderer` at `size` pixels, after the renderer
    /// has updated the plane's mesh.
    fn new(renderer: &Renderer, scene: &Scene, view_rect: ViewRect, size: [u32; 2]) -> Self {
        let Renderer { hall_shadow, setting, quality, .. } = renderer;
        let ghost = renderer.ghost.as_ref();
        let bounds = scene.plane.and(renderer.paper.as_ref()).and_then(|paper| paper.bounds);
        let [width, height] = size.map(f64::from);
        let model = |pose: Pose| DMat4::from_rotation_translation(pose.rotation.normalize(), pose.translation);
        let plane_model = scene.plane.map_or(DMat4::IDENTITY, |plane| model(plane.pose));
        // The box around the plane in the world; without a plane, an empty
        // spot at the camera's target.
        let (centre, half) = match bounds {
            Some(bounds) => bounds.in_world(&plane_model),
            None => (scene.camera.target, DVec3::ZERO),
        };
        let half_extent = half.length() + PLANE_SHADOW_MARGIN;
        let matrix = |m: DMat4| m.as_mat4().to_cols_array_2d();
        let vector = |v: DVec3| v.as_vec3().extend(0.0).to_array();
        FrameUniform {
            view_proj: matrix(scene.camera.view_projection_in(view_rect, width / height)),
            light_view_proj: matrix(light_view_projection(centre, half_extent)),
            plane_model: matrix(plane_model),
            camera_position: vector(scene.camera.eye),
            sun_direction: vector(sun_direction()),
            viewport: [width as f32, height as f32, (1.0 / width) as f32, (1.0 / height) as f32],
            paper: scene.plane.map_or([0.0; 4], |plane| {
                let shown = plane.geometry.paper().thickness.metres() * plane.exaggeration.factor();
                [shown as f32, crate::mesh::cover_band(shown) as f32, 0.0, 0.0]
            }),
            hall_light_view_proj: matrix(hall_shadow.view_proj),
            shadow: [
                half_extent as f32,
                (2.0 * half_extent / f64::from(PLANE_SHADOW_SIZE)) as f32,
                hall_shadow.size.x as f32,
                hall_shadow.size.y as f32,
            ],
            plane_centre: vector(centre),
            plane_half: vector(half),
            lamp: BENCH.lamp.as_vec3().extend(if *setting == Setting::Workbench { 1.0 } else { 0.0 }).to_array(),
            ghost_model: matrix(ghost.map_or(DMat4::IDENTITY, |ghost| model(ghost.pose))),
            ghost_fill: ghost.map_or([0.0; 4], |ghost| ghost.fill),
            ghost_outline: ghost.map_or([0.0; 4], |ghost| ghost.outline),
            quality: quality.uniform(),
        }
    }
}

/// The box around the paper mesh in the plane's frame.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    min: DVec3,
    max: DVec3,
}

impl Bounds {
    fn around(vertices: &[PaperVertex]) -> Option<Self> {
        let mut points = vertices.iter().map(|v| glam::Vec3::from(v.position).as_dvec3());
        let first = points.next()?;
        Some(points.fold(Bounds { min: first, max: first }, |b, p| Bounds { min: b.min.min(p), max: b.max.max(p) }))
    }

    /// The middle and the half size of the axis-aligned box around this box
    /// placed by `model`.
    fn in_world(self, model: &DMat4) -> (DVec3, DVec3) {
        let centre = model.transform_point3((self.min + self.max) / 2.0);
        let half = (self.max - self.min) / 2.0;
        // Each world axis gathers the absolute shares of the box's axes.
        let axes = [model.x_axis.truncate(), model.y_axis.truncate(), model.z_axis.truncate()];
        let world_half = axes.iter().zip(half.to_array()).map(|(axis, h)| axis.abs() * h).sum();
        (centre, world_half)
    }
}

/// World to the plane shadow map's clip space: an orthographic box of half
/// side `half_extent` around `focus`, looking along the light. `focus` lands
/// at depth 0.5.
fn light_view_projection(focus: DVec3, half_extent: f64) -> DMat4 {
    let sun = sun_direction();
    let eye = focus + sun * SHADOW_DEPTH / 2.0;
    // The light never shines along X, so X serves as "up".
    let view = look_at_mat4(eye, focus, DVec3::X);
    let e = half_extent;
    directx::orthographic(-e, e, -e, e, 0.0, SHADOW_DEPTH) * view
}

/// The hall's shadow map: drawn once, as only the fixed parts of the hall
/// cast into it.
#[derive(Debug, Clone, Copy)]
struct HallShadow {
    /// World to the map's clip space.
    view_proj: DMat4,
    /// Width and height of the map, in metres.
    size: DVec2,
}

impl HallShadow {
    /// An orthographic box along the light that holds the whole hall.
    fn new() -> Self {
        let sun = sun_direction();
        let (low, high) =
            (DVec3::new(HALL.start, 0.0, -HALL.half_width), DVec3::new(HALL.end, HALL.ridge_height(), HALL.half_width));
        let centre = (low + high) / 2.0;
        let reach = (high - low).length() / 2.0;
        let view = look_at_mat4(centre + sun * reach, centre, DVec3::X);
        let corners = (0..8).map(|i| {
            let pick = |bit: usize, axis: usize| if i & bit == 0 { low[axis] } else { high[axis] };
            view.transform_point3(DVec3::new(pick(1, 0), pick(2, 1), pick(4, 2)))
        });
        let (min, max) =
            corners.fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)));
        // The view looks down -Z, so depth runs from -max.z to -min.z.
        let projection = directx::orthographic(min.x, max.x, min.y, max.y, -max.z, -min.z);
        HallShadow { view_proj: projection * view, size: (max - min).truncate() }
    }
}

/// One overlay line as the line shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct LineInstance {
    from_width: [f32; 4],
    to: [f32; 4],
    colour: [f32; 4],
}

impl LineInstance {
    const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

    fn new(line: &OverlayLine, width_scale: f32) -> Self {
        LineInstance {
            from_width: line.from.as_vec3().extend(line.width as f32 * width_scale).to_array(),
            to: line.to.as_vec3().extend(0.0).to_array(),
            colour: [line.colour.r as f32, line.colour.g as f32, line.colour.b as f32, 1.0],
        }
    }
}

/// A vertex buffer and how many vertices or instances it holds.
#[derive(Debug)]
struct VertexBuffer {
    buffer: wgpu::Buffer,
    count: u32,
}

impl VertexBuffer {
    fn new<T: Pod>(gpu: &Gpu, label: &str, items: &[T]) -> Self {
        // wgpu rejects empty slices of a buffer, so an empty list still gets
        // a few bytes; `count` stays 0 and nothing is drawn.
        let bytes: &[u8] = bytemuck::cast_slice(items);
        let contents = if bytes.is_empty() { &[0; wgpu::COPY_BUFFER_ALIGNMENT as usize][..] } else { bytes };
        // Written through the queue, not mapped at creation: Chromium refuses
        // mapped buffers of more than a few kilobytes on its CPU adapter.
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: contents.len() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&buffer, 0, contents);
        VertexBuffer { buffer, count: items.len() as u32 }
    }

    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass, vertices_per_instance: Option<u32>) {
        if self.count == 0 {
            return;
        }
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        match vertices_per_instance {
            None => pass.draw(0..self.count, 0..1),
            Some(vertices) => pass.draw(0..vertices, 0..self.count),
        }
    }
}

/// The GPU mesh of the plane last drawn, rebuilt when the plane changes.
#[derive(Debug)]
struct PaperCache {
    geometry: PlaneGeometry,
    exaggeration: Exaggeration,
    /// Kept while only the shape changes, since it is the slow part.
    stacking: Stacking,
    vertices: VertexBuffer,
    bounds: Option<Bounds>,
}

impl PaperCache {
    /// The mesh of `geometry` at `exaggeration`: `cache` if it shows that,
    /// else a new one, which reuses the stacking of `cache` if it fits.
    fn update(cache: Option<PaperCache>, gpu: &Gpu, geometry: &PlaneGeometry, exaggeration: Exaggeration) -> Self {
        match cache {
            Some(cache) if cache.exaggeration == exaggeration && cache.geometry == *geometry => cache,
            cache => {
                let stacking = match cache {
                    Some(cache) if cache.stacking.fits(geometry, exaggeration) => cache.stacking,
                    _ => Stacking::analyse(geometry, exaggeration),
                };
                let mesh = PaperMesh::with_stacking(geometry, exaggeration, &stacking);
                PaperCache {
                    geometry: geometry.clone(),
                    exaggeration,
                    stacking,
                    vertices: VertexBuffer::new(gpu, "paper", &mesh.vertices),
                    bounds: Bounds::around(&mesh.vertices),
                }
            }
        }
    }
}

/// The ghost drawn in every scene until it is cleared.
#[derive(Debug)]
struct GhostCache {
    mesh: PaperCache,
    pose: Pose,
    /// Linear RGB and the opacity.
    fill: [f32; 4],
    outline: [f32; 4],
}

/// Render targets that depend on the output size.
#[derive(Debug)]
struct Targets {
    size: [u32; 2],
    /// The multisampled scene, if the GPU can multisample the HDR format.
    multisampled: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    /// The resolved HDR scene that the present pass tone maps.
    hdr: wgpu::TextureView,
    present_group: wgpu::BindGroup,
}

#[derive(Debug)]
struct Pipelines {
    paper_shadow: wgpu::RenderPipeline,
    hall_shadow: wgpu::RenderPipeline,
    hall: wgpu::RenderPipeline,
    paper: wgpu::RenderPipeline,
    ghost: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    present: wgpu::RenderPipeline,
    /// Present into a [`SceneTexture`], applying the sRGB curve itself.
    present_encoded: wgpu::RenderPipeline,
}

/// Draws a [`Scene`] into a window surface or an image. Holds all GPU state:
/// pipelines, the hall mesh, the cached paper mesh and the render targets.
pub struct Renderer {
    output_format: wgpu::TextureFormat,
    hdr_format: wgpu::TextureFormat,
    /// The samples per pixel the GPU can give the scene.
    max_samples: u32,
    quality: Quality,
    frame_layout: wgpu::BindGroupLayout,
    shading_layout: wgpu::BindGroupLayout,
    frame_uniform: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    shading_group: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    hall_shadow: HallShadow,
    present_layout: wgpu::BindGroupLayout,
    pipelines: Pipelines,
    hall: VertexBuffer,
    /// The parts of the hall that cast shadows: arches and purlins.
    hall_casters: VertexBuffer,
    /// The workbench, drawn and casting in [`Setting::Workbench`].
    bench: VertexBuffer,
    setting: Setting,
    paper: Option<PaperCache>,
    ghost: Option<GhostCache>,
    lines: VertexBuffer,
    /// The targets of the last sizes drawn, the current one first.
    targets: Vec<Targets>,
    egui: egui_wgpu::Renderer,
    present_sampler: wgpu::Sampler,
    max_pixels_per_point: f32,
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer")
            .field("output_format", &self.output_format)
            .field("hdr_format", &self.hdr_format)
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
        let device = &gpu.device;
        let (hdr_format, max_samples) = scene_target(gpu.adapter());

        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shading_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shading"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let present_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("present"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let frame_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_uniform.as_entire_binding() }],
        });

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
            layout: &shading_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&shadow_sampler) },
            ],
        });

        let layouts = Layouts { frame: &frame_layout, shading: &shading_layout, present: &present_layout };
        let quality = Quality::default();
        let samples = if quality.multisamples() { max_samples } else { 1 };
        let pipelines = create_pipelines(device, &layouts, output_format, hdr_format, samples);
        let hall_mesh = hall::hall_mesh(&HALL);
        let hall_casters = hall::casters(&hall_mesh);

        Renderer {
            output_format,
            hdr_format,
            max_samples,
            quality,
            frame_layout,
            shading_layout,
            frame_uniform,
            frame_group,
            shading_group,
            shadow_view,
            hall_shadow: HallShadow::new(),
            present_layout,
            pipelines,
            hall: VertexBuffer::new(gpu, "hall", &hall_mesh),
            hall_casters: VertexBuffer::new(gpu, "hall casters", &hall_casters),
            bench: VertexBuffer::new(gpu, "workbench", &hall::bench_mesh(&BENCH)),
            setting: Setting::default(),
            paper: None,
            ghost: None,
            lines: VertexBuffer::new::<LineInstance>(gpu, "overlay lines", &[]),
            targets: Vec::new(),
            egui: egui_wgpu::Renderer::new(device, output_format, egui_wgpu::RendererOptions::default()),
            present_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("present"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            max_pixels_per_point: Self::DEFAULT_MAX_PIXELS_PER_POINT,
        }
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
        let layouts =
            Layouts { frame: &self.frame_layout, shading: &self.shading_layout, present: &self.present_layout };
        // Only the sample count needs new pipelines; the rest is uniform.
        let samples = self.samples();
        self.pipelines = create_pipelines(&gpu.device, &layouts, self.output_format, self.hdr_format, samples);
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
        self.ghost = ghost.map(|ghost| {
            let Ghost { plane, fill, outline, opacity } = ghost;
            let rgb = |c: Colour, alpha: f64| [c.r as f32, c.g as f32, c.b as f32, alpha.clamp(0.0, 1.0) as f32];
            GhostCache {
                mesh: PaperCache::update(previous, gpu, plane.geometry, plane.exaggeration),
                pose: plane.pose,
                fill: rgb(fill, opacity),
                outline: rgb(outline, 1.0),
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
    /// fitted into `view_rect`, the interface on top. Skips the frame quietly
    /// when the window cannot take one, for example while minimised.
    pub fn render_to_surface(
        &mut self,
        gpu: &Gpu,
        surface: &mut WindowSurface,
        scene: &Scene,
        view_rect: ViewRect,
        ui: Option<UiFrame>,
    ) {
        let mut ui = ui;
        // egui sends each texture change only once, so apply it even when
        // the surface has no frame for us; otherwise the panel loses its font.
        let freed = ui.as_mut().map(|ui| self.upload_textures(gpu, &mut ui.textures_delta)).unwrap_or_default();
        if let Some(frame) = surface.acquire(gpu) {
            let view = frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor { format: Some(surface.format()), ..Default::default() });
            let output = Output { view: &view, size: surface.size(), encoding: Encoding::Hardware };
            self.draw(gpu, scene, view_rect, output, ui.as_ref());
            gpu.queue.present(frame);
        }
        for id in &freed {
            self.egui.free_texture(id);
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

    /// Draws one frame into an image of `size` pixels.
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
        use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb};
        let mut ui = ui;
        // As for a window: textures change only once, so apply them first.
        let freed = ui.as_mut().map(|ui| self.upload_textures(gpu, &mut ui.textures_delta)).unwrap_or_default();
        let swap_red_blue = match self.output_format {
            Rgba8Unorm | Rgba8UnormSrgb => false,
            Bgra8Unorm | Bgra8UnormSrgb => true,
            other => return Err(crate::ImageError::UnreadableFormat(other)),
        };
        let [width, height] = size.map(|side| side.max(1));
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
        let output = Output { view: &view, size: [width, height], encoding: Encoding::Hardware };
        self.draw(gpu, scene, view_rect, output, ui.as_ref());
        for id in &freed {
            self.egui.free_texture(id);
        }
        let mut pixels = read_back(gpu, &texture)?;
        if swap_red_blue {
            pixels.chunks_exact_mut(4).for_each(|pixel| pixel.swap(0, 2));
        }
        Ok(crate::RgbaImage::new(width, height, pixels).expect("four bytes per pixel by construction"))
    }

    /// A texture of `size` pixels that egui can show, each side at least 1
    /// and at most [`Gpu::max_texture_side`]. It holds nothing until
    /// [`Renderer::render_to_texture`] draws into it.
    pub fn create_scene_texture(&mut self, gpu: &Gpu, size: [u32; 2]) -> SceneTexture {
        let [width, height] = size.map(|side| side.clamp(1, gpu.max_texture_side()));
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
        SceneTexture { id, texture, view }
    }

    /// Draws `scene` into `texture`, which egui then shows. The camera's
    /// view fills the texture; the scene's resolution follows the texture's
    /// size and the [`Quality`], not [`Renderer::set_max_pixels_per_point`].
    /// Call it before the frame that shows the texture is drawn: both go to
    /// the GPU in order.
    pub fn render_to_texture(&mut self, gpu: &Gpu, scene: &Scene, texture: &SceneTexture) {
        let output = Output { view: &texture.view, size: texture.size(), encoding: Encoding::Shader };
        self.draw(gpu, scene, ViewRect::FULL, output, None);
    }

    /// Frees `texture`: egui no longer knows its id, and the GPU memory is
    /// released.
    pub fn free_scene_texture(&mut self, texture: SceneTexture) {
        self.egui.free_texture(&texture.id);
        texture.texture.destroy();
    }

    /// The pixels of a scene texture, read back. For tests only: the
    /// browser cannot wait for them.
    #[cfg(test)]
    pub(crate) fn read_scene_texture(&self, gpu: &Gpu, texture: &SceneTexture) -> crate::RgbaImage {
        let [width, height] = texture.size();
        let pixels = read_back(gpu, &texture.texture).expect("readback works");
        crate::RgbaImage::new(width, height, pixels).expect("four bytes per pixel")
    }

    /// True if egui can show `id` through this renderer.
    #[cfg(test)]
    pub(crate) fn knows_texture(&self, id: egui::TextureId) -> bool {
        self.egui.texture(&id).is_some()
    }

    pub(crate) fn draw(&mut self, gpu: &Gpu, scene: &Scene, view_rect: ViewRect, output: Output, ui: Option<&UiFrame>) {
        if let Some(plane) = &scene.plane {
            self.update_paper(gpu, plane);
        }
        let size = output.size;
        let scene_size = self.scene_size(size, ui.map_or(1.0, |ui| ui.pixels_per_point));
        // Line widths are given in output pixels.
        self.update_lines(gpu, scene.overlay, scene_size[0] as f32 / size[0].max(1) as f32);
        self.update_targets(gpu, scene_size);
        let paper = scene.plane.and(self.paper.as_ref());
        let uniform = FrameUniform::new(self, scene, view_rect, scene_size);
        gpu.queue.write_buffer(&self.frame_uniform, 0, bytemuck::bytes_of(&uniform));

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
        self.paper = Some(PaperCache::update(self.paper.take(), gpu, plane.geometry, plane.exaggeration));
    }

    fn update_lines(&mut self, gpu: &Gpu, lines: &[OverlayLine], width_scale: f32) {
        let instances: Vec<LineInstance> = lines.iter().map(|line| LineInstance::new(line, width_scale)).collect();
        let capacity = self.lines.buffer.size() as usize / std::mem::size_of::<LineInstance>();
        if instances.len() > capacity {
            let mut grown = instances.clone();
            grown.resize(instances.len().next_power_of_two(), LineInstance::zeroed());
            self.lines = VertexBuffer::new(gpu, "overlay lines", &grown);
        } else if !instances.is_empty() {
            gpu.queue.write_buffer(&self.lines.buffer, 0, bytemuck::cast_slice(&instances));
        }
        self.lines.count = instances.len() as u32;
    }

    /// Puts the targets for `size` first, made anew if none are kept.
    fn update_targets(&mut self, gpu: &Gpu, size: [u32; 2]) {
        if let Some(index) = self.targets.iter().position(|targets| targets.size == size) {
            let targets = self.targets.remove(index);
            self.targets.insert(0, targets);
            return;
        }
        let device = &gpu.device;
        let extent = wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
        let target = |label: &str, format: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let hdr = target("hdr", self.hdr_format, 1, wgpu::TextureUsages::TEXTURE_BINDING);
        let samples = self.samples();
        let multisampled =
            (samples > 1).then(|| target("hdr multisampled", self.hdr_format, samples, wgpu::TextureUsages::empty()));
        let depth = target("depth", DEPTH_FORMAT, samples, wgpu::TextureUsages::empty());
        let present_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present"),
            layout: &self.present_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&hdr) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.present_sampler) },
            ],
        });
        self.targets.insert(0, Targets { size, multisampled, depth, hdr, present_group });
        self.targets.truncate(KEPT_TARGETS);
    }

    fn targets(&self) -> &Targets {
        self.targets.first().expect("update_targets runs before every pass")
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
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_viewport(0.0, 0.0, SHADOW_ATLAS_SIZE as f32, HALL_SHADOW_HEIGHT as f32, 0.0, 1.0);
        pass.set_pipeline(&self.pipelines.hall_shadow);
        self.hall_casters.draw(&mut pass, None);
        if self.setting == Setting::Workbench {
            self.bench.draw(&mut pass, None);
        }
        if let Some(paper) = paper {
            let side = PLANE_SHADOW_SIZE as f32;
            pass.set_viewport(0.0, HALL_SHADOW_HEIGHT as f32, side, side, 0.0, 1.0);
            pass.set_pipeline(&self.pipelines.paper_shadow);
            paper.vertices.draw(&mut pass, None);
        }
    }

    /// Pass 2: hall, paper, ghost and overlay lines into the HDR target. A
    /// multisampled target resolves at the end of the pass and is not
    /// stored, nor is the depth: on tiled GPUs, as in phones, they then never
    /// leave the chip.
    fn scene_pass(&self, encoder: &mut wgpu::CommandEncoder, paper: Option<&PaperCache>) {
        let targets = self.targets();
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
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(1, &self.shading_group, &[]);
        pass.set_pipeline(&self.pipelines.hall);
        self.hall.draw(&mut pass, None);
        if self.setting == Setting::Workbench {
            self.bench.draw(&mut pass, None);
        }
        if let Some(paper) = paper {
            pass.set_pipeline(&self.pipelines.paper);
            paper.vertices.draw(&mut pass, None);
        }
        // Translucent, so after everything it shows.
        if let Some(ghost) = &self.ghost {
            pass.set_pipeline(&self.pipelines.ghost);
            ghost.mesh.vertices.draw(&mut pass, None);
        }
        // Last, tested against the scene's depth but not writing it.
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
        pass.set_bind_group(0, &self.targets().present_group, &[]);
        pass.draw(0..3, 0..1);
        if let Some((ui, screen)) = ui {
            self.egui.render(&mut pass, &ui.primitives, screen);
        }
    }
}

/// The pixels of a texture with four bytes per pixel, row by row. Waits for
/// the GPU, which the browser does not allow.
#[cfg(not(target_arch = "wasm32"))]
fn read_back(gpu: &Gpu, texture: &wgpu::Texture) -> Result<Vec<u8>, crate::ImageError> {
    let (width, height) = (texture.width(), texture.height());
    let extent = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    // Rows in a copy must start at multiples of 256 bytes.
    let row_bytes = width * 4;
    let padded_row = row_bytes.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("image readback"),
        size: u64::from(padded_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded_row), rows_per_image: None },
        },
        extent,
    );
    gpu.queue.submit([encoder.finish()]);

    let (sender, receiver) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
        // The receiver waits below, so a failed send cannot happen.
        let _ = sender.send(result);
    });
    let readback = |message: String| crate::ImageError::Readback(message);
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| readback(e.to_string()))?;
    receiver.recv().map_err(|e| readback(e.to_string()))?.map_err(|e| readback(e.to_string()))?;

    let mapped = buffer.slice(..).get_mapped_range().map_err(|e| readback(e.to_string()))?;
    let pixels: Vec<u8> =
        mapped.chunks_exact(padded_row as usize).flat_map(|row| &row[..row_bytes as usize]).copied().collect();
    drop(mapped);
    buffer.unmap();
    Ok(pixels)
}

/// The HDR format and sample count for the scene. WebGL2 without the float
/// render extension can neither draw nor multisample half floats. The
/// fallback stores 8 bits with the sRGB curve, which spends them where the
/// eye sees differences, so dark wood does not band. The scene shaders apply
/// the exposure, so only highlights that tone mapping compresses clip.
fn scene_target(adapter: &wgpu::Adapter) -> (wgpu::TextureFormat, u32) {
    let hdr = wgpu::TextureFormat::Rgba16Float;
    let needed = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let format = if adapter.get_texture_format_features(hdr).allowed_usages.contains(needed) {
        hdr
    } else {
        wgpu::TextureFormat::Rgba8UnormSrgb
    };
    let colour = adapter.get_texture_format_features(format).flags;
    let depth = adapter.get_texture_format_features(DEPTH_FORMAT).flags;
    let multisample = colour.sample_count_supported(SCENE_SAMPLES)
        && colour.contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE)
        && depth.sample_count_supported(SCENE_SAMPLES);
    (format, if multisample { SCENE_SAMPLES } else { 1 })
}

struct Layouts<'a> {
    frame: &'a wgpu::BindGroupLayout,
    shading: &'a wgpu::BindGroupLayout,
    present: &'a wgpu::BindGroupLayout,
}

fn create_pipelines(
    device: &wgpu::Device,
    layouts: &Layouts,
    output_format: wgpu::TextureFormat,
    hdr_format: wgpu::TextureFormat,
    samples: u32,
) -> Pipelines {
    let paper_module = Shader::Paper.create_module(device);
    let hall_module = Shader::Hall.create_module(device);
    let lines_module = Shader::Lines.create_module(device);
    let present_module = Shader::Present.create_module(device);

    let layout = |label: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: groups,
            immediate_size: 0,
        })
    };
    let frame_only = layout("frame only", &[Some(layouts.frame)]);
    let scene = layout("scene", &[Some(layouts.frame), Some(layouts.shading)]);
    let present = layout("present", &[Some(layouts.present)]);

    let paper_buffer = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<PaperVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &PaperVertex::ATTRIBUTES,
    };
    let hall_buffer = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<HallVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &HallVertex::ATTRIBUTES,
    };
    let line_buffer = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<LineInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &LineInstance::ATTRIBUTES,
    };
    let scene_depth = |write: bool, compare: wgpu::CompareFunction| wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    };

    let pipeline = |spec: PipelineSpec| {
        let buffers: Vec<Option<wgpu::VertexBufferLayout>> = spec.buffer.into_iter().map(Some).collect();
        let targets: Vec<Option<wgpu::ColorTargetState>> = spec
            .target
            .into_iter()
            .map(|format| {
                Some(wgpu::ColorTargetState { format, blend: spec.blend, write_mask: wgpu::ColorWrites::ALL })
            })
            .collect();
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(spec.label),
            layout: Some(spec.layout),
            vertex: wgpu::VertexState {
                module: spec.module,
                entry_point: Some(spec.vertex_entry),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState { cull_mode: spec.cull, ..Default::default() },
            depth_stencil: spec.depth,
            multisample: wgpu::MultisampleState { count: spec.samples, ..Default::default() },
            fragment: spec.target.map(|_| wgpu::FragmentState {
                module: spec.module,
                entry_point: Some(spec.fragment_entry),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    };

    Pipelines {
        paper_shadow: pipeline(PipelineSpec {
            label: "paper shadow",
            layout: &frame_only,
            module: &paper_module,
            vertex_entry: "vs_shadow",
            fragment_entry: "fs_main",
            buffer: Some(paper_buffer.clone()),
            target: None,
            depth: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                // Slope bias keeps the paper from shadowing itself where it
                // lies at a grazing angle to the light.
                bias: wgpu::DepthBiasState { constant: 0, slope_scale: 1.5, clamp: 0.0 },
            }),
            samples: 1,
            // Both faces cast, so thin edges do not leak light.
            cull: None,
            blend: None,
        }),
        hall_shadow: pipeline(PipelineSpec {
            label: "hall shadow",
            layout: &frame_only,
            module: &hall_module,
            vertex_entry: "vs_shadow",
            fragment_entry: "fs_main",
            buffer: Some(hall_buffer.clone()),
            target: None,
            depth: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState { constant: 0, slope_scale: 1.5, clamp: 0.0 },
            }),
            samples: 1,
            cull: None,
            blend: None,
        }),
        hall: pipeline(PipelineSpec {
            label: "hall",
            layout: &scene,
            module: &hall_module,
            vertex_entry: "vs_main",
            fragment_entry: "fs_main",
            buffer: Some(hall_buffer),
            target: Some(hdr_format),
            depth: Some(scene_depth(true, wgpu::CompareFunction::Greater)),
            samples,
            cull: Some(wgpu::Face::Back),
            blend: None,
        }),
        paper: pipeline(PipelineSpec {
            label: "paper",
            layout: &scene,
            module: &paper_module,
            vertex_entry: "vs_main",
            fragment_entry: "fs_main",
            buffer: Some(paper_buffer.clone()),
            target: Some(hdr_format),
            depth: Some(scene_depth(true, wgpu::CompareFunction::Greater)),
            samples,
            cull: Some(wgpu::Face::Back),
            blend: None,
        }),
        ghost: pipeline(PipelineSpec {
            label: "ghost",
            layout: &frame_only,
            module: &paper_module,
            vertex_entry: "vs_ghost",
            fragment_entry: "fs_ghost",
            buffer: Some(paper_buffer),
            target: Some(hdr_format),
            // Hidden by what lies in front, hiding nothing itself.
            depth: Some(scene_depth(false, wgpu::CompareFunction::GreaterEqual)),
            samples,
            cull: Some(wgpu::Face::Back),
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
        }),
        lines: pipeline(PipelineSpec {
            label: "overlay lines",
            layout: &frame_only,
            module: &lines_module,
            vertex_entry: "vs_main",
            fragment_entry: "fs_main",
            buffer: Some(line_buffer),
            target: Some(hdr_format),
            depth: Some(scene_depth(false, wgpu::CompareFunction::GreaterEqual)),
            samples,
            cull: None,
            // The shader gives the soft edges and round caps as coverage.
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
        }),
        present: pipeline(PipelineSpec {
            label: "present",
            layout: &present,
            module: &present_module,
            vertex_entry: "vs_main",
            fragment_entry: "fs_main",
            buffer: None,
            target: Some(output_format),
            depth: None,
            samples: 1,
            cull: None,
            blend: None,
        }),
        present_encoded: pipeline(PipelineSpec {
            label: "present into a scene texture",
            layout: &present,
            module: &present_module,
            vertex_entry: "vs_main",
            fragment_entry: "fs_encoded",
            buffer: None,
            target: Some(SCENE_TEXTURE_FORMAT),
            depth: None,
            samples: 1,
            cull: None,
            blend: None,
        }),
    }
}

struct PipelineSpec<'a> {
    label: &'a str,
    layout: &'a wgpu::PipelineLayout,
    module: &'a wgpu::ShaderModule,
    vertex_entry: &'a str,
    /// Ignored for a depth-only pipeline.
    fragment_entry: &'a str,
    buffer: Option<wgpu::VertexBufferLayout<'a>>,
    /// Colour format, or `None` for a depth-only pipeline.
    target: Option<wgpu::TextureFormat>,
    depth: Option<wgpu::DepthStencilState>,
    samples: u32,
    cull: Option<wgpu::Face>,
    blend: Option<wgpu::BlendState>,
}
