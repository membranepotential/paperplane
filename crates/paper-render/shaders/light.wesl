// The light of the hall, shared by the paper and hall shaders: sun with soft
// shadows, sky, skylights and haze.

import package::constants::{
    HALL_RIDGE_HEIGHT,
    HALL_SHADOW_HEIGHT,
    PLANE_SHADOW_LEVELS,
    PLANE_SHADOW_LEVEL_STEP,
    PLANE_SHADOW_PAD,
    PLANE_SHADOW_SIZE,
    SHADOW_ATLAS_SIZE,
    SHADOW_DEPTH,
    SHADOW_FOCUS,
    SHADOW_SOFTNESS
};
import package::frame::frame;

// Both shadow maps: the hall's in the top half, the plane's below it, once
// per level, each level to the right of the one before with texels
// PLANE_SHADOW_LEVEL_STEP times larger (`PlaneShadowLevel` in
// `src/renderer/shadow.rs`).
@group(1) @binding(0)
var shadow_map: texture_depth_2d;
@group(1) @binding(1)
var shadow_sampler: sampler_comparison;

// Light, in linear HDR units. The key light is the soft sun through the
// skylights; the sky and bounce terms are the diffuse daylight of the hall.
const SUN_COLOUR: vec3<f32> = vec3<f32>(1.45, 1.36, 1.2);
const SKY_COLOUR: vec3<f32> = vec3<f32>(0.3, 0.33, 0.37);
const BOUNCE_COLOUR: vec3<f32> = vec3<f32>(0.16, 0.11, 0.07);
// The ridge of skylights acts as a long light along the hall.
const SKYLIGHT_LINE: vec3<f32> = vec3<f32>(3.6, 3.8, 4.2);
const HAZE_COLOUR: vec3<f32> = vec3<f32>(0.78, 0.74, 0.68);
// Thin enough that the far wall, 110 m away, keeps most of its colour.
const HAZE_DENSITY: f32 = 0.003;
// The workbench lamp: a warm bulb of about 2700 K, its strength at 1 m.
const LAMP_COLOUR: vec3<f32> = vec3<f32>(0.5, 0.34, 0.19);
// Darkness of the blob under a plane lying on the floor, and the height at
// which it has faded to half of that.
const CONTACT_STRENGTH: f32 = 0.45;
const CONTACT_HALF_HEIGHT: f32 = 0.6;
// Share of the key light the arches and purlins hold back: the skylights
// are wide, so their shadows are never dark.
const HALL_SHADOW_STRENGTH: f32 = 0.55;

// Where `world` falls in a shadow map with the transform `view_proj`:
// xy the texture coordinates, z the depth.
fn map_point(view_proj: mat4x4<f32>, world: vec3<f32>) -> vec3<f32> {
    let clip = view_proj * vec4<f32>(world, 1.0);
    let ndc = clip.xyz / clip.w;
    return vec3<f32>(ndc.xy * vec2<f32>(0.5, -0.5) + 0.5, ndc.z);
}

// Texture coordinates in the atlas of `uv` in a part of it whose corner lies
// at `corner` and whose size is `size`, both in texels. Kept half a texel
// inside the part, so the filter never reads another map.
fn in_atlas(uv: vec2<f32>, corner: vec2<f32>, size: vec2<f32>) -> vec2<f32> {
    let inside = clamp(uv, 0.5 / size, 1.0 - 0.5 / size);
    return (corner + inside * size) / SHADOW_ATLAS_SIZE;
}

// The share of the light that passes the map at `uv` to the depth `depth`,
// taken over a square of `side` by `side` comparisons one texel apart. Each
// comparison is filtered over its four texels by the sampler, so the result
// is the mean over a square of `side + 1` texels that fades out at its rim:
// it changes smoothly from pixel to pixel, without noise.
fn filtered(uv: vec2<f32>, depth: f32, corner: vec2<f32>, size: vec2<f32>, side: i32) -> f32 {
    let first = -0.5 * f32(side - 1);
    var lit = 0.0;
    for(var y = 0; y < side; y = y + 1) {
        for(var x = 0; x < side; x = x + 1) {
            let offset = (vec2<f32>(f32(x), f32(y)) + first) / size;
            let at = in_atlas(uv + offset, corner, size);
            lit = lit + textureSampleCompareLevel(shadow_map, shadow_sampler, at, depth);
        }
    }
    return lit / f32(side * side);
}

