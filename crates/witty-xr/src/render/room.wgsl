// The room, and the controllers. Its light is worked out at its points: baked, but for the film's.

struct Point {
    @location(0) at: vec3f,
    @location(1) uv: vec2f,
    @location(2) normal: vec4f,
    @location(3) colour: vec4f,
    @location(4) lamps: vec4f,
    @location(5) still: vec4f,
    @location(6) film: vec4f,
    @location(7) grain: vec4f,
}

struct Seen {
    @builtin(position) clip: vec4f,
    @location(0) at: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) colour: vec3f,
    @location(4) light: vec3f,
    @location(5) own: vec3f,
    @location(6) grain: vec4f,
    @location(7) mirror: f32,
}

@vertex
fn in_room(point: Point) -> Seen {
    let at = (frame.room * vec4f(point.at, 1.0)).xyz;
    let normal = normalize((frame.room * vec4f(point.normal.xyz, 0.0)).xyz);
    let colour = point.colour.rgb * point.colour.rgb;
    let open = point.lamps.a;
    var light = point.lamps.rgb * point.lamps.rgb * 4.0 * frame.light.x + point.still.rgb * point.still.rgb * 4.0;
    light += film_on(at, normal, point.film.rgb);
    light += frame.average.rgb * point.still.a * point.still.a;
    // A breath of light, so that the dark is never nothing at all.
    light += vec3f(0.0060, 0.0062, 0.0075) * open;
    if frame.light.z > 0.0 {
        light += around(normalize(at - frame.head.xyz)) * open;
    }
    for (var k = 0; k < i32(frame.light.w); k++) {
        let way = frame.guests[k * 2].xyz - at;
        let far = max(dot(way, way), 1e-4);
        let falls = max(dot(normal, way * inverseSqrt(far)) * 0.75 + 0.25, 0.0);
        light += frame.guests[k * 2 + 1].rgb * (0.030 * falls * open / (far + 0.02));
    }
    var out: Seen;
    out.clip = frame.clip * vec4f(at, 1.0);
    out.at = at;
    out.normal = normal;
    out.uv = point.uv;
    out.colour = colour;
    out.light = light;
    out.own = colour * (point.colour.a * frame.light.x + max(point.normal.w, 0.0));
    out.grain = point.grain;
    out.mirror = dot(point.film.rgb, vec3f(1.0 / 3.0)) * open;
    return out;
}

@fragment
fn room(seen: Seen) -> @location(0) vec4f {
    let normal = normalize(seen.normal);
    let sight = seen.at - frame.eye.xyz;
    let view = normalize(sight);
    let edge = 1.0 - clamp(abs(dot(normal, view)), 0.0, 1.0);
    // The grain is softened by its smaller sizes with distance, down to nothing.
    let grain = textureSample(grain_map, repeating, seen.uv).rgb - 0.5;
    let marks = 1.0 + dot(grain, seen.grain.rgb * vec3f(0.9, 1.15, 0.22));
    // Cloth catches light along its edges.
    let edge2 = edge * edge;
    var light = seen.colour * marks * seen.light * (1.0 + 1.1 * seen.grain.x * edge2 * edge);
    // The film mirrored in what is smooth: a soft patch where the mirrored look meets it.
    if frame.shape.z > 0.0 && seen.grain.a > 0.02 {
        let way = reflect(view, normal);
        let to = (frame.film * vec4f(way, 0.0)).xyz;
        let at = (frame.film * vec4f(seen.at, 1.0)).xyz;
        let far = -at.z / min(to.z, -1e-3);
        if to.z < 0.0 && far > 0.0 {
            let hit = at.xy + to.xy * far;
            let soft = 0.10 + far * 0.20;
            let over = abs(hit) - frame.shape.xy;
            let inside = (1.0 - smoothstep(-soft, soft, over.x)) * (1.0 - smoothstep(-soft, soft, over.y));
            let third = clamp(hit.x / frame.shape.x * 1.5, -1.0, 1.0);
            let row = smoothstep(-0.6, 0.6, -hit.y / frame.shape.y);
            let left = mix(frame.patches[0].colour.rgb, frame.patches[3].colour.rgb, row);
            let middle = mix(frame.patches[1].colour.rgb, frame.patches[4].colour.rgb, row);
            let right = mix(frame.patches[2].colour.rgb, frame.patches[5].colour.rgb, row);
            let colour = mix(middle, select(left, right, third > 0.0), smoothstep(0.0, 1.0, abs(third)));
            let bright = 0.05 + 0.95 * edge2 * edge2 * edge;
            light += colour * (inside * bright * seen.grain.a * seen.mirror * (1.0 + grain.y * seen.grain.y));
        }
    }
    light = light / (1.0 + 0.18 * light) + seen.own;
    return vec4f(dither(light * frame.light.y, seen.clip.xy), 1.0);
}

@group(1) @binding(0) var<uniform> item: Item;

// A controller has a small light of its own, from above: it has to be found in the darkest room.
@vertex
fn carried(point: Point) -> Seen {
    let at = (item.place * vec4f(point.at, 1.0)).xyz;
    let normal = normalize((item.place * vec4f(point.normal.xyz, 0.0)).xyz);
    var out: Seen;
    out.clip = frame.clip * vec4f(at, 1.0);
    out.at = at;
    out.normal = normal;
    out.uv = point.uv * 4.0;
    out.colour = point.colour.rgb * point.colour.rgb;
    let up = normal.y * 0.5 + 0.5;
    let base = mix(vec3f(0.050, 0.056, 0.072), vec3f(0.215, 0.220, 0.232), up * up) * (0.75 + 0.9 * frame.light.x);
    out.light = base + film_on(at, normal, vec3f(0.6));
    out.own = out.colour * max(point.normal.w, 0.0) * item.a.x;
    out.grain = vec4f(point.grain.xyz, 0.0);
    out.mirror = point.grain.a;
    return out;
}

@fragment
fn thing(seen: Seen) -> @location(0) vec4f {
    let normal = normalize(seen.normal);
    let view = normalize(seen.at - frame.eye.xyz);
    let edge = 1.0 - clamp(-dot(normal, view), 0.0, 1.0);
    // One soft shine from above and behind the person.
    let shine = pow(max(dot(reflect(view, normal), normalize(vec3f(0.25, 0.9, 0.35))), 0.0), 18.0);
    var light = seen.colour * seen.light + seen.own;
    light += vec3f(0.55, 0.62, 0.75) * (0.10 * edge * edge * edge + 0.20 * shine * seen.mirror) * (0.4 + frame.light.x);
    return vec4f(dither(light, seen.clip.xy), 1.0);
}
