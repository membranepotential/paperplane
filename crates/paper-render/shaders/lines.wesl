// Overlay lines as thin quads of constant pixel width. One instance per
// segment; six vertices per instance make the quad.

import package::constants::EXPOSURE;
import package::frame::frame;

struct LineIn {
    @location(0) from_width: vec4<f32>,
    @location(1) to: vec4<f32>,
    @location(2) colour: vec4<f32>,
}

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec4<f32>,
}

// Lines sit this fraction of their distance in front of what they are
// drawn on, so fold lines on the paper win the depth test.
const DEPTH_LIFT: f32 = 0.002;

@vertex
fn vs_main(@builtin(vertex_index) index: u32, line: LineIn) -> LineOut {
    // Corner of the quad: which end, and which side of the line.
    var ends = array<f32, 6>(0.0, 1.0, 1.0, 0.0, 1.0, 0.0);
    var sides = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0);
    let end = ends[index];
    let side = sides[index];

    let a = frame.view_proj * vec4<f32>(line.from_width.xyz, 1.0);
    let b = frame.view_proj * vec4<f32>(line.to.xyz, 1.0);
    let pixels = frame.viewport.xy;
    let a_screen = a.xy / a.w * pixels;
    let b_screen = b.xy / b.w * pixels;
    var direction = b_screen - a_screen;
    if dot(direction, direction) < 1e-6 {
        direction = vec2<f32>(1.0, 0.0);
    }
    let normal = normalize(vec2<f32>(-direction.y, direction.x));

    let clip = mix(a, b, end);
    // Screen offset of half the width; NDC spans two units per screen.
    let offset = normal * side * line.from_width.w / pixels * clip.w;
    var out: LineOut;
    out.clip = vec4<f32>(clip.xy + offset, clip.z * (1.0 + DEPTH_LIFT), clip.w);
    out.colour = line.colour;
    return out;
}

@fragment
fn fs_main(in: LineOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.colour.rgb * EXPOSURE, in.colour.a);
}
