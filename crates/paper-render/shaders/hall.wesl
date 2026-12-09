// The hall: oak parquet with inlaid distance marks, wooden walls and roof,
// glulam arches, skylights and a window at the far end. All patterns are
// procedural, in world coordinates.

import package::constants::{
    EXPOSURE,
    HALL_END,
    HALL_HALF_WIDTH,
    HALL_RIDGE_HEIGHT,
    HALL_START,
    MATERIAL_BEAM,
    MATERIAL_BENCH,
    MATERIAL_CEILING,
    MATERIAL_FLOOR,
    MATERIAL_MAT,
    MATERIAL_SKYLIGHT,
    MATERIAL_WALL,
    MATERIAL_WINDOW,
    MAT_CENTRE_X,
    MAT_CENTRE_Z,
    MAT_HALF_X,
    MAT_HALF_Z
};
import package::frame::frame;
import package::light::{
    SKYLIGHT_LINE,
    SUN_COLOUR,
    ambient,
    apply_haze,
    contact_shadow,
    hall_texel,
    hall_visibility,
    lamp_light,
    skylight,
    sun_visibility
};
import package::noise::{detail_fade, fbm, hash2};

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec3<f32>,
    @location(3) material: f32,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec3<f32>,
    @location(3) material: f32,
}

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip = frame.view_proj * vec4<f32>(in.position, 1.0);
    out.world = in.position;
    out.normal = in.normal;
    out.tangent = in.tangent;
    out.material = in.material;
    return out;
}

@vertex
fn vs_shadow(in: VertexIn) -> @builtin(position) vec4<f32> {
    return frame.hall_light_view_proj * vec4<f32>(in.position, 1.0);
}

const OAK_LIGHT: vec3<f32> = vec3<f32>(0.46, 0.30, 0.17);
const OAK_DARK: vec3<f32> = vec3<f32>(0.31, 0.19, 0.10);
const WALNUT: vec3<f32> = vec3<f32>(0.075, 0.045, 0.028);
const ACCENT: vec3<f32> = vec3<f32>(0.62, 0.16, 0.06);
const SPRUCE: vec3<f32> = vec3<f32>(0.55, 0.40, 0.25);
const GLULAM: vec3<f32> = vec3<f32>(0.50, 0.32, 0.16);
const PLASTER: vec3<f32> = vec3<f32>(0.62, 0.58, 0.52);
const BIRCH: vec3<f32> = vec3<f32>(0.56, 0.42, 0.27);
// A self-healing cutting mat: deep green with pale printed lines.
const MAT_GREEN: vec3<f32> = vec3<f32>(0.035, 0.085, 0.07);
const MAT_PRINT: vec3<f32> = vec3<f32>(0.58, 0.66, 0.56);
const SKY: vec3<f32> = vec3<f32>(3.4, 3.6, 4.0);

// Coverage, 0 to 1, of lines `width` wide that repeat every `period` along
// a coordinate `x` that changes by `blur` per pixel. Anti-aliased, and
// fading to the lines' average coverage once they get finer than a pixel, so
// that they neither shimmer nor form moire patterns in the distance.
fn grid_line(x: f32, period: f32, width: f32, blur: f32) -> f32 {
    let d = abs(fract(x / period + 0.5) - 0.5) * period;
    let w = max(width, blur);
    let sharp = (1.0 - smoothstep(0.5 * (w - blur), 0.5 * (w + blur), d)) * width / w;
    return mix(width / period, sharp, detail_fade(period, blur));
}

// Wood with grain along `along` and boards across `across`, both in metres.
fn boards(
    along: f32,
    across: f32,
    board_width: f32,
    base: vec3<f32>,
    along_blur: f32,
    across_blur: f32,
) -> vec3<f32> {
    // Each board has its own tone; far away the tones average out.
    let tone = (hash2(vec2<i32>(i32(floor(across / board_width)), 7)) - 0.5)
        * detail_fade(board_width, across_blur);
    let grain = fbm(vec2<f32>(along * 2.5 + tone * 40.0, across * 45.0));
    let streaks = detail_fade(0.03, max(along_blur, across_blur));
    let wood = base * (1.0 + 0.15 * tone) * (0.94 + 0.12 * grain * streaks);
    let seam = grid_line(across, board_width, 0.004, across_blur);
    return wood * (1.0 - 0.5 * seam);
}

