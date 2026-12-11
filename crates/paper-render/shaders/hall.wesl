// The hall: oak parquet with inlaid distance marks, wooden walls and roof,
// glulam arches, skylights and a window at the far end. All patterns are
// procedural, in world coordinates.

import package::constants::{
    EXPOSURE,
    HALL_BAY,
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
    MAT_HALF_Z,
    SKYLIGHT_HALF_WIDTH,
    SKYLIGHT_MARGIN
};
import package::frame::{frame, overlay_colour, plane_shadow_only, scene_colour};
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

// Oak a little less orange than raw, so the floor stays calm beside the
// interface's cool paper white and ink.
const OAK_LIGHT: vec3<f32> = vec3<f32>(0.43, 0.30, 0.185);
const OAK_DARK: vec3<f32> = vec3<f32>(0.29, 0.195, 0.115);
const WALNUT: vec3<f32> = vec3<f32>(0.075, 0.045, 0.028);
const MAPLE: vec3<f32> = vec3<f32>(0.66, 0.54, 0.37);
// Half the width of the lane that the distance marks span.
const LANE_HALF_WIDTH: f32 = 3.0;
// Walls and roof boards painted in the interface's cool, pale tones (D18:
// the grid's grey-green and the paper's white, darkened), so the warm floor
// and the glulam arches stand out against them.
const WALL_PAINT: vec3<f32> = vec3<f32>(0.44, 0.50, 0.41);
const ROOF_PAINT: vec3<f32> = vec3<f32>(0.61, 0.63, 0.575);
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

// Coverage of a stripe `width` wide at distance `d` from its middle line,
// where `d` changes by `blur` per pixel. A stripe finer than a pixel fades
// to its share of the pixel instead of breaking up.
fn stripe(d: f32, width: f32, blur: f32) -> f32 {
    let w = max(width, blur);
    return (1.0 - smoothstep(0.5 * (w - blur), 0.5 * (w + blur), d)) * width / w;
}

// Distance from `p` to the line segment from `a` to `b`.
fn segment_distance(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let along = b - a;
    let t = clamp(dot(p - a, along) / dot(along, along), 0.0, 1.0);
    return length(p - a - along * t);
}

// The lit segments of a seven-segment digit: bits 0 to 6 for the segments a
// (top), b, c (right, top to bottom), d (bottom), e, f (left, bottom to top)
// and g (middle).
fn digit_segments(digit: i32) -> i32 {
    switch digit {
        case 0 { return 0x3f; }
        case 1 { return 0x06; }
        case 2 { return 0x5b; }
        case 3 { return 0x4f; }
        case 4 { return 0x66; }
        case 5 { return 0x6d; }
        case 6 { return 0x7d; }
        case 7 { return 0x07; }
        case 8 { return 0x7f; }
        case 9 { return 0x6f; }
        default { return 0; }
    }
}

// Coverage of `digit` drawn with strokes `stroke` wide in a cell `size`
// metres; `p` is metres from the cell's lower left corner.
fn seven_segment(p: vec2<f32>, size: vec2<f32>, digit: i32, stroke: f32, blur: f32) -> f32 {
    let bits = digit_segments(digit);
    let top = size.y;
    let middle = 0.5 * size.y;
    let right = size.x;
    var d = 1e6;
    if (bits & 0x01) != 0 {
        d = min(d, segment_distance(p, vec2<f32>(0.0, top), vec2<f32>(right, top)));
    }
    if (bits & 0x02) != 0 {
        d = min(d, segment_distance(p, vec2<f32>(right, middle), vec2<f32>(right, top)));
    }
    if (bits & 0x04) != 0 {
        d = min(d, segment_distance(p, vec2<f32>(right, 0.0), vec2<f32>(right, middle)));
    }
    if (bits & 0x08) != 0 {
        d = min(d, segment_distance(p, vec2<f32>(0.0, 0.0), vec2<f32>(right, 0.0)));
    }
    if (bits & 0x10) != 0 {
        d = min(d, segment_distance(p, vec2<f32>(0.0, 0.0), vec2<f32>(0.0, middle)));
    }
    if (bits & 0x20) != 0 {
        d = min(d, segment_distance(p, vec2<f32>(0.0, middle), vec2<f32>(0.0, top)));
    }
    if (bits & 0x40) != 0 {
        d = min(d, segment_distance(p, vec2<f32>(0.0, middle), vec2<f32>(right, middle)));
    }
    return stripe(d, stroke, blur);
}

