//! GPU state and the passes: shadows, scene with the overlay lines, present.
//!
//! Everything here stays within WebGL2: no compute shaders, no storage
//! buffers, one colour target per pass.

use bytemuck::{Pod, Zeroable};
use glam::dcamera::rh::{proj::directx, view::look_at_mat4};
use glam::{DMat4, DVec4};
use paper_fold::PlaneGeometry;
use paper_geom::{DVec2, DVec3};

use crate::hall::{self, BENCH, HALL, HallVertex};
use crate::mesh::{FoldShading, Followed, MotionRows, PaperMesh, PaperVertex, Stacking};
use crate::shader::Shader;
use crate::{
    Colour, Exaggeration, FrameOutcome, Ghost, Gpu, OverlayLine, PlacedPlane, Pose, Quality, RenderError, Scene,
    Setting, ViewRect, WindowSurface,
};

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Side of the one depth texture that holds both shadow maps, in texels:
/// the largest WebGL2 allows. One texture rather than two keeps the shading
/// bind group small; with two depth textures in it, wgpu 30 on OpenGL read
/// each map in place of the other.
pub(crate) const SHADOW_ATLAS_SIZE: u32 = 2048;
/// The hall's shadow map: the top rows of the atlas, its full width. The
/// plane's levels take the rows below, the finest with its pad on both
/// sides.
pub(crate) const HALL_SHADOW_HEIGHT: u32 = SHADOW_ATLAS_SIZE - PLANE_SHADOW_SIZE - 2 * PLANE_SHADOW_PAD;
/// The plane's shadow map: a square below the hall's, at the left. The map
/// is fitted to the plane, so a 30 cm plane gets texels of about 0.4 mm.
pub(crate) const PLANE_SHADOW_SIZE: u32 = 1024;
/// The plane's shadow map is drawn this many times, each level with
/// [`PLANE_SHADOW_LEVEL_STEP`] times larger texels than the one before, side
/// by side in the atlas (see [`plane_shadow_level`]). A wide penumbra reads
/// a coarse level with the same few comparisons a narrow one reads a fine
/// level with: soft without noise. Five levels span texels from 0.4 mm to
/// 11 cm for a plane of 30 cm, so its penumbra keeps growing with the
/// height up to about 13 m (D33).
pub(crate) const PLANE_SHADOW_LEVELS: u32 = 5;
pub(crate) const PLANE_SHADOW_LEVEL_STEP: u32 = 4;
/// Texels of empty map around each level of the plane's map, so that a
/// receiver just outside the box the plane is drawn in still gets its share
/// of the blur: the widest filter, 3 × 3 comparisons that each mix four
/// texels, reaches two texels past its point, and a lookup stays half a
/// texel inside its part of the atlas.
pub(crate) const PLANE_SHADOW_PAD: u32 = 3;
/// Texels along a side of the coarsest level of the plane's map.
const PLANE_SHADOW_COARSEST: u32 = plane_shadow_level(PLANE_SHADOW_LEVELS - 1).1;
/// Half the side of the plane's shadow map over the radius of the plane:
/// room for the snap of the map to the texels of its coarsest level, which
/// moves the plane off the map's middle by up to half such a texel. With
/// `n` texels on a side of that level, half a texel is `1/n` of the half
/// side, so the plane fits when the half side is `n / (n - 1)` radii.
const PLANE_SHADOW_MARGIN: f64 = PLANE_SHADOW_COARSEST as f64 / (PLANE_SHADOW_COARSEST as f64 - 1.0);
const _: () = assert!(PLANE_SHADOW_COARSEST >= 2, "the coarsest level needs room around the plane");
const _: () = assert!(
    plane_shadow_level(PLANE_SHADOW_LEVELS - 1).0 + PLANE_SHADOW_COARSEST + 2 * PLANE_SHADOW_PAD <= SHADOW_ATLAS_SIZE,
    "the plane's levels fit beside each other in the atlas"
);
/// Depth of the plane shadow map's box along the light, in metres. Deep
/// enough to reach the floor from a plane under the ridge.
pub(crate) const SHADOW_DEPTH: f64 = 40.0;
/// The depth in the plane's shadow map at which the middle of the plane
/// lies: near the light's end of the box, because all that receives the
/// plane's shadow lies behind the plane.
pub(crate) const SHADOW_FOCUS: f64 = 0.1;
/// Width of the plane's penumbra per metre between plane and receiver: tight
/// on the paper and under a plane that lies, soft under one in flight.
pub(crate) const SHADOW_SOFTNESS: f64 = 0.018;
const SCENE_SAMPLES: u32 = 4;
/// The panels whose motions fit the frame uniform, from which the vertex
/// shader reads them: 256 motions of 48 bytes and the frame stay below the
/// 16 KiB that WebGL2 grants a uniform buffer. The mesh of a plane with more
/// panels is moved here, not by the shader (see [`PaperCache`]).
pub(crate) const MOTION_ROOM: u32 = 256;
/// Bytes of render targets kept for pictures (images and scene textures)
/// besides the targets in use, so that drawing the pictures of a gallery or
/// a magnified view between the frames of a window does not create targets
/// anew each time. 64 MiB hold four sizes of 512 pixels square at
/// [`Quality::High`]. A window's targets do not count: it keeps the one
/// size it has.
const PICTURE_TARGET_BUDGET: u64 = 64 << 20;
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
pub fn sun_direction() -> DVec3 {
    DVec3::new(-0.8, 1.0, -0.6).normalize()
}

