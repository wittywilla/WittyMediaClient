// What is seen where nothing stands: the room's own sky, and the light around the person.

@group(1) @binding(0) var<uniform> item: Item;
@group(1) @binding(1) var smooth_: sampler;
@group(1) @binding(2) var picture: texture_2d<f32>;

struct Seen {
    @builtin(position) clip: vec4f,
    @location(0) way: vec3f,
}

@vertex
fn whole(@builtin(vertex_index) k: u32) -> Seen {
    let at = vec2f(f32(k & 1u) * 4.0 - 1.0, f32(k >> 1u) * 4.0 - 1.0);
    var out: Seen;
    out.clip = vec4f(at, 1.0, 1.0);
    let edges = frame.edges;
    let half = at * 0.5 + 0.5;
    let view = vec3f(mix(edges.x, edges.y, half.x), mix(edges.w, edges.z, half.y), -1.0);
    out.way = (frame.back * vec4f(view, 0.0)).xyz;
    return out;
}

@fragment
fn sky(seen: Seen) -> @location(0) vec4f {
    let way = normalize(seen.way);
    var light = vec3f(0.0);
    if item.a.x > 0.0 {
        let own = transpose(mat3x3f(frame.room[0].xyz, frame.room[1].xyz, frame.room[2].xyz)) * way;
        light = textureSampleLevel(picture, repeating, on_sphere(own, 0.0), 0.0).rgb;
    }
    if frame.light.z > 0.0 {
        light += around(way);
    }
    return vec4f(dither(light * frame.light.y, seen.clip.xy), 1.0);
}

struct Dot {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
    @location(1) colour: vec3f,
    @location(2) moon: f32,
}

@vertex
fn star(
    @builtin(vertex_index) k: u32,
    @location(0) way: vec4f,
    @location(1) colour: vec4f,
) -> Dot {
    let corner = vec2f(f32(k & 1u), f32(k >> 1u)) * 2.0 - 1.0;
    let to = normalize((frame.room * vec4f(way.xyz, 0.0)).xyz);
    // Never smaller than the pixels can hold: then it would flicker as the head moves. It is fainter instead.
    let size = max(way.w, 1.25 * frame.eye.w);
    let side = normalize(cross(to, vec3f(0.0, 1.0, 0.001)));
    let up = cross(side, to);
    let wide = select(2.3, 1.12, colour.w > 0.5);
    var out: Dot;
    out.clip = frame.clip * vec4f(to + (side * corner.x + up * corner.y) * size * wide, 0.0);
    out.clip.z = out.clip.w;
    out.at = corner * wide;
    out.colour = colour.rgb * (way.w * way.w) / (size * size) * frame.light.y;
    out.moon = colour.w;
    return out;
}

fn spot(at: vec2f, middle: vec2f, size: f32) -> f32 {
    let off = (at - middle) / size;
    return exp(-dot(off, off));
}

@fragment
fn dot_(seen: Dot) -> @location(0) vec4f {
    let far = length(seen.at);
    if seen.moon < 0.5 {
        return vec4f(seen.colour * max(exp(-far * far * 1.3) - 0.002, 0.0), 0.0);
    }
    let soft = max(fwidth(far), 0.02);
    let disc = 1.0 - smoothstep(1.0 - soft, 1.0 + soft, far);
    // Its seas, as soft grey patches, and a little darker at its edge.
    let seas = spot(seen.at, vec2f(-0.35, 0.35), 0.34) * 0.9 + spot(seen.at, vec2f(0.12, 0.42), 0.24)
        + spot(seen.at, vec2f(0.38, 0.22), 0.22) * 0.9 + spot(seen.at, vec2f(-0.55, -0.05), 0.30) * 0.7
        + spot(seen.at, vec2f(-0.20, -0.45), 0.20) * 0.6 + spot(seen.at, vec2f(0.62, 0.05), 0.15) * 0.6;
    let round = sqrt(max(1.0 - far * far, 0.0));
    return vec4f(seen.colour * (disc * (0.62 + 0.38 * round) * (1.0 - 0.36 * min(seas, 1.0))), 0.0);
}
