// Overlay lines: segments of constant pixel width with round caps and soft
// edges. One instance per segment; six vertices per instance make a quad
// around the segment, one pixel larger than the line on every side. A
// segment whose ends coincide draws a dot as wide as the line.
//
// The colour shows on screen as given: the fragment undoes the tone mapping
// and the vignette of the present pass.

import package::constants::CAMERA_NEAR;
import package::display::{pbr_neutral_inverse, vignette};
import package::frame::frame;

struct LineIn {
    @location(0) from_width: vec4<f32>,
    @location(1) to: vec4<f32>,
    @location(2) colour: vec4<f32>,
}

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec4<f32>,
    // The fragment's place in pixels, x along the segment from its start and
    // y across it, times the clip w, and the clip w in z. Dividing by z
    // after interpolation gives a quantity linear on screen; WebGL2 has no
    // `@interpolate(linear)`.
    @location(1) local_w: vec3<f32>,
    // The segment's length and half the line's width, in pixels.
    @interpolate(flat)
    @location(2) size: vec2<f32>,
}

// Lines sit this fraction of their distance in front of what they are
// drawn on, so fold lines on the paper win the depth test.
const DEPTH_LIFT: f32 = 0.002;
// Room beyond the line's edge for its soft edge, in pixels.
const FRINGE: f32 = 1.0;

@vertex
fn vs_main(@builtin(vertex_index) index: u32, line: LineIn) -> LineOut {
    // Corner of the quad: which end, and which side of the line.
    var ends = array<f32, 6>(0.0, 1.0, 1.0, 0.0, 1.0, 0.0);
    var sides = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0);
    let end = ends[index];
    let side = sides[index];

    var a = frame.view_proj * vec4<f32>(line.from_width.xyz, 1.0);
    var b = frame.view_proj * vec4<f32>(line.to.xyz, 1.0);
    // The clip w is the distance in front of the camera. An end behind the
    // camera has no place on screen, so the segment is cut where it passes
    // the near plane, before anything is divided by w.
    var out: LineOut;
    if a.w < CAMERA_NEAR && b.w < CAMERA_NEAR {
        // Wholly behind the camera: a corner outside the clip volume.
        out.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        return out;
    }
    if a.w < CAMERA_NEAR {
        a = mix(a, b, (CAMERA_NEAR - a.w) / (b.w - a.w));
    } else if b.w < CAMERA_NEAR {
        b = mix(b, a, (CAMERA_NEAR - b.w) / (a.w - b.w));
    }
    // Pixels per unit of normalized device coordinates.
    let scale = 0.5 * frame.viewport.xy;
    let span = (b.xy / b.w - a.xy / a.w) * scale;
    let length_px = length(span);
    var along = vec2<f32>(1.0, 0.0);
    if length_px > 1e-4 {
        along = span / length_px;
    }
    let across = vec2<f32>(-along.y, along.x);
    let half_width = 0.5 * line.from_width.w;
    let reach = half_width + FRINGE;

    let clip = mix(a, b, end);
    let out_px = (2.0 * end - 1.0) * reach;
    let offset_px = along * out_px + across * side * reach;
    out.clip = vec4<f32>(clip.xy + offset_px / scale * clip.w, clip.z * (1.0 + DEPTH_LIFT), clip.w);
    out.colour = line.colour;
    let local = vec2<f32>(end * length_px + out_px, side * reach);
    out.local_w = vec3<f32>(local * clip.w, clip.w);
    out.size = vec2<f32>(length_px, half_width);
    return out;
}

@fragment
fn fs_main(in: LineOut) -> @location(0) vec4<f32> {
    let local = in.local_w.xy / in.local_w.z;
    // Distance in pixels to the segment.
    let nearest = vec2<f32>(clamp(local.x, 0.0, in.size.x), 0.0);
    let distance = length(local - nearest);
    let coverage = clamp(in.size.y + 0.5 - distance, 0.0, 1.0);
    let uv = in.clip.xy * frame.viewport.zw;
    let colour = pbr_neutral_inverse(in.colour.rgb) / vignette(uv);
    return vec4<f32>(colour, in.colour.a * coverage);
}
