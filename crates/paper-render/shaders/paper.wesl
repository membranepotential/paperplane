// The paper: matt, warm white, with fibre grain in paper coordinates and
// darker lines along creases.

import package::constants::{EXPOSURE, SURFACE_BACK, SURFACE_RIM};
import package::frame::frame;
import package::light::{SUN_COLOUR, ambient, apply_haze, skylight, sun_visibility};
import package::noise::{detail_fade, fbm};

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) paper: vec2<f32>,
    @location(3) edge_distance: f32,
    @location(4) crease: f32,
    @location(5) surface: f32,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) paper: vec2<f32>,
    @location(3) edge_distance: f32,
    @location(4) crease: f32,
    @location(5) surface: f32,
}

const FRONT_TINT: vec3<f32> = vec3<f32>(0.86, 0.83, 0.77);
// The back is a little cooler and greyer, as on real copy paper.
const BACK_TINT: vec3<f32> = vec3<f32>(0.79, 0.79, 0.77);
const RIM_TINT: vec3<f32> = vec3<f32>(0.74, 0.71, 0.65);
// How far light wraps around the terminator, imitating light that scatters
// inside the paper.
const WRAP: f32 = 0.5;
// Width of the dark line along a crease, in metres.
const CREASE_WIDTH: f32 = 0.0011;

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    let world = frame.plane_model * vec4<f32>(in.position, 1.0);
    var out: VertexOut;
    out.clip = frame.view_proj * world;
    out.world = world.xyz;
    out.normal = (frame.plane_model * vec4<f32>(in.normal, 0.0)).xyz;
    out.paper = in.paper;
    out.edge_distance = in.edge_distance;
    out.crease = in.crease;
    out.surface = in.surface;
    return out;
}

@vertex
fn vs_shadow(in: VertexIn) -> @builtin(position) vec4<f32> {
    return frame.light_view_proj * frame.plane_model * vec4<f32>(in.position, 1.0);
}

// Fibres along the paper's machine direction plus a coarser cloudiness.
fn grain(paper: vec2<f32>, footprint: f32) -> f32 {
    let fibres = fbm(paper * vec2<f32>(900.0, 2200.0)) - 0.5;
    let clouds = fbm(paper * 70.0) - 0.5;
    return 0.06 * fibres * detail_fade(1.0 / 900.0, footprint)
        + 0.05 * clouds * detail_fade(1.0 / 70.0, footprint);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // Derivatives first, while control flow is still uniform.
    let footprint = length(fwidth(in.paper));
    let edge_blur = fwidth(in.edge_distance);

    let normal = normalize(in.normal);
    var tint = FRONT_TINT;
    if in.surface > SURFACE_RIM - 0.5 {
        tint = RIM_TINT;
    } else if in.surface > SURFACE_BACK - 0.5 {
        tint = BACK_TINT;
    }
    var albedo = tint * (1.0 + grain(in.paper, footprint));

    // A crease is a thin dark line with a faint light ridge just beside it.
    let dark = 1.0 - smoothstep(0.0, CREASE_WIDTH + edge_blur, in.edge_distance);
    let ridge = smoothstep(CREASE_WIDTH, 1.6 * CREASE_WIDTH, in.edge_distance)
        * (1.0 - smoothstep(1.6 * CREASE_WIDTH, 2.6 * CREASE_WIDTH, in.edge_distance));
    let is_face = 1.0 - step(SURFACE_RIM - 0.5, in.surface);
    albedo = albedo * (1.0 - is_face * in.crease * (0.32 * dark - 0.06 * ridge));

    let sun = frame.sun_direction.xyz;
    let n_dot_l = dot(normal, sun);
    let diffuse = max((n_dot_l + WRAP) / (1.0 + WRAP), 0.0);
    // Light that comes through the sheet from behind.
    let through = max(-n_dot_l, 0.0) * 0.18;
    // Test a point a little toward the sun, past the sheet's own layers, so
    // the paper does not shadow itself where it only wraps light around.
    let visibility = sun_visibility(in.world + sun * 0.003, in.clip.xy);

    let light = SUN_COLOUR * visibility * (diffuse + through) + ambient(normal)
        + skylight(in.world, normal);
    let colour = albedo * light;
    return vec4<f32>(apply_haze(colour, in.world) * EXPOSURE, 1.0);
}
