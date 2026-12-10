// The per-frame uniform, shared by every scene and overlay shader. Matches
// `FrameUniform` in `src/renderer.rs`, with the motions behind it.

import package::constants::Motions;

struct Frame {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    // Plane frame to world. Rigid, so it also turns normals.
    plane_model: mat4x4<f32>,
    camera_position: vec4<f32>,
    // Unit vector toward the key light.
    sun_direction: vec4<f32>,
    // Width, height, 1 / width, 1 / height of the target in pixels.
    viewport: vec4<f32>,
    // The plane's paper: x the shown thickness, y the width of the darkened
    // band beside a layer lying on a face, both in metres.
    paper: vec4<f32>,
    // World to the clip space of the hall's shadow map.
    hall_light_view_proj: mat4x4<f32>,
    // x: half the side of the plane's shadow map, y: its texel; z, w: width
    // and height of the hall's shadow map. All in metres.
    shadow: vec4<f32>,
    // The box around the plane in the world, axis-aligned: its middle and
    // half its size (xyz). `plane_centre.w` is 1 with a plane, 0 without.
    plane_centre: vec4<f32>,
    plane_half: vec4<f32>,
    // The workbench's lamp: xyz its position, w its strength (0 when off).
    lamp: vec4<f32>,
    // The ghost's frame to world, its fill (rgb, w the opacity) and its
    // outline, as shown on screen.
    ghost_model: mat4x4<f32>,
    ghost_fill: vec4<f32>,
    ghost_outline: vec4<f32>,
    // Set by the renderer's `Quality`: x the comparisons per soft shadow of
    // the plane, y those of the hall, z 1 with haze and 0 without.
    quality: vec4<f32>,
    // One motion per panel of the paper mesh that is drawn with this
    // uniform: from where the panel's vertices lie to where the panel lies
    // now, in the frame of the plane (or the ghost). A fold that turns then
    // changes a few motions and no vertex (`PaperMesh::follow`). They are
    // part of this block and no block or texture of their own, because on
    // OpenGL 3.3 wgpu 30 gives every block and every texture of a shader
    // binding 0 (see the README).
    motions: Motions,
}

@group(0) @binding(0)
var<uniform> frame: Frame;
