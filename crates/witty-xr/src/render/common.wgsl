// What all the shaders share. As `Frame` and `Item` in parts.rs.

struct Patch {
    at: vec4f,
    facing: vec4f,
    colour: vec4f,
}

struct Frame {
    clip: mat4x4f,
    back: mat4x4f,
    room: mat4x4f,
    film: mat4x4f,
    eye: vec4f,
    light: vec4f,
    head: vec4f,
    shape: vec4f,
    average: vec4f,
    edges: vec4f,
    patches: array<Patch, 6>,
    guests: array<vec4f, 16>,
}

struct Item {
    place: mat4x4f,
    a: vec4f,
    b: vec4f,
    c: vec4f,
    d: vec4f,
    e: vec4f,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var repeating: sampler;
@group(0) @binding(2) var grain_map: texture_2d<f32>;
@group(0) @binding(3) var around_map: texture_2d<f32>;

const PI: f32 = 3.14159265;

// Half a step of the screen's own, in a pattern that stands still, so that dark slopes don't show as bands.
fn dither(colour: vec3f, pixel: vec2f) -> vec3f {
    let one = fract(52.9829189 * fract(dot(floor(pixel), vec2f(0.06711056, 0.00583715))));
    let root = sqrt(max(colour, vec3f(0.0))) + (one - 0.5) / 255.0;
    return max(root, vec3f(0.0)) * max(root, vec3f(0.0));
}

// Where a direction is on an equirectangular picture with -z in its middle.
fn on_sphere(way: vec3f, ahead: f32) -> vec2f {
    return vec2f(0.5 + (atan2(way.x, -way.z) + ahead) / (2.0 * PI), 0.5 - asin(clamp(way.y, -1.0, 1.0)) / PI);
}

// The light around the person, only ever softer than it was given: four reads that make its cells round.
fn around(way: vec3f) -> vec3f {
    let size = vec2f(textureDimensions(around_map));
    let at = on_sphere(way, frame.head.w) * size - 0.5;
    let cell = floor(at);
    let f = at - cell;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let low = w0 + w1;
    let high = w2 + w3;
    let p = (cell - 0.5 + w1 / low) / size;
    let q = (cell + 1.5 + w3 / high) / size;
    let light = low.y * (low.x * textureSampleLevel(around_map, repeating, vec2f(p.x, p.y), 0.0).rgb
            + high.x * textureSampleLevel(around_map, repeating, vec2f(q.x, p.y), 0.0).rgb)
        + high.y * (low.x * textureSampleLevel(around_map, repeating, vec2f(p.x, q.y), 0.0).rgb
            + high.x * textureSampleLevel(around_map, repeating, vec2f(q.x, q.y), 0.0).rgb);
    return light * (1.0 - smoothstep(0.80, 0.985, abs(way.y))) * frame.light.z;
}

// The film's light on a place: its six parts are six soft lamps.
fn film_on(at: vec3f, normal: vec3f, seen: vec3f) -> vec3f {
    var light = vec3f(0.0);
    for (var k = 0; k < 6; k++) {
        let part = frame.patches[k];
        let way = part.at.xyz - at;
        let far = max(dot(way, way), 1e-4);
        let to = way * inverseSqrt(far);
        let falls = max(dot(normal, to), 0.0) * max(-dot(part.facing.xyz, to), 0.0);
        light += part.colour.rgb * (seen[k % 3] * falls * part.at.w / (PI * far + part.at.w));
    }
    return light;
}