// Coverage of the distance `metres` written on the floor just beyond its
// mark, inside the lane and ending just left of its middle: under the line
// of sight of a camera behind the thrower's right shoulder, so that a
// picture as narrow as a phone's in portrait shows it, and clear of the
// plane's shadow, which falls to the right. Upright for the thrower: the
// text's up is +X and its right is +Z.
fn distance_number(world: vec3<f32>, metres: i32, blur: f32) -> f32 {
    // Large, as painted on a sports floor: seen from eye height the digits
    // are foreshortened about ten times at 15 m, so they are long.
    let cell = vec2<f32>(0.75, 1.7);
    let gap = 0.3;
    var count = 1;
    if metres >= 100 {
        count = 3;
    } else if metres >= 10 {
        count = 2;
    }
    let width = f32(count) * cell.x + f32(count - 1) * gap;
    let corner = vec2<f32>(-0.25 - width, f32(metres) + 0.3);
    let p = vec2<f32>(world.z, world.x) - corner;
    // Outside the text's box, with room for the strokes.
    if any(p < vec2<f32>(-0.1)) || any(p > vec2<f32>(width, cell.y) + 0.1) {
        return 0.0;
    }
    let slot = clamp(i32(floor(p.x / (cell.x + gap))), 0, count - 1);
    var place = 1;
    for(var i = slot; i < count - 1; i = i + 1) {
        place = place * 10;
    }
    let digit = (metres / place) % 10;
    let local = p - vec2<f32>(f32(slot) * (cell.x + gap), 0.0);
    return seven_segment(local, cell, digit, 0.12, blur);
}