/// A picture of a scene that stays on the GPU, where egui shows it without
/// reading it back: hand [`SceneTexture::id`] to an `egui::Image`. This is
/// how the browser, where reading pixels back is asynchronous, gets pictures
/// for a gallery, and how a magnified view of the scene is drawn in a panel.
///
/// [`Renderer::create_scene_texture`] makes one and [`Renderer::render_to_texture`]
/// draws into it as often as needed. Dropping it frees its memory on the
/// GPU, and egui forgets its id when the renderer is next used. The renderer
/// that made it draws it; egui shows it only through that renderer.
#[derive(Debug)]
pub struct SceneTexture {
    id: egui::TextureId,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// Tells the renderer that made this texture that its id is free.
    released: std::sync::mpsc::Sender<egui::TextureId>,
}

impl Drop for SceneTexture {
    fn drop(&mut self) {
        self.texture.destroy();
        // A renderer that is gone has freed the id with everything else.
        let _ = self.released.send(self.id);
    }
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

/// Whose frame is drawn, which decides how long its render targets are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// A frame of the window: the targets of the size it had before are
    /// freed at once.
    Window,
    /// An image or a scene texture: kept within [`PICTURE_TARGET_BUDGET`].
    Picture,
}

/// Where a frame is drawn to.
pub(crate) struct Output<'a> {
    pub view: &'a wgpu::TextureView,
    pub size: [u32; 2],
    pub encoding: Encoding,
    pub purpose: Purpose,
}

/// The egui output of one frame, drawn on top of the scene.
#[derive(Debug)]
pub struct UiFrame {
    pub primitives: Vec<egui::ClippedPrimitive>,
    pub textures_delta: egui::TexturesDelta,
    pub pixels_per_point: f32,
}

