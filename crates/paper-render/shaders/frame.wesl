// The per-frame uniform, shared by every scene and overlay shader. Matches
// `FrameUniform` in `src/renderer/frame.rs`, with the motions behind it.

import package::constants::Motions;
import package::display::{pbr_neutral, pbr_neutral_inverse, vignette};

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
    // x: half the side of the plane's shadow map, y: a texel of its finest
    // level; z: the side of a texel of the hall's shadow map on the floor;
    // all in metres. w: 1 to draw the plane's shadow alone, for a test
    // (`plane_shadow_only`), else 0.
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
    // x, y: the comparisons along one side of the square a shadow is filtered
    // over, for the plane's shadow and the hall's, as the renderer's
    // `Quality` sets them. z: 1 if the scene's target holds the colours the
    // display shows (`SceneColour::Display`), 0 if it holds the light.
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

// What a scene shader writes for the light `light`, exposure applied, at the
// pixel `pixel` of the target. A target that holds light takes it as it is;
// the present pass maps it to the display. A target that holds display
// colours gets that mapping here.
fn scene_colour(light: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    if frame.quality.z == 0.0 {
        return light;
    }
    return pbr_neutral(max(light * vignette(pixel * frame.viewport.zw), vec3<f32>(0.0)));
}

// Whether the scene shaders draw the share of the sun that the plane lets
// reach each point, as a grey shown as given, instead of the picture: the
// check of the plane's shadow against rays cast on the CPU.
fn plane_shadow_only() -> bool {
    return frame.shadow.w != 0.0;
}

// What an overlay shader writes for a colour that shows on screen as given:
// in a target that holds light, the light that the present pass maps to it.
fn overlay_colour(shown: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    if frame.quality.z != 0.0 {
        return shown;
    }
    return pbr_neutral_inverse(shown) / vignette(pixel * frame.viewport.zw);
}
