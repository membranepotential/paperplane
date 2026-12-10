// Tone mapping from the HDR scene to the output. The scene shaders have
// applied the exposure already. A window's or an image's view is sRGB, so
// the hardware applies the sRGB curve on write (`fs_main`); a scene texture
// for egui is not, so `fs_encoded` applies it.

import package::display::{pbr_neutral, srgb_encode, vignette};

@group(0) @binding(0)
var hdr: texture_2d<f32>;
@group(0) @binding(1)
var hdr_sampler: sampler;

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    // 0 to 1 across the output, from the top left corner.
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    // One triangle that covers the whole screen.
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: VertexOut;
    out.clip = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(corner.x, 1.0 - corner.y);
    return out;
}

// The tone-mapped colour, linear.
fn shown(uv: vec2<f32>) -> vec3<f32> {
    // The scene may have fewer pixels than the output (the resolution cap);
    // the linear filter scales it up. At equal sizes it reads texel centres.
    let colour = textureSampleLevel(hdr, hdr_sampler, uv, 0.0).rgb;
    // A soft vignette keeps the eye in the middle of the picture.
    return pbr_neutral(max(colour * vignette(uv), vec3<f32>(0.0)));
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(shown(in.uv), 1.0);
}

@fragment
fn fs_encoded(in: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(srgb_encode(shown(in.uv)), 1.0);
}

// For a scene target that holds what the display shows already
// (`SceneColour::Display` in `src/renderer/pipelines.rs`): the copy, scaled like
// `shown`.
@fragment
fn fs_copy(in: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSampleLevel(hdr, hdr_sampler, in.uv, 0.0).rgb, 1.0);
}

@fragment
fn fs_copy_encoded(in: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(srgb_encode(textureSampleLevel(hdr, hdr_sampler, in.uv, 0.0).rgb), 1.0);
}
