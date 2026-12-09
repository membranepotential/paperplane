// Hashes and value noise for the procedural materials, and the fade that
// keeps fine patterns from shimmering.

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
