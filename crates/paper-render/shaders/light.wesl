// The light of the hall, shared by the paper and hall shaders: sun with soft
// shadows, sky, skylights and haze.

import package::constants::{HALL_RIDGE_HEIGHT, SHADOW_DEPTH, SHADOW_HALF_EXTENT, SHADOW_SOFTNESS};
import package::frame::frame;
import package::noise::pixel_noise;

@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;

// Light, in linear HDR units. The key light is the soft sun through the
// skylights; the sky and bounce terms are the diffuse daylight of the hall.
const SUN_COLOUR: vec3<f32> = vec3<f32>(1.45, 1.36, 1.2);
const SKY_COLOUR: vec3<f32> = vec3<f32>(0.3, 0.33, 0.37);
const BOUNCE_COLOUR: vec3<f32> = vec3<f32>(0.16, 0.11, 0.07);
// The ridge of skylights acts as a long light along the hall.
const SKYLIGHT_LINE: vec3<f32> = vec3<f32>(3.6, 3.8, 4.2);
const HAZE_COLOUR: vec3<f32> = vec3<f32>(0.78, 0.74, 0.68);
const HAZE_DENSITY: f32 = 0.011;

// How much of the key light reaches a point: 1 lit, 0 in shadow. Outside
// the shadow map nothing casts.
//
// The shadow map is centred on the plane, the only caster, at the middle of
// its depth range. A receiver far behind it, like the floor, gets a wide
// penumbra; the paper itself gets a sharp one. This stands in for the size
// of the skylight without a search for blockers.
fn sun_visibility(world: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let clip = frame.light_view_proj * vec4<f32>(world, 1.0);
    let ndc = clip.xyz / clip.w;
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + 0.5;
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0 || ndc.z < 0.0) {
        return 1.0;
    }
    let behind = max(ndc.z - 0.5, 0.0) * SHADOW_DEPTH;
    let radius = clamp(behind * SHADOW_SOFTNESS, 0.0015, 0.05) / (2.0 * SHADOW_HALF_EXTENT);
    let spin = pixel_noise(pixel) * 6.2831853;
    var lit = 0.0;
    // Sixteen comparisons on a sunflower spiral, which covers a disc evenly.
    for (var i = 0; i < 16; i = i + 1) {
        let r = sqrt((f32(i) + 0.5) / 16.0) * radius;
        let angle = f32(i) * 2.3999632 + spin;
        let offset = vec2<f32>(cos(angle), sin(angle)) * r;
        lit = lit + textureSampleCompareLevel(shadow_map, shadow_sampler, uv + offset, ndc.z);
    }
    return lit / 16.0;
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
