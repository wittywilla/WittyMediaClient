// Averages a picture down to a few cells. The picture holds what a screen is sent; the average is taken of its light.
struct Ask {
    // Which part of the picture: x, y, width, height.
    part: vec4<f32>,
    // The size of the target, and 1 to lay the picture around a whole turn, there and back, so that its ends meet.
    size: vec2<f32>,
    wrap: f32,
    pad: f32,
};
@group(0) @binding(0) var<uniform> ask: Ask;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smooth_: sampler;

@vertex
fn corner(@builtin(vertex_index) at: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(at & 1u) * 4 - 1);
    let y = f32(i32(at >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn average(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let cell = floor(at.xy);
    var sum = vec3<f32>(0.0);
    for (var row = 0; row < 6; row++) {
        for (var col = 0; col < 6; col++) {
            var uv = (cell + (vec2<f32>(f32(col), f32(row)) + 0.5) / 6.0) / ask.size;
            if (ask.wrap > 0.5) {
                // Ahead is the picture's middle; behind, its edges.
                uv.x = abs(fract(uv.x * 1.0 + 0.25) * 2.0 - 1.0);
            }
            uv = ask.part.xy + clamp(uv, vec2<f32>(0.002), vec2<f32>(0.998)) * ask.part.zw;
            let seen = textureSampleLevel(picture, smooth_, uv, 0.0).rgb;
            sum += pow(max(seen, vec3<f32>(0.0)), vec3<f32>(2.2));
        }
    }
    // Kept as the square root, so that eight bits are enough for the dark parts.
    return vec4<f32>(sqrt(sum / 36.0), 1.0);
}
