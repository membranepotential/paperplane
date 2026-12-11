//! The uniform block `Frame` that every scene pipeline reads at group 0:
//! what [`FrameUniform`] holds and how a scene fills it, with what it takes
//! from the renderer ([`FrameContext`]), and the [`FrameBlock`] on the GPU
//! with the motions of one mesh's panels behind it. Its layout matches
//! `shaders/frame.wesl`.

use bytemuck::{Pod, Zeroable};
use glam::DMat4;
use paper_geom::DVec3;

use crate::hall::BENCH;
use crate::mesh::{MotionRows, Shown};
use crate::{Gpu, Pose, Quality, Scene, Setting, ViewRect};

use super::pipelines::SceneColour;
use super::shadow::{HallShadow, PLANE_SHADOW_SIZE, light_view_projection, plane_shadow_box, sun_direction};

/// The panels whose motions fit the frame uniform, from which the vertex
/// shader reads them: 256 motions of 48 bytes and the frame stay below the
/// 16 KiB that WebGL2 grants a uniform buffer. The mesh of a plane with more
/// panels is moved here, not by the shader (see [`PaperCache`]).
///
/// [`PaperCache`]: super::paper::PaperCache
pub(crate) const MOTION_ROOM: u32 = 256;

/// The box around the paper mesh in the plane's frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bounds {
    min: DVec3,
    max: DVec3,
}

impl Bounds {
    pub(super) fn around(mut points: impl Iterator<Item = DVec3>) -> Option<Self> {
        let first = points.next()?;
        Some(points.fold(Bounds { min: first, max: first }, |b, p| Bounds { min: b.min.min(p), max: b.max.max(p) }))
    }

    /// The radius of the ball around the box, whatever its pose.
    pub(super) fn radius(self) -> f64 {
        (self.max - self.min).length() / 2.0
    }

    /// The middle and the half size of the axis-aligned box around this box
    /// placed by `model`.
    pub(super) fn in_world(self, model: &DMat4) -> (DVec3, DVec3) {
        let centre = model.transform_point3((self.min + self.max) / 2.0);
        let half = (self.max - self.min) / 2.0;
        // Each world axis gathers the absolute shares of the box's axes.
        let axes = [model.x_axis.truncate(), model.y_axis.truncate(), model.z_axis.truncate()];
        let world_half = axes.iter().zip(half.to_array()).map(|(axis, h)| axis.abs() * h).sum();
        (centre, world_half)
    }
}

/// How the ghost shows: where it lies, and its fill and outline in linear
/// RGB with the opacity.
#[derive(Debug, Clone, Copy)]
pub(super) struct GhostLook {
    pub(super) pose: Pose,
    pub(super) fill: [f32; 4],
    pub(super) outline: [f32; 4],
}

/// What the frame uniform takes from the renderer besides the scene.
pub(super) struct FrameContext<'a> {
    pub(super) hall_shadow: &'a HallShadow,
    pub(super) setting: Setting,
    pub(super) quality: Quality,
    pub(super) scene_colour: SceneColour,
    /// The box around the plane's paper mesh; `None` without a plane.
    pub(super) plane: Option<Bounds>,
    pub(super) ghost: Option<&'a GhostLook>,
    /// Draw the share of the sun that the plane lets through instead of the
    /// picture ([`Renderer::show_plane_shadow_only`](super::Renderer)).
    pub(super) plane_shadow_only: bool,
}

/// The per-frame uniform. Matches `Frame` in `shaders/frame.wesl` up to its
/// motions, which a [`FrameBlock`] holds behind it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(super) struct FrameUniform {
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
    /// side of a texel of the hall's shadow map on the floor, in metres; 1
    /// to draw the plane's shadow alone, else 0.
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
    /// The sides of the shadow filters of the plane and the hall
    /// ([`Quality::shadow_filter`](crate::Quality::shadow_filter)), and 1 when
    /// the scene target holds what the display shows (`SceneColour::Display`).
    quality: [f32; 4],
}

impl FrameUniform {
    /// For `scene` drawn at `size` pixels by a renderer that tells
    /// `context`, after it has updated the plane's mesh.
    pub(super) fn new(context: &FrameContext, scene: &Scene, view_rect: ViewRect, size: [u32; 2]) -> Self {
        let FrameContext { hall_shadow, setting, quality, scene_colour, plane: bounds, ghost, plane_shadow_only } =
            *context;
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
                let shown = Shown::new(plane.geometry.paper().thickness.metres(), plane.exaggeration);
                [shown.thickness() as f32, shown.band() as f32, 0.0, 0.0]
            }),
            hall_light_view_proj: matrix(hall_shadow.view_proj),
            shadow: [
                half_extent as f32,
                (2.0 * half_extent / f64::from(PLANE_SHADOW_SIZE)) as f32,
                hall_shadow.texel as f32,
                if plane_shadow_only { 1.0 } else { 0.0 },
            ],
            plane_centre: centre.as_vec3().extend(if bounds.is_some() { 1.0 } else { 0.0 }).to_array(),
            plane_half: vector(half),
            lamp: BENCH.lamp.as_vec3().extend(if setting == Setting::Workbench { 1.0 } else { 0.0 }).to_array(),
            ghost_model: matrix(ghost.map_or(DMat4::IDENTITY, |ghost| model(ghost.pose))),
            ghost_fill: ghost.map_or([0.0; 4], |ghost| ghost.fill),
            ghost_outline: ghost.map_or([0.0; 4], |ghost| ghost.outline),
            quality: {
                let side = quality.shadow_filter().side();
                [side, side, if scene_colour == SceneColour::Display { 1.0 } else { 0.0 }, 0.0]
            },
        }
    }
}

/// The uniform block `Frame` on the GPU, group 0 of every scene pipeline:
/// the [`FrameUniform`], then the motions of one mesh's panels,
/// [`MOTION_ROOM`] of them. Each paper mesh has its own block and is drawn
/// with it; the renderer has one more for what is no paper.
#[derive(Debug)]
pub(super) struct FrameBlock {
    buffer: wgpu::Buffer,
    pub(super) group: wgpu::BindGroup,
}

impl FrameBlock {
    const FRAME_BYTES: u64 = std::mem::size_of::<FrameUniform>() as u64;

    pub(super) fn new(gpu: &Gpu, layout: &wgpu::BindGroupLayout) -> Self {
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

    pub(super) fn write_frame(&self, gpu: &Gpu, frame: &FrameUniform) {
        gpu.queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(frame));
    }

    /// Writes `motions`, at most [`MOTION_ROOM`].
    pub(super) fn write_motions(&self, gpu: &Gpu, motions: &[MotionRows]) {
        gpu.queue.write_buffer(&self.buffer, Self::FRAME_BYTES, bytemuck::cast_slice(motions));
    }
}
