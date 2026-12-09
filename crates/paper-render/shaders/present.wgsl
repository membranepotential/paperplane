// Tone mapping from the HDR scene to the output. The output view is sRGB, so
// the hardware applies the sRGB curve on write.

@group(0) @binding(0) var hdr: texture_2d<f32>;

const EXPOSURE: f32 = 0.62;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // One triangle that covers the whole screen.
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// Khronos PBR Neutral: keeps hue and the brightness of base colours, and
// rolls off only the highlights. Paper white stays paper white.
fn pbr_neutral(colour_in: vec3<f32>) -> vec3<f32> {
    let start_compression = 0.8 - 0.04;
    let desaturation = 0.15;
    let x = min(colour_in.r, min(colour_in.g, colour_in.b));
    var offset = 0.04;
    if (x < 0.08) {
        offset = x - 6.25 * x * x;
    }
    var colour = colour_in - offset;
    let peak = max(colour.r, max(colour.g, colour.b));
    if (peak < start_compression) {
        return colour;
    }
    let d = 1.0 - start_compression;
    let new_peak = 1.0 - d * d / (peak + d - start_compression);
    colour = colour * (new_peak / peak);
    let g = 1.0 - 1.0 / (desaturation * (peak - new_peak) + 1.0);
    return mix(colour, vec3<f32>(new_peak), g);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(hdr));
    let colour = textureLoad(hdr, vec2<i32>(position.xy), 0).rgb * EXPOSURE;
    // A soft vignette keeps the eye in the middle of the picture.
    let centred = position.xy / size - 0.5;
    let vignette = 1.0 - 0.35 * dot(centred, centred);
    return vec4<f32>(pbr_neutral(max(colour * vignette, vec3<f32>(0.0))), 1.0);
}