// Distance marks: thin walnut lines every metre, wider every 5 m and 10 m,
// and the throw line at 0 in the accent colour.
fn floor_marks(world: vec3<f32>, blur: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    let metre = round(world.x);
    if metre < 0.0 || metre > HALL_END - 2.0 {
        return base;
    }
    let index = i32(metre);
    var width = 0.015;
    var reach = 1.5;
    if index % 10 == 0 {
        width = 0.05;
        reach = HALL_HALF_WIDTH - 1.0;
    } else if index % 5 == 0 {
        width = 0.03;
        reach = 4.0;
    }
    let across = 1.0 - smoothstep(reach - blur.z, reach + blur.z, abs(world.z));
    let coverage = grid_line(world.x, 1.0, width, blur.x) * across;
    var inlay = mix(base, WALNUT, 0.7);
    if index % 5 == 0 {
        inlay = WALNUT;
    }
    if index == 0 {
        inlay = ACCENT;
    }
    return mix(base, inlay, coverage);
}

fn parquet(world: vec3<f32>, blur: vec3<f32>) -> vec3<f32> {
    let plank_width = 0.12;
    let plank_length = 0.9;
    let row = floor(world.z / plank_width);
    let shift = hash2(vec2<i32>(i32(row), 3)) * plank_length;
    let along = world.x + shift;
    let plank = floor(along / plank_length);
    let tone = hash2(vec2<i32>(i32(row), i32(plank)));
    let grain = fbm(vec2<f32>(along * 3.0 + tone * 50.0, world.z * 60.0));
    let tone_fade = detail_fade(plank_width, max(blur.x, blur.z));
    var wood = mix(OAK_DARK, OAK_LIGHT, 0.6 + 0.4 * (tone - 0.5) * tone_fade);
    wood = wood * (0.9 + 0.2 * grain * detail_fade(0.02, max(blur.x, blur.z)));
    let seams = max(
            grid_line(world.z, plank_width, 0.0015, blur.z),
            grid_line(along, plank_length, 0.0015, blur.x),
        );
    wood = wood * (1.0 - 0.45 * seams);
    return floor_marks(world, blur, wood);
}

// The cutting mat's print: a centimetre grid, stronger every 5 cm, and two
// 45° lines from the near corners, inside a plain border. `p` is metres from
// the mat's middle along X and Z.
fn cutting_mat(p: vec2<f32>, blur: vec2<f32>) -> vec3<f32> {
    let half = vec2<f32>(MAT_HALF_X, MAT_HALF_Z);
    let q = p + half;
    let border = 0.015;
    let inside_x = step(border, q.x) * step(q.x, 2.0 * half.x - border);
    let inside_z = step(border, q.y) * step(q.y, 2.0 * half.y - border);
    let inside = inside_x * inside_z;
    let minor = max(grid_line(q.x, 0.01, 0.0005, blur.x), grid_line(q.y, 0.01, 0.0005, blur.y));
    let major = max(grid_line(q.x, 0.05, 0.001, blur.x), grid_line(q.y, 0.05, 0.001, blur.y));
    let diagonal_blur = length(blur);
    let rising = abs(q.x - q.y) * 0.70710678;
    let falling = abs(2.0 * half.x - q.x - q.y) * 0.70710678;
    let diagonals = 1.0
        - smoothstep(0.0004 - diagonal_blur, 0.0004 + diagonal_blur, min(rising, falling));
    let print = inside * max(max(0.22 * minor, 0.55 * major), 0.4 * diagonals);
    let mottle = 1.0 + 0.08 * (fbm(p * 90.0) - 0.5);
    return mix(MAT_GREEN * mottle, MAT_PRINT, print);
}

// Mullions over a bright pane. `u` and `v` are metres across the glass.
fn glazing(u: f32, v: f32, spacing: vec2<f32>, blur: vec2<f32>) -> vec3<f32> {
    let bars = max(grid_line(u, spacing.x, 0.08, blur.x), grid_line(v, spacing.y, 0.08, blur.y));
    return mix(SKY, vec3<f32>(0.05, 0.04, 0.035), bars);
}