// The side in texels of one level of the plane's shadow map.
fn plane_level_size(level: f32) -> f32 {
    return PLANE_SHADOW_SIZE * pow(PLANE_SHADOW_LEVEL_STEP, -level);
}

// `filtered` in one level of the plane's shadow map. Each level lies in its
// own part of the atlas with PLANE_SHADOW_PAD empty texels around it, so the
// blur reaches past the box the plane is drawn in.
fn plane_level(uv: vec2<f32>, depth: f32, level: f32, side: i32) -> f32 {
    let size = plane_level_size(level);
    let part = size + 2.0 * PLANE_SHADOW_PAD;
    // The parts of the levels before this one: a geometric sum of their
    // maps, and their pads.
    let shrink = size / PLANE_SHADOW_SIZE;
    let left = PLANE_SHADOW_SIZE * (1.0 - shrink) / (1.0 - 1.0 / PLANE_SHADOW_LEVEL_STEP)
        + 2.0 * PLANE_SHADOW_PAD * level;
    let in_part = (PLANE_SHADOW_PAD + uv * size) / part;
    return filtered(in_part, depth, vec2<f32>(left, HALL_SHADOW_HEIGHT), vec2<f32>(part), side);
}

// The level of the plane's shadow map in which `side` texels are `width`
// metres wide, between the finest and the coarsest: a fraction, to mix the
// two levels beside it.
fn level_for(width: f32, side: i32) -> f32 {
    let texels = width / (f32(side) * frame.shadow.y);
    return clamp(
            log2(max(texels, 1.0)) / log2(PLANE_SHADOW_LEVEL_STEP),
            0.0,
            PLANE_SHADOW_LEVELS - 1.0,
        );
}

// The comparisons along one side of the square a shadow is filtered over, as
// the renderer's `Quality` sets them.
fn plane_filter_side() -> i32 {
    return i32(frame.quality.x);
}

fn hall_filter_side() -> i32 {
    return i32(frame.quality.y);
}

// How much of the key light the plane lets reach a point: 1 lit, 0 in its
// shadow. Outside the plane's shadow map nothing casts.
//
// The penumbra grows with the way from the plane to the receiver: tight on
// the paper itself and under a plane that lies on a table, soft on the floor
// under a plane in flight. This stands in for the size of the skylight
// without a search for blockers. The width picks the level of the map; two
// levels are mixed, so the width changes without a step.
fn sun_visibility(world: vec3<f32>) -> f32 {
    return sun_visibility_lifted(world, vec3<f32>(0.0));
}

// `sun_visibility` of a point that the paper's own surface must not shadow:
// each level of the map is read at `world` moved by `lift` times a texel of
// that level (D82). The filter compares depths up to two texels from its
// point, so a surface that the map holds itself needs a lift that grows
// with the texels it reads, and a coarse level more than a fine one.
fn sun_visibility_lifted(world: vec3<f32>, lift: vec3<f32>) -> f32 {
    let depth = map_point(frame.light_view_proj, world).z;
    if depth > 1.0 || depth < 0.0 {
        return 1.0;
    }
    let behind = max(depth - SHADOW_FOCUS, 0.0) * SHADOW_DEPTH;
    let side = plane_filter_side();
    let level = level_for(behind * SHADOW_SOFTNESS, side);
    let fine = floor(level);
    let coarse = min(fine + 1.0, PLANE_SHADOW_LEVELS - 1.0);
    let at_fine = map_point(frame.light_view_proj, world + lift * plane_level_texel(fine));
    let at_coarse = map_point(frame.light_view_proj, world + lift * plane_level_texel(coarse));
    // Beyond the pad of the coarser level no blur reaches.
    let reach = PLANE_SHADOW_PAD / plane_level_size(coarse);
    if any(at_coarse.xy < vec2<f32>(-reach)) || any(at_coarse.xy > vec2<f32>(1.0 + reach)) {
        return 1.0;
    }
    return mix(
            plane_level(at_fine.xy, at_fine.z, fine, side),
            plane_level(at_coarse.xy, at_coarse.z, coarse, side),
            level - fine,
        );
}

// The side of a texel of a level of the plane's shadow map, in metres.
fn plane_level_texel(level: f32) -> f32 {
    return frame.shadow.y * pow(PLANE_SHADOW_LEVEL_STEP, level);
}

