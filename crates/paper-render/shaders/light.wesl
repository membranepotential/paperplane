// The light of the hall, shared by the paper and hall shaders: sun with soft
// shadows, sky, skylights and haze.

import package::constants::{
    HALL_RIDGE_HEIGHT,
    HALL_SHADOW_HEIGHT,
    PLANE_SHADOW_SIZE,
    SHADOW_ATLAS_SIZE,
    SHADOW_DEPTH,
    SHADOW_SOFTNESS
};
import package::frame::frame;
import package::noise::pixel_noise;

// Both shadow maps: the hall's in the top half, the plane's in the square
// below it at the left.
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
// Thin enough that a white plane 60 m away still stands out.
const HAZE_DENSITY: f32 = 0.006;
// The workbench lamp: a warm bulb of about 2700 K, its strength at 1 m.
const LAMP_COLOUR: vec3<f32> = vec3<f32>(0.5, 0.34, 0.19);
// Darkness of the blob under a plane lying on the floor, and the height at
// which it has faded to half of that.
const CONTACT_STRENGTH: f32 = 0.45;
const CONTACT_HALF_HEIGHT: f32 = 1.5;
// Share of the key light the arches and purlins hold back: the skylights
// are wide, so their shadows are never dark.
const HALL_SHADOW_STRENGTH: f32 = 0.55;

// Where `world` falls in a shadow map with the transform `view_proj`:
// xy the texture coordinates, z the depth.
// Comparisons per soft shadow on a sunflower spiral, as the renderer's
// `Quality` sets them. The hall's shadows are wide and faint, and cover most
// of the screen, so they take fewer.
fn shadow_taps() -> i32 {
    return i32(frame.quality.x);
}

fn hall_shadow_taps() -> i32 {
    return i32(frame.quality.y);
}

fn map_point(view_proj: mat4x4<f32>, world: vec3<f32>) -> vec3<f32> {
    let clip = view_proj * vec4<f32>(world, 1.0);
    let ndc = clip.xyz / clip.w;
    return vec3<f32>(ndc.xy * vec2<f32>(0.5, -0.5) + 0.5, ndc.z);
}

// Texture coordinates in the atlas of `uv` in a map whose corner lies at
// `corner` and whose size is `size`, both in texels. Kept half a texel inside
// the map, so the filter never reads the other map.
fn in_atlas(uv: vec2<f32>, corner: vec2<f32>, size: vec2<f32>) -> vec2<f32> {
    let inside = clamp(uv, 0.5 / size, 1.0 - 0.5 / size);
    return (corner + inside * size) / SHADOW_ATLAS_SIZE;
}

fn in_plane_map(uv: vec2<f32>) -> vec2<f32> {
    return in_atlas(uv, vec2<f32>(0.0, HALL_SHADOW_HEIGHT), vec2<f32>(PLANE_SHADOW_SIZE));
}

fn in_hall_map(uv: vec2<f32>) -> vec2<f32> {
    return in_atlas(uv, vec2<f32>(0.0), vec2<f32>(SHADOW_ATLAS_SIZE, HALL_SHADOW_HEIGHT));
}

// The offset of tap `i` of `taps` on a spiral that fills a disc of radius 1,
// turned by `spin`.
fn spiral(i: i32, taps: i32, spin: f32) -> vec2<f32> {
    let r = sqrt((f32(i) + 0.5) / f32(taps));
    let angle = f32(i) * 2.3999632 + spin;
    return vec2<f32>(cos(angle), sin(angle)) * r;
}

// How much of the key light the plane lets reach a point: 1 lit, 0 in its
// shadow. Outside the plane's shadow map nothing casts.
//
// The map is fitted around the plane, at the middle of its depth range. A
// receiver far behind the plane, like the floor, gets a wide penumbra; the
// paper itself gets a sharp one. This stands in for the size of the skylight
// without a search for blockers.
fn sun_visibility(world: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let point = map_point(frame.light_view_proj, world);
    if any(point.xy < vec2<f32>(0.0)) || any(point.xy > vec2<f32>(1.0)) || point.z > 1.0
        || point.z < 0.0 {
        return 1.0;
    }
    let behind = max(point.z - 0.5, 0.0) * SHADOW_DEPTH;
    let radius = clamp(behind * SHADOW_SOFTNESS, 1.5 * frame.shadow.y, 0.05)
        / (2.0 * frame.shadow.x);
    let spin = pixel_noise(pixel) * 6.2831853;
    var lit = 0.0;
    let taps = shadow_taps();
    for(var i = 0; i < taps; i = i + 1) {
        let uv = in_plane_map(point.xy + spiral(i, taps, spin) * radius);
        lit = lit + textureSampleCompareLevel(shadow_map, shadow_sampler, uv, point.z);
    }
    return lit / f32(taps);
}

// The larger side of a texel of the hall's shadow map, in metres.
fn hall_texel() -> f32 {
    return max(frame.shadow.z / SHADOW_ATLAS_SIZE, frame.shadow.w / HALL_SHADOW_HEIGHT);
}

// How much of the key light the arches and purlins let reach a point. They
// hang high, so their shadows on the floor are soft.
fn hall_visibility(world: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let point = map_point(frame.hall_light_view_proj, world);
    // The way along the light up to the beams, taken at two thirds of the
    // ridge's height.
    let below = max(0.67 * HALL_RIDGE_HEIGHT - world.y, 0.5) / frame.sun_direction.y;
    let radius = max(below * SHADOW_SOFTNESS, 2.0 * hall_texel()) / frame.shadow.zw;
    let spin = pixel_noise(pixel) * 6.2831853;
    var lit = 0.0;
    let taps = hall_shadow_taps();
    for(var i = 0; i < taps; i = i + 1) {
        let uv = in_hall_map(point.xy + spiral(i, taps, spin) * radius);
        lit = lit + textureSampleCompareLevel(shadow_map, shadow_sampler, uv, point.z);
    }
    return 1.0 - HALL_SHADOW_STRENGTH * (1.0 - lit / f32(taps));
}

// A soft dark blob on surfaces that face up below the plane, so its height
// reads: 0 none, up to `CONTACT_STRENGTH`. Close below the plane it has the
// plane's outline: it looks straight up from the point to the plane's height
// and reads there, in the plane's shadow map, whether the plane is in the
// way. With the gap it spreads into an ellipse under the plane's box and
// fades, slower than the sky the plane really hides would, so it still shows
// under a plane in flight.
fn contact_shadow(world: vec3<f32>, normal: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let centre = frame.plane_centre.xyz;
    let half = frame.plane_half.xyz;
    let gap = max(centre.y - half.y - world.y, 0.0);
    let reach = 0.004 + 0.4 * gap;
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
        let radius = reach / (2.0 * frame.shadow.x);
        let spin = pixel_noise(pixel) * 6.2831853;
        let taps = shadow_taps();
        for(var i = 0; i < taps; i = i + 1) {
            let uv = in_plane_map(point.xy + spiral(i, taps, spin) * radius);
            outline =
                outline + textureSampleCompareLevel(shadow_map, shadow_sampler, uv, point.z - band)
                - textureSampleCompareLevel(shadow_map, shadow_sampler, uv, point.z + band);
        }
        outline = clamp(outline / f32(taps), 0.0, 1.0);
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
    if frame.quality.z == 0.0 {
        return colour;
    }
    let distance = length(world - frame.camera_position.xyz);
    let amount = 1.0 - exp(-distance * HAZE_DENSITY);
    return mix(colour, HAZE_COLOUR, amount);
}