// Stand-in for ambient occlusion where the floor meets the walls.
fn corner_shade(world: vec3<f32>) -> f32 {
    let to_wall = HALL_HALF_WIDTH - abs(world.z);
    let to_end = min(world.x - HALL_START, HALL_END - world.x);
    let gap = min(to_wall, to_end) + world.y * 0.6;
    return mix(0.55, 1.0, smoothstep(0.0, 2.5, gap));
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let normal = normalize(in.normal);
    let tangent = normalize(in.tangent);
    let along = dot(in.world, tangent);
    let across = dot(in.world, cross(normal, tangent));
    // Derivatives first, while control flow is still uniform.
    let blur = fwidth(in.world);
    let along_blur = fwidth(along);
    let across_blur = fwidth(across);
    let material = i32(round(in.material));

    var albedo = PLASTER;
    var emitted = vec3<f32>(0.0);
    var shine = 0.0;
    switch material {
        case MATERIAL_FLOOR {
            albedo = parquet(in.world, blur);
            shine = 1.0;
        }
        case MATERIAL_WALL {
            albedo = boards(along, across, 0.18, SPRUCE * 0.9, along_blur, across_blur);
        }
        case MATERIAL_CEILING {
            albedo = boards(along, across, 0.12, SPRUCE, along_blur, across_blur);
        }
        case MATERIAL_BEAM {
            // Glued laminations show as fine lines along the beam.
            let lamina = grid_line(across, 0.042, 0.003, across_blur);
            let grain = fbm(vec2<f32>(along * 2.0, across * 40.0));
            albedo = GLULAM * (1.0 - 0.25 * lamina)
                * (0.92 + 0.16 * grain * detail_fade(0.03, along_blur));
        }
        case MATERIAL_SKYLIGHT {
            albedo = vec3<f32>(0.0);
            emitted = glazing(
                    in.world.x,
                    across,
                    vec2<f32>(1.2, 1.3),
                    vec2<f32>(blur.x, across_blur),
                );
        }
        case MATERIAL_BENCH {
            // One sheet of plywood: boards 3 m wide, shifted so that their
            // seams lie beyond the top's edges.
            albedo = boards(along, across + 1.5, 3.0, BIRCH, along_blur, across_blur);
        }
        case MATERIAL_MAT {
            albedo = cutting_mat(in.world.xz - vec2<f32>(MAT_CENTRE_X, MAT_CENTRE_Z), blur.xz);
            shine = 0.4;
        }
        case MATERIAL_WINDOW {
            albedo = vec3<f32>(0.0);
            emitted = glazing(in.world.z, in.world.y, vec2<f32>(1.8, 2.2), blur.zy) * 0.8;
        }
        default { albedo = boards(along, across, 0.2, SPRUCE * 0.85, along_blur, across_blur); }
    }

    let sun = frame.sun_direction.xyz;
    let n_dot_l = max(dot(normal, sun), 0.0);
    // Each map's test point moves off the surface by a few of its texels.
    // Surfaces that face away from the sun skip the shadow maps.
    var direct = vec3<f32>(0.0);
    if n_dot_l > 0.0 {
        let plane_shadow = sun_visibility(in.world + normal * 2.0 * frame.shadow.y, in.clip.xy);
        let hall_shadow = hall_visibility(in.world + normal * 1.5 * hall_texel(), in.clip.xy);
        direct = SUN_COLOUR * n_dot_l * plane_shadow * hall_shadow;
    }
    let indirect = (ambient(normal) + skylight(in.world, normal)) * corner_shade(in.world)
        + lamp_light(in.world, normal);
    let diffuse = albedo * (direct + indirect)
        * (1.0 - contact_shadow(in.world, normal, in.clip.xy));

    // A faint sheen of the varnished floor toward the skylights.
    let to_eye = normalize(frame.camera_position.xyz - in.world);
    let to_ridge = normalize(vec3<f32>(0.0, HALL_RIDGE_HEIGHT - in.world.y, -in.world.z));
    let half_vector = normalize(to_eye + to_ridge);
    let sheen = shine * 0.06 * pow(max(dot(normal, half_vector), 0.0), 40.0) * SKYLIGHT_LINE;

    let colour = diffuse + sheen + emitted;
    return vec4<f32>(apply_haze(colour, in.world) * EXPOSURE, 1.0);
}
