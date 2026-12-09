// Shared by the paper and hall shaders: the frame uniform, the light of the
// hall, shadows, haze and noise. The renderer puts generated constants
// (materials, hall size) in front of this file.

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
};

@group(0) @binding(0) var<uniform> frame: Frame;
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

fn hash2(p: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(p.x) * 0x8da6b343u) ^ (bitcast<u32>(p.y) * 0xd8163841u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777216.0;
}

fn value_noise(p: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(cell);
    let b = hash2(cell + vec2<i32>(1, 0));
    let c = hash2(cell + vec2<i32>(0, 1));
    let d = hash2(cell + vec2<i32>(1, 1));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Four octaves of value noise, 0 to 1.
fn fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amplitude = 0.5;
    var q = p;
    for (var i = 0; i < 4; i = i + 1) {
        sum = sum + amplitude * value_noise(q);
        q = q * 2.03 + vec2<f32>(17.1, 9.7);
        amplitude = amplitude * 0.5;
    }
    return sum / 0.9375;
}

// 1 for a pattern much coarser than a pixel, 0 for one finer than a pixel,
// so detail fades out instead of shimmering.
fn detail_fade(period: f32, footprint: f32) -> f32 {
    return 1.0 - smoothstep(0.5, 2.0, footprint / period);
}

// A different value in 0..1 for neighbouring pixels, to rotate sample
// patterns so that their steps turn into fine noise.
fn pixel_noise(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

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