// The side of a texel of the hall's shadow map on the floor, in metres.
fn hall_texel() -> f32 {
    return frame.shadow.z;
}

// How much of the key light the arches and purlins let reach a point. They
// hang high, so their shadows are soft: a few texels of the hall's map,
// each 6.45 cm square on the floor.
fn hall_visibility(world: vec3<f32>) -> f32 {
    let point = map_point(frame.hall_light_view_proj, world);
    let size = vec2<f32>(SHADOW_ATLAS_SIZE, HALL_SHADOW_HEIGHT);
    let lit = filtered(point.xy, point.z, vec2<f32>(0.0), size, hall_filter_side());
    return 1.0 - HALL_SHADOW_STRENGTH * (1.0 - lit);
}

// A soft dark blob on surfaces that face up below the plane, so its height
// reads: 0 none, up to `CONTACT_STRENGTH`. Close below the plane it has the
// plane's outline: it looks straight up from the point to the plane's height
// and reads there, in the plane's shadow map, whether the plane is in the
// way. With the gap it spreads into an ellipse under the plane's box and
// fades, slower than the sky the plane really hides would, so it still shows
// under a plane in flight.
fn contact_shadow(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let centre = frame.plane_centre.xyz;
    let half = frame.plane_half.xyz;
    let gap = max(centre.y - half.y - world.y, 0.0);
    let reach = 0.004 + 0.2 * gap;
    let size = max(max(half.x, half.z), 0.01);
    let offset = world.xz - centre.xz;
    // `plane_centre.w` is 0 in a scene without a plane.
    if frame.plane_centre.w == 0.0 || normal.y < 0.5 || world.y > centre.y
        || any(abs(offset) > half.xz + reach) {
        return 0.0;
    }
    // How far the blob has spread: 0 sharp, 1 a plain ellipse.
    let spread = smoothstep(0.2, 0.8, reach / size);
    var outline = 0.0;
    if spread < 1.0 {
        let point = map_point(frame.light_view_proj, vec3<f32>(world.x, centre.y, world.z));
        // The plane's depths along the light that lie within its height.
        let band = (half.y + 0.002) / max(frame.sun_direction.y, 0.2) / SHADOW_DEPTH;
        // The level whose filter is as wide as the blob has spread.
        let level = round(level_for(reach, 2));
        outline = clamp(
                plane_level(point.xy, point.z - band, level, 2)
                - plane_level(point.xy, point.z + band, level, 2),
                0.0,
                1.0,
            );
    }
    // The ellipse sits inside the box, which a plane's outline rarely fills.
    let ellipse = 1.0 - smoothstep(0.2, 1.0, length(offset / (0.7 * half.xz + reach)));
    let strength = CONTACT_STRENGTH / (1.0 + gap / CONTACT_HALF_HEIGHT);
    return strength * mix(outline, ellipse, spread) * smoothstep(0.5, 0.8, normal.y);
}

// The warm lamp over the workbench, as light arriving at a surface: a small
// bulb in a shade that sends its light down, falling off with the square of
// the distance. Off unless the setting is the workbench.
fn lamp_light(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let to_lamp = frame.lamp.xyz - world;
    let distance = max(length(to_lamp), 0.1);
    let direction = to_lamp / distance;
    // The shade: full light straight below, none sideways.
    let shade = smoothstep(0.2, 0.75, direction.y);
    return LAMP_COLOUR * frame.lamp.w * shade * max(dot(normal, direction), 0.0)
        / (distance * distance);
}

// Diffuse daylight from the sky above and the floor below.
fn ambient(normal: vec3<f32>) -> vec3<f32> {
    return mix(BOUNCE_COLOUR, SKY_COLOUR, normal.y * 0.5 + 0.5);
}

// Irradiance from the skylights, taken as a line of light along the ridge.
// A line source falls off with the distance, not its square.
fn skylight(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let to_ridge = vec3<f32>(0.0, HALL_RIDGE_HEIGHT - 0.5 - world.y, -world.z);
    let distance = max(length(to_ridge), 0.5);
    let facing = max(dot(normal, to_ridge / distance), 0.0);
    return SKYLIGHT_LINE * facing / distance;
}

// Haze: light scattered by the air in front of distant surfaces.
fn apply_haze(colour: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let distance = length(world - frame.camera_position.xyz);
    let amount = 1.0 - exp(-distance * HAZE_DENSITY);
    return mix(colour, HAZE_COLOUR, amount);
}