/// The per-frame uniform. Matches `Frame` in `shaders/frame.wesl` up to its
/// motions, which a [`FrameBlock`] holds behind it.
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
    /// Half the side of the plane's shadow map, its finest texel, and the
    /// side of a texel of the hall's shadow map on the floor, in metres.
    shadow: [f32; 4],
    /// The axis-aligned box around the plane in the world: its middle and
    /// half its size, for the blob below it. The fourth number of the middle
    /// is 1 with a plane and 0 without.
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
        let origin = plane_model.w_axis.truncate();
        let (focus, half_extent) = plane_shadow_box(centre, origin, bounds.map_or(0.0, Bounds::radius));
        let matrix = |m: DMat4| m.as_mat4().to_cols_array_2d();
        let vector = |v: DVec3| v.as_vec3().extend(0.0).to_array();
        FrameUniform {
            view_proj: matrix(scene.camera.view_projection_in(view_rect, width / height)),
            light_view_proj: matrix(light_view_projection(focus, half_extent)),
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
                hall_shadow.texel as f32,
                0.0,
            ],
            plane_centre: centre.as_vec3().extend(if bounds.is_some() { 1.0 } else { 0.0 }).to_array(),
            plane_half: vector(half),
            lamp: BENCH.lamp.as_vec3().extend(if *setting == Setting::Workbench { 1.0 } else { 0.0 }).to_array(),
            ghost_model: matrix(ghost.map_or(DMat4::IDENTITY, |ghost| model(ghost.pose))),
            ghost_fill: ghost.map_or([0.0; 4], |ghost| ghost.fill),
            ghost_outline: ghost.map_or([0.0; 4], |ghost| ghost.outline),
            quality: {
                let [plane, hall] = quality.uniform();
                [plane, hall, if renderer.scene_colour == SceneColour::Display { 1.0 } else { 0.0 }, 0.0]
            },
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
    fn around(mut points: impl Iterator<Item = DVec3>) -> Option<Self> {
        let first = points.next()?;
        Some(points.fold(Bounds { min: first, max: first }, |b, p| Bounds { min: b.min.min(p), max: b.max.max(p) }))
    }

    /// The radius of the ball around the box, whatever its pose.
    fn radius(self) -> f64 {
        (self.max - self.min).length() / 2.0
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
/// at depth [`SHADOW_FOCUS`].
fn light_view_projection(focus: DVec3, half_extent: f64) -> DMat4 {
    let sun = sun_direction();
    let eye = focus + sun * SHADOW_DEPTH * SHADOW_FOCUS;
    // The light never shines along X, so X serves as "up".
    let view = look_at_mat4(eye, focus, DVec3::X);
    let e = half_extent;
    directx::orthographic(-e, e, -e, e, 0.0, SHADOW_DEPTH) * view
}

/// The focus and the half side of the plane's shadow map for a plane in a
/// ball of `radius` around `centre`, whose frame has its origin at `origin`.
///
/// The side takes one of a few sizes per doubling, and the focus is the
/// point nearest to `centre` on a grid of the coarsest level's texels across
/// the light that moves with the plane. So the plane keeps its place on
/// the texels of every level while it flies, and while a fold turns, as long
/// as its middle stays on the same texel of the coarsest level; its shadow
/// keeps its size and darkness and its edge does not crawl (D33). On a grid
/// fixed in the hall, a plane slid across the few texels of the coarse
/// levels that cover it, and the shadow of a high plane grew and shrank by
/// whole texels from frame to frame.
fn plane_shadow_box(centre: DVec3, origin: DVec3, radius: f64) -> (DVec3, f64) {
    const SIZES_PER_DOUBLING: f64 = 8.0;
    let wanted = (radius * PLANE_SHADOW_MARGIN).max(1e-3);
    let step = 2.0_f64.powf(wanted.log2().floor()) / SIZES_PER_DOUBLING;
    let half_extent = (wanted / step).ceil() * step;
    let texel = 2.0 * half_extent / f64::from(PLANE_SHADOW_COARSEST);
    // The two directions across the light, as the map's view has them.
    let view = look_at_mat4(sun_direction(), DVec3::ZERO, DVec3::X);
    let across = [view.row(0).truncate(), view.row(1).truncate()];
    let from_origin = centre - origin;
    // From the nearest point of the grid: at most half a texel. The grid's
    // points lie half a texel off the origin, so a plane whose box is
    // centred on its origin has its middle on the middle of a texel of the
    // coarsest level, and darkens that texel at least.
    let off_grid: DVec3 =
        across.iter().map(|axis| axis * (from_origin.dot(*axis).rem_euclid(texel) - texel / 2.0)).sum();
    (centre - off_grid, half_extent)
}

/// Where level `level` of the plane's shadow map lies in the atlas: the x of
/// the left edge of its part, and the side of the map in that part, in
/// texels. Every part starts at the row [`HALL_SHADOW_HEIGHT`] and holds
/// its map [`PLANE_SHADOW_PAD`] texels inside its edges. `light.wesl` has
/// the same rule.
pub(crate) const fn plane_shadow_level(level: u32) -> (u32, u32) {
    let mut left = 0;
    let mut before = 0;
    while before < level {
        left += PLANE_SHADOW_SIZE / PLANE_SHADOW_LEVEL_STEP.pow(before) + 2 * PLANE_SHADOW_PAD;
        before += 1;
    }
    (left, PLANE_SHADOW_SIZE / PLANE_SHADOW_LEVEL_STEP.pow(level))
}

/// The hall's shadow map: fixed, as only the fixed parts of the hall cast
/// into it, though the shadow pass draws it again each frame (D67).
#[derive(Debug, Clone, Copy)]
struct HallShadow {
    /// World to the map's clip space.
    view_proj: DMat4,
    /// The side of a texel on the floor, in metres.
    texel: f64,
}

impl HallShadow {
    /// A box along the light that holds the whole hall, with texels that are
    /// square on the floor (D67).
    ///
    /// The map's picture plane is the floor, not a plane across the light:
    /// each point goes along the light down to the floor, and where it lands
    /// gives its place in the map. So a texel covers a square of floor, the
    /// shadows of the arches are as sharp along the hall as across it, and
    /// the hall's long side lies on the map's long side. The depth is the
    /// distance along the light, as in any shadow map.
    fn new() -> Self {
        let sun = sun_direction();
        // To the floor's x and z where the light through a point lands, and
        // the point's height toward the light.
        let along_light = DMat4::from_cols(
            DVec4::new(1.0, 0.0, sun.x, 0.0),
            DVec4::new(-sun.x / sun.y, -sun.z / sun.y, sun.y, 0.0),
            DVec4::new(0.0, 1.0, sun.z, 0.0),
            DVec4::W,
        );
        let (low, high) =
            (DVec3::new(HALL.start, 0.0, -HALL.half_width), DVec3::new(HALL.end, HALL.ridge_height(), HALL.half_width));
        let corners = (0..8).map(|i| {
            let pick = |bit: usize, axis: usize| if i & bit == 0 { low[axis] } else { high[axis] };
            along_light.transform_point3(DVec3::new(pick(1, 0), pick(2, 1), pick(4, 2)))
        });
        let (min, max) =
            corners.fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)));
        // One texel for both sides of the map: the larger one the two need.
        let texels = DVec2::new(f64::from(SHADOW_ATLAS_SIZE), f64::from(HALL_SHADOW_HEIGHT));
        let texel = ((max - min).truncate() / texels).max_element();
        let (middle, half) = ((min + max).truncate() / 2.0, texels * texel / 2.0);
        // As if looking down -Z: the depth runs from -max.z, nearest to the
        // light, to -min.z.
        let (from, to) = (middle - half, middle + half);
        let projection = directx::orthographic(from.x, to.x, from.y, to.y, -max.z, -min.z);
        HallShadow { view_proj: projection * along_light, texel }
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
        let bytes: &[u8] = bytemuck::cast_slice(items);
        let mut buffer = VertexBuffer { buffer: Self::with_room(gpu, label, bytes.len() as u64), count: 0 };
        buffer.set(gpu, label, items);
        buffer
    }

    /// An empty buffer that holds `bytes` bytes.
    fn with_room(gpu: &Gpu, label: &str, bytes: u64) -> wgpu::Buffer {
        // Written through the queue, not mapped at creation: Chromium refuses
        // mapped buffers of more than a few kilobytes on its CPU adapter.
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            // wgpu rejects empty slices of a buffer, so an empty list still
            // gets a few bytes; `count` stays 0 and nothing is drawn.
            size: bytes.max(wgpu::COPY_BUFFER_ALIGNMENT),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Puts `items` into the buffer. If they do not fit, a larger buffer
    /// takes its place, with room to grow; returns true then.
    fn set<T: Pod>(&mut self, gpu: &Gpu, label: &str, items: &[T]) -> bool {
        let bytes: &[u8] = bytemuck::cast_slice(items);
        let grown = bytes.len() as u64 > self.buffer.size();
        if grown {
            self.buffer = Self::with_room(gpu, label, (bytes.len() as u64).next_power_of_two());
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.buffer, 0, bytes);
        }
        self.count = items.len() as u32;
        grown
    }

    /// Writes `items` over the ones from index `first` on; returns the bytes
    /// written.
    fn patch<T: Pod>(&self, gpu: &Gpu, first: usize, items: &[T]) -> u64 {
        let offset = (first * std::mem::size_of::<T>()) as u64;
        let bytes: &[u8] = bytemuck::cast_slice(items);
        gpu.queue.write_buffer(&self.buffer, offset, bytes);
        bytes.len() as u64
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

/// What the renderer has spent on paper meshes since it was made. A plane
/// that only moves, or whose folds only turn, adds nothing after its first
/// frame; a test or a diagnostic view can check that.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaperWork {
    /// Times the layers of a plane were analysed: the slow part, needed when
    /// the panels or the way they lie on each other change.
    pub analyses: u32,
    /// Times every vertex of a mesh was made anew.
    pub meshes: u32,
    /// Buffers created on the GPU.
    pub allocations: u32,
    /// Bytes written into the vertex buffers of paper meshes. While a fold
    /// turns, a frame writes the joints around it and the shading of the
    /// faces beside it.
    pub vertex_bytes: u64,
}