// Distance marks in walnut: thin lines every metre across the lane, wider
// ones every 5 m with the distance written beside them, wider still and
// across the hall every 10 m; two thin lines along the lane's edges; and the
// throw line at 0, a pale maple inlay between walnut edges.
fn floor_marks(world: vec3<f32>, blur: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    if world.x < -0.5 || world.x > HALL_END - 1.5 {
        return base;
    }
    let across_blur = max(blur.x, blur.z);
    var colour = base;
    // Lane edges, from the throw line on.
    if world.x > 0.0 {
        let edge = stripe(abs(abs(world.z) - LANE_HALF_WIDTH), 0.015, blur.z);
        colour = mix(colour, mix(base, WALNUT, 0.6), edge);
    }
    let metre = round(world.x);
    let index = i32(metre);
    let inside = abs(world.z) < HALL_HALF_WIDTH - 1.0;
    if index == 0 {
        let maple = stripe(abs(world.x), 0.06, blur.x) * f32(inside);
        let edges = stripe(abs(abs(world.x) - 0.036), 0.012, blur.x) * f32(inside);
        colour = mix(colour, MAPLE, maple);
        return mix(colour, WALNUT, edges);
    }
    var width = 0.015;
    var reach = LANE_HALF_WIDTH;
    if index % 10 == 0 {
        width = 0.04;
        reach = HALL_HALF_WIDTH - 1.0;
    } else if index % 5 == 0 {
        width = 0.03;
    }
    let along = 1.0 - smoothstep(reach - blur.z, reach + blur.z, abs(world.z));
    let line = stripe(abs(world.x - metre), width, blur.x) * along;
    colour = mix(colour, mix(base, WALNUT, select(0.6, 1.0, index % 5 == 0)), line);
    let mark = i32(floor(world.x / 5.0)) * 5;
    if mark > 0 {
        colour = mix(colour, WALNUT, 0.9 * distance_number(world, mark, across_blur));
    }
    return colour;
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

// How much brighter the floor is where sunlight through a skylight lands.
const SUNLIT_PATCH: f32 = 0.8;
// Width of the soft edge of such a patch, in metres: the sun's disc seen
// through a skylight 15 m up.
const PATCH_EDGE: f32 = 0.6;

// 1 where the sun shines through a skylight onto `world`, 0 where the roof
// between them is closed: soft bright patches on the floor, one per bay,
// beside the lane on the side away from the sun.
fn skylight_patch(world: vec3<f32>) -> f32 {
    let sun = frame.sun_direction.xyz;
    let roof = world + sun * ((HALL_RIDGE_HEIGHT - world.y) / sun.y);
    let across = 1.0 - smoothstep(
            SKYLIGHT_HALF_WIDTH - PATCH_EDGE,
            SKYLIGHT_HALF_WIDTH + PATCH_EDGE,
            abs(roof.z),
        );
    let in_bay = roof.x - HALL_START - HALL_BAY * floor((roof.x - HALL_START) / HALL_BAY);
    let from_arch = min(in_bay, HALL_BAY - in_bay);
    let along = smoothstep(SKYLIGHT_MARGIN - PATCH_EDGE, SKYLIGHT_MARGIN + PATCH_EDGE, from_arch);
    let under_roof = step(HALL_START, roof.x) * step(roof.x, HALL_END);
    return across * along * under_roof;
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
            albedo = boards(along, across, 0.18, WALL_PAINT, along_blur, across_blur);
        }
        case MATERIAL_CEILING {
            albedo = boards(along, across, 0.12, ROOF_PAINT, along_blur, across_blur);
            // Rafters across the boards, between the arches.
            let rafter = grid_line(in.world.x, 1.5, 0.12, blur.x);
            albedo = mix(albedo, GLULAM * 0.8, rafter);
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
            // Much dimmer than the sky through the skylights, so the far
            // end shows a pale blue sky and does not glare.
            emitted = glazing(in.world.z, in.world.y, vec2<f32>(1.8, 2.2), blur.zy) * 0.22;
        }
        default { albedo = boards(along, across, 0.2, WALL_PAINT, along_blur, across_blur); }
    }

    let sun = frame.sun_direction.xyz;
    let n_dot_l = max(dot(normal, sun), 0.0);
    // Each map's test point moves off the surface by a few of its texels.
    // In the hall's map only what is drawn into it needs that, the beams and
    // the workbench, so that they do not shadow themselves; the floor and
    // the walls test in place, so shadows on them lie where the sun puts
    // them (moved, the shadow of a post on the wall lost 15 cm of its 73).
    // Surfaces that face away from the sun skip the shadow maps.
    let plane_shadow_point = in.world + normal * 2.0 * frame.shadow.y;
    if plane_shadow_only() {
        let lit = select(0.0, sun_visibility(plane_shadow_point), n_dot_l > 0.0);
        return vec4<f32>(overlay_colour(vec3<f32>(lit), in.clip.xy), 1.0);
    }
    var direct = vec3<f32>(0.0);
    if n_dot_l > 0.0 {
        let plane_shadow = sun_visibility(plane_shadow_point);
        let casts = material == MATERIAL_BEAM || material == MATERIAL_BENCH
            || material == MATERIAL_MAT;
        let hall_shadow =
            hall_visibility(in.world + normal * select(0.0, 1.5 * hall_texel(), casts));
        direct = SUN_COLOUR * n_dot_l * plane_shadow * hall_shadow;
        if material == MATERIAL_FLOOR {
            direct = direct * (1.0 + SUNLIT_PATCH * skylight_patch(in.world));
        }
    }
    let indirect = (ambient(normal) + skylight(in.world, normal)) * corner_shade(in.world)
        + lamp_light(in.world, normal);
    let diffuse = albedo * (direct + indirect) * (1.0 - contact_shadow(in.world, normal));

    // A faint sheen of the varnished floor toward the skylights.
    let to_eye = normalize(frame.camera_position.xyz - in.world);
    let to_ridge = normalize(vec3<f32>(0.0, HALL_RIDGE_HEIGHT - in.world.y, -in.world.z));
    let half_vector = normalize(to_eye + to_ridge);
    let sheen = shine * 0.06 * pow(max(dot(normal, half_vector), 0.0), 40.0) * SKYLIGHT_LINE;

    let colour = diffuse + sheen + emitted;
    return vec4<f32>(scene_colour(apply_haze(colour, in.world) * EXPOSURE, in.clip.xy), 1.0);
}
