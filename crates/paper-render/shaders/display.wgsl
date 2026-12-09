// From the scene's light to the display: the tone mapping and the vignette
// of the present pass, and the way back, so overlay lines can show the
// interface's colours exactly.

// Khronos PBR Neutral: keeps hue and the brightness of base colours, and
// rolls off only the highlights. Paper white stays paper white.
const START_COMPRESSION: f32 = 0.76;
const DESATURATION: f32 = 0.15;

fn pbr_neutral(colour_in: vec3<f32>) -> vec3<f32> {
    let x = min(colour_in.r, min(colour_in.g, colour_in.b));
    var offset = 0.04;
    if x < 0.08 {
        offset = x - 6.25 * x * x;
    }
    var colour = colour_in - offset;
    let peak = max(colour.r, max(colour.g, colour.b));
    if peak < START_COMPRESSION {
        return colour;
    }
    let d = 1.0 - START_COMPRESSION;
    let new_peak = 1.0 - d * d / (peak + d - START_COMPRESSION);
    colour = colour * (new_peak / peak);
    let g = 1.0 - 1.0 / (DESATURATION * (peak - new_peak) + 1.0);
    return mix(colour, vec3<f32>(new_peak), g);
}

// The colour that `pbr_neutral` maps to `shown`. Bright saturated colours
// lie beyond its reach, since it desaturates highlights: those come out as
// the brightest colour of the same hue it can show (pure red as 0.76 red).
fn pbr_neutral_inverse(shown: vec3<f32>) -> vec3<f32> {
    let d = 1.0 - START_COMPRESSION;
    var colour = clamp(shown, vec3<f32>(0.0), vec3<f32>(0.995));
    var new_peak = max(colour.r, max(colour.g, colour.b));
    if new_peak >= START_COMPRESSION {
        // The desaturation lifts the darkest component to at least
        // `g * new_peak`; `g` grows with the peak. Find the highest peak at
        // which `g` stays below the colour's own ratio `r`, from
        // u² - (q + 1) u + d² ≤ 0 with u = 1 - peak.
        let r = min(min(colour.r, min(colour.g, colour.b)) / new_peak, 0.999);
        let q = r / ((1.0 - r) * DESATURATION) + d - START_COMPRESSION;
        let u = 0.5 * (q + 1.0 - sqrt(max((q + 1.0) * (q + 1.0) - 4.0 * d * d, 0.0)));
        let reach = 1.0 - u;
        if new_peak > reach {
            colour = colour * (reach / new_peak);
            new_peak = reach;
        }
    }
    if new_peak >= START_COMPRESSION {
        // Undo the desaturation, then the roll-off of the peak.
        let peak = d * d / (1.0 - new_peak) - d + START_COMPRESSION;
        let g = 1.0 - 1.0 / (DESATURATION * (peak - new_peak) + 1.0);
        colour = max((colour - new_peak * g) / (1.0 - g) * (peak / new_peak), vec3<f32>(0.0));
    }
    // Undo the offset: the darkest component `m` came from `x` with
    // m = 6.25 x² below 0.04, and m = x - 0.04 above.
    let m = min(colour.r, min(colour.g, colour.b));
    var offset = 0.04;
    if m < 0.04 {
        offset = sqrt(m) / 2.5 - m;
    }
    return colour + offset;
}

// The sRGB curve, for an output that does not apply it on write.
fn srgb_encode(linear: vec3<f32>) -> vec3<f32> {
    let c = clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0));
    let low = c * 12.92;
    let high = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
}

// The darkening toward the corners; `uv` runs from 0 to 1 across the
// picture.
fn vignette(uv: vec2<f32>) -> f32 {
    let centred = uv - 0.5;
    return 1.0 - 0.35 * dot(centred, centred);
}