/// What a paper mesh needs from the renderer to reach the GPU.
struct PaperContext<'a> {
    gpu: &'a Gpu,
    frame_layout: &'a wgpu::BindGroupLayout,
    work: &'a mut PaperWork,
}

/// The uniform block `Frame` on the GPU, group 0 of every scene pipeline:
/// the [`FrameUniform`], then the motions of one mesh's panels,
/// [`MOTION_ROOM`] of them. Each paper mesh has its own block and is drawn
/// with it; the renderer has one more for what is no paper.
#[derive(Debug)]
struct FrameBlock {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl FrameBlock {
    const FRAME_BYTES: u64 = std::mem::size_of::<FrameUniform>() as u64;

    fn new(gpu: &Gpu, layout: &wgpu::BindGroupLayout) -> Self {
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame and panel motions"),
            size: Self::FRAME_BYTES + u64::from(MOTION_ROOM) * std::mem::size_of::<MotionRows>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame and panel motions"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        FrameBlock { buffer, group }
    }

    fn write_frame(&self, gpu: &Gpu, frame: &FrameUniform) {
        gpu.queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(frame));
    }

    /// Writes `motions`, at most [`MOTION_ROOM`].
    fn write_motions(&self, gpu: &Gpu, motions: &[MotionRows]) {
        gpu.queue.write_buffer(&self.buffer, Self::FRAME_BYTES, bytemuck::cast_slice(motions));
    }
}

/// The mesh of the plane last drawn, here and on the GPU. It follows the
/// plane while its panels only move; when the panels or the way they lie on
/// each other change, it is made anew in the buffers it has.
///
/// The vertex shader moves each vertex with its panel. A plane with more
/// panels than [`MOTION_ROOM`] gets its vertices moved here and written
/// whole whenever a panel moves, which still saves making the mesh anew.
#[derive(Debug)]
struct PaperCache {
    geometry: PlaneGeometry,
    exaggeration: Exaggeration,
    /// Kept while only the shape changes, since it is the slow part.
    stacking: Stacking,
    mesh: PaperMesh,
    buffers: PaperBuffers,
    /// The frame uniform this mesh is drawn with: it holds the motions.
    block: FrameBlock,
    bounds: Option<Bounds>,
}

/// The two vertex buffers of a paper mesh: [`PaperMesh::vertices`] and
/// [`PaperMesh::shading`], drawn together.
#[derive(Debug)]
struct PaperBuffers {
    vertices: VertexBuffer,
    shading: VertexBuffer,
}

impl PaperBuffers {
    fn new(on: &mut PaperContext, mesh: &PaperMesh) -> Self {
        on.work.allocations += 2;
        on.work.vertex_bytes += mesh_bytes(mesh);
        PaperBuffers {
            vertices: VertexBuffer::new(on.gpu, "paper", &mesh.vertices),
            shading: VertexBuffer::new(on.gpu, "paper shading", &mesh.shading),
        }
    }

    /// Writes all of `mesh`; a buffer it does not fit is made anew.
    fn set(&mut self, on: &mut PaperContext, mesh: &PaperMesh) {
        on.work.allocations += u32::from(self.vertices.set(on.gpu, "paper", &mesh.vertices));
        on.work.allocations += u32::from(self.shading.set(on.gpu, "paper shading", &mesh.shading));
        on.work.vertex_bytes += mesh_bytes(mesh);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass) {
        if self.vertices.count == 0 {
            return;
        }
        pass.set_vertex_buffer(0, self.vertices.buffer.slice(..));
        pass.set_vertex_buffer(1, self.shading.buffer.slice(..));
        pass.draw(0..self.vertices.count, 0..1);
    }
}

/// The bytes of both vertex buffers of `mesh`.
fn mesh_bytes(mesh: &PaperMesh) -> u64 {
    (std::mem::size_of_val(mesh.vertices.as_slice()) + std::mem::size_of_val(mesh.shading.as_slice())) as u64
}

impl PaperCache {
    /// The mesh of `geometry` at `exaggeration`: `cache` if it shows that.
    /// Else `cache` brought to it, with as little work as the change needs.
    fn update(
        cache: Option<PaperCache>,
        on: &mut PaperContext,
        geometry: &PlaneGeometry,
        exaggeration: Exaggeration,
    ) -> Self {
        let moved_by_shader = |mesh: &PaperMesh| mesh.panels() <= MOTION_ROOM as usize;
        let mut cache = match cache {
            Some(cache) if cache.exaggeration == exaggeration && cache.geometry == *geometry => return cache,
            Some(mut cache) if cache.stacking.fits(geometry, exaggeration) => {
                match cache.mesh.follow(geometry, exaggeration, &cache.stacking) {
                    Followed::Patched { vertices, shading } => {
                        let (mesh, buffers) = (&cache.mesh, &cache.buffers);
                        // Without room for the motions every vertex is
                        // written below.
                        if moved_by_shader(mesh) {
                            for range in vertices {
                                on.work.vertex_bytes +=
                                    buffers.vertices.patch(on.gpu, range.start, &mesh.vertices[range]);
                            }
                        }
                        for range in shading {
                            on.work.vertex_bytes += buffers.shading.patch(on.gpu, range.start, &mesh.shading[range]);
                        }
                    }
                    Followed::Rebuilt => {
                        on.work.meshes += 1;
                        cache.buffers.set(on, &cache.mesh);
                    }
                }
                cache
            }
            cache => {
                on.work.analyses += 1;
                on.work.meshes += 1;
                let stacking = Stacking::analyse(geometry, exaggeration);
                let mesh = PaperMesh::with_stacking(geometry, exaggeration, &stacking);
                // The buffers of the mesh before serve again; they grow if
                // they must.
                let (buffers, block) = match cache {
                    Some(PaperCache { mut buffers, block, .. }) => {
                        buffers.set(on, &mesh);
                        (buffers, block)
                    }
                    None => {
                        on.work.allocations += 1;
                        (PaperBuffers::new(on, &mesh), FrameBlock::new(on.gpu, on.frame_layout))
                    }
                };
                PaperCache { geometry: geometry.clone(), exaggeration, stacking, mesh, buffers, block, bounds: None }
            }
        };
        if moved_by_shader(&cache.mesh) {
            cache.block.write_motions(on.gpu, &cache.mesh.motions().collect::<Vec<_>>());
        } else {
            let moved = cache.mesh.moved_vertices();
            on.work.allocations += u32::from(cache.buffers.vertices.set(on.gpu, "paper", &moved));
            on.work.vertex_bytes += std::mem::size_of_val(moved.as_slice()) as u64;
            cache.block.write_motions(on.gpu, &[[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]]);
        }
        PaperCache {
            geometry: geometry.clone(),
            exaggeration,
            bounds: Bounds::around(cache.mesh.box_corners()),
            ..cache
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
    /// The memory the targets take on the GPU.
    bytes: u64,
    /// True once a frame of the window has used them.
    window: bool,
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
    scene_colour: SceneColour,
    /// The samples per pixel the GPU can give the scene.
    max_samples: u32,
    quality: Quality,
    frame_layout: wgpu::BindGroupLayout,
    shading_layout: wgpu::BindGroupLayout,
    /// The frame uniform for what is no paper; its motions are never read.
    frame: FrameBlock,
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
    paper_work: PaperWork,
    ghost: Option<GhostCache>,
    lines: VertexBuffer,
    /// The targets of the last sizes drawn, the current one first.
    targets: Vec<Targets>,
    egui: egui_wgpu::Renderer,
    /// The ids of scene textures that were dropped, and the end that each
    /// scene texture gets a copy of.
    released: std::sync::mpsc::Receiver<egui::TextureId>,
    release: std::sync::mpsc::Sender<egui::TextureId>,
    present_sampler: wgpu::Sampler,
    max_pixels_per_point: f32,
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

        let frame = FrameBlock::new(gpu, &frame_layout);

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
        let pipelines = create_pipelines(device, &layouts, output_format, scene_colour, samples);
        let hall_mesh = hall::hall_mesh(&HALL);
        let hall_casters = hall::casters(&hall_mesh);
        let (release, released) = std::sync::mpsc::channel();

        Renderer {
            output_format,
            scene_colour,
            max_samples,
            quality,
            frame_layout,
            shading_layout,
            frame,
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
            paper_work: PaperWork::default(),
            ghost: None,
            lines: VertexBuffer::new::<LineInstance>(gpu, "overlay lines", &[]),
            targets: Vec::new(),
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
        self.pipelines = create_pipelines(&gpu.device, &layouts, self.output_format, self.scene_colour, samples);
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
        let mut on = PaperContext { gpu, frame_layout: &self.frame_layout, work: &mut self.paper_work };
        self.ghost = ghost.map(|ghost| {
            let Ghost { plane, fill, outline, opacity } = ghost;
            let rgb = |c: Colour, alpha: f64| [c.r as f32, c.g as f32, c.b as f32, alpha.clamp(0.0, 1.0) as f32];
            GhostCache {
                mesh: PaperCache::update(previous, &mut on, plane.geometry, plane.exaggeration),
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
        let mut pixels = read_back(gpu, &texture).map_err(|error| gpu.take_error().map_or(error, ImageError::Gpu))?;
        if swap_red_blue {
            pixels.chunks_exact_mut(4).for_each(|pixel| pixel.swap(0, 2));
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
        self.targets.iter().map(|targets| (targets.size, targets.bytes)).collect()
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
        self.update_targets(gpu, scene_size, output.purpose);
        let paper = scene.plane.and(self.paper.as_ref());
        let uniform = FrameUniform::new(self, scene, view_rect, scene_size);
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
        let mut on = PaperContext { gpu, frame_layout: &self.frame_layout, work: &mut self.paper_work };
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

    /// Puts the targets for `size` first, made anew if none are kept, and
    /// frees the targets that are no longer worth their memory.
    fn update_targets(&mut self, gpu: &Gpu, size: [u32; 2], purpose: Purpose) {
        let window = purpose == Purpose::Window;
        if window {
            // A window has one size: what it had before is of no use.
            self.targets.retain(|targets| !targets.window || targets.size == size);
        }
        let mut targets = match self.targets.iter().position(|targets| targets.size == size) {
            Some(index) => self.targets.remove(index),
            None => self.create_targets(gpu, size),
        };
        targets.window |= window;
        self.targets.insert(0, targets);
        // The pictures' targets beyond the budget go, the ones longest
        // unused first.
        let mut pictures = 0;
        let mut index = 0;
        self.targets.retain(|targets| {
            index += 1;
            if index == 1 || targets.window {
                return true;
            }
            pictures += targets.bytes;
            pictures <= PICTURE_TARGET_BUDGET
        });
    }

    fn create_targets(&self, gpu: &Gpu, size: [u32; 2]) -> Targets {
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
        let hdr = target("hdr", self.scene_colour.format(), 1, wgpu::TextureUsages::TEXTURE_BINDING);
        let samples = self.samples();
        let multisampled = (samples > 1)
            .then(|| target("hdr multisampled", self.scene_colour.format(), samples, wgpu::TextureUsages::empty()));
        let depth = target("depth", DEPTH_FORMAT, samples, wgpu::TextureUsages::empty());
        let present_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present"),
            layout: &self.present_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&hdr) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.present_sampler) },
            ],
        });
        let pixel = |format: wgpu::TextureFormat| u64::from(format.block_copy_size(None).unwrap_or(4));
        let colour_samples = if samples > 1 { u64::from(samples) + 1 } else { 1 };
        let bytes = u64::from(size[0])
            * u64::from(size[1])
            * (pixel(self.scene_colour.format()) * colour_samples + pixel(DEPTH_FORMAT) * u64::from(samples));
        Targets { size, bytes, window: false, multisampled, depth, hdr, present_group }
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
            for level in 0..PLANE_SHADOW_LEVELS {
                let (left, side) = plane_shadow_level(level);
                let [x, y] = [left, HALL_SHADOW_HEIGHT].map(|corner| (corner + PLANE_SHADOW_PAD) as f32);
                pass.set_viewport(x, y, side as f32, side as f32, 0.0, 1.0);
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

/// How the scene's own target, which the present pass reads, holds colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SceneColour {
    /// Half floats that hold the light itself, with the exposure applied.
    /// The present pass maps it to the display.
    Light,
    /// 8 bits with the sRGB curve, for WebGL2 without the float render
    /// extension, which can neither draw nor multisample half floats. The
    /// scene shaders write what the display shows, tone mapping included,
    /// and the present pass copies it: light brighter than 1 would be cut
    /// off in this target before the tone mapping could roll it off. The
    /// sRGB curve spends the 8 bits where the eye sees differences, so dark
    /// wood does not band.
    Display,
}

impl SceneColour {
    /// What `adapter` can draw into and read from.
    fn of(adapter: &wgpu::Adapter) -> Self {
        let needed = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        if adapter.get_texture_format_features(SceneColour::Light.format()).allowed_usages.contains(needed) {
            SceneColour::Light
        } else {
            SceneColour::Display
        }
    }

    fn format(self) -> wgpu::TextureFormat {
        match self {
            SceneColour::Light => wgpu::TextureFormat::Rgba16Float,
            SceneColour::Display => wgpu::TextureFormat::Rgba8UnormSrgb,
        }
    }

    /// The most samples per pixel `adapter` gives a target of this kind.
    fn max_samples(self, adapter: &wgpu::Adapter) -> u32 {
        let colour = adapter.get_texture_format_features(self.format()).flags;
        let depth = adapter.get_texture_format_features(DEPTH_FORMAT).flags;
        let multisample = colour.sample_count_supported(SCENE_SAMPLES)
            && colour.contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE)
            && depth.sample_count_supported(SCENE_SAMPLES);
        if multisample { SCENE_SAMPLES } else { 1 }
    }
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
    scene_colour: SceneColour,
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

    // The part of a vertex that is fixed, and the part the folds' angles set.
    let paper_buffers = [
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PaperVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &PaperVertex::ATTRIBUTES,
        },
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<FoldShading>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &FoldShading::ATTRIBUTES,
        },
    ];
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
        let buffers: Vec<Option<wgpu::VertexBufferLayout>> = spec.buffers.iter().cloned().map(Some).collect();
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
            buffers: &paper_buffers,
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
            buffers: std::slice::from_ref(&hall_buffer),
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
            buffers: std::slice::from_ref(&hall_buffer),
            target: Some(scene_colour.format()),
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
            buffers: &paper_buffers,
            target: Some(scene_colour.format()),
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
            buffers: &paper_buffers,
            target: Some(scene_colour.format()),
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
            buffers: std::slice::from_ref(&line_buffer),
            target: Some(scene_colour.format()),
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
            fragment_entry: match scene_colour {
                SceneColour::Light => "fs_main",
                SceneColour::Display => "fs_copy",
            },
            buffers: &[],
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
            fragment_entry: match scene_colour {
                SceneColour::Light => "fs_encoded",
                SceneColour::Display => "fs_copy_encoded",
            },
            buffers: &[],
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
    buffers: &'a [wgpu::VertexBufferLayout<'a>],
    /// Colour format, or `None` for a depth-only pipeline.
    target: Option<wgpu::TextureFormat>,
    depth: Option<wgpu::DepthStencilState>,
    samples: u32,
    cull: Option<wgpu::Face>,
    blend: Option<wgpu::BlendState>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a world point falls in the hall's shadow map: texels from the
    /// map's corner, and the depth.
    fn in_hall_map(point: DVec3) -> DVec3 {
        let clip = HallShadow::new().view_proj.project_point3(point);
        let texels = DVec2::new(f64::from(SHADOW_ATLAS_SIZE), f64::from(HALL_SHADOW_HEIGHT));
        ((clip.truncate() * DVec2::new(0.5, -0.5) + 0.5) * texels).extend(clip.z)
    }

    /// A texel of the hall's map covers a square of floor no wider than
    /// 7 cm, the same along the hall and across it (D67), and the map holds
    /// every corner of the hall.
    #[test]
    fn the_hall_map_has_square_texels_on_the_floor() {
        let on_floor = DVec3::new(30.0, 0.0, 4.0);
        let texels_per_metre = |step: DVec3| (in_hall_map(on_floor + step) - in_hall_map(on_floor)).truncate().length();
        let (along, across) = (1.0 / texels_per_metre(DVec3::X), 1.0 / texels_per_metre(DVec3::Z));
        assert!((along - across).abs() < 1e-9 * along, "texels of {along:.4} m along and {across:.4} m across");
        assert!(along <= 0.07, "texels of {along:.4} m");
        assert!(
            (along - HallShadow::new().texel).abs() < 1e-9,
            "the frame tells the shaders {}",
            HallShadow::new().texel
        );
        let size = DVec2::new(f64::from(SHADOW_ATLAS_SIZE), f64::from(HALL_SHADOW_HEIGHT));
        for corner in 0..8 {
            let pick = |bit: usize, low: f64, high: f64| if corner & bit == 0 { low } else { high };
            let point = DVec3::new(
                pick(1, HALL.start, HALL.end),
                pick(2, 0.0, HALL.ridge_height()),
                pick(4, -HALL.half_width, HALL.half_width),
            );
            let at = in_hall_map(point);
            // The map is fitted to these corners: some lie on its border.
            let inside = at.truncate().cmpge(DVec2::splat(-1e-9)).all()
                && at.truncate().cmple(size + 1e-9).all()
                && (-1e-9..=1.0 + 1e-9).contains(&at.z);
            assert!(inside, "the corner {point} lies at {at} in the map");
        }
    }
}
