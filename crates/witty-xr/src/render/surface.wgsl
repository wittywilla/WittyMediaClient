// A picture somewhere in the room: a bent panel, or the inside of a sphere. And small flat pictures, marks and rays.

@group(1) @binding(0) var<uniform> item: Item;
@group(1) @binding(1) var smooth_: sampler;
@group(1) @binding(2) var picture: texture_2d<f32>;

// The picture's own numbers back to light.
fn to_light(c: vec3f) -> vec3f {
    let low = c / 12.92;
    let high = pow((max(c, vec3f(0.04045)) + 0.055) / 1.055, vec3f(2.4));
    return select(high, low, c <= vec3f(0.04045));
}

// One place of the picture inside `part` of it. It has no smaller sizes, so where it is drawn smaller than it is, more of it is
// read: on squares of the numbers, which is near enough to light.
fn read(uv: vec2f, part: vec4f, size: vec2f) -> vec4f {
    let at = part.xy + uv * part.zw;
    let dx = dpdx(at);
    let dy = dpdy(at);
    let least = part.xy + 0.5 / size;
    let most = part.xy + part.zw - 0.5 / size;
    let many = max(length(dx * size), length(dy * size));
    var sum = vec4f(0.0);
    if many <= 1.05 {
        let one = textureSampleLevel(picture, smooth_, clamp(at, least, most), 0.0);
        sum = vec4f(one.rgb * one.rgb, one.a);
    } else {
        // Four reads turned a little against the pixel, each of four texels itself; sixteen when it is much smaller.
        let steps = select(2, 4, many > 3.2);
        let each = 1.0 / f32(steps);
        for (var y = 0; y < steps; y++) {
            for (var x = 0; x < steps; x++) {
                let grid = (vec2f(f32(x), f32(y)) + 0.5) * each - 0.5;
                let off = vec2f(grid.x + grid.y * each, grid.y - grid.x * each);
                let place = clamp(at + dx * off.x + dy * off.y, least, most);
                let one = textureSampleLevel(picture, smooth_, place, 0.0);
                sum += vec4f(one.rgb * one.rgb, one.a);
            }
        }
        sum *= each * each;
    }
    let colour = sqrt(sum.rgb);
    if sum.a >= 0.999 {
        return vec4f(to_light(colour), 1.0);
    }
    // It was multiplied by its alpha as numbers, and not as light.
    let alpha = max(sum.a, 1e-4);
    return vec4f(to_light(min(colour / alpha, vec3f(1.0))) * sum.a, sum.a);
}

struct Seen {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
}

// a: the part of the picture. b: a panel's width, height, radius (0: flat) and corner, or a sphere's radius, width, top and
// bottom. c: whether it is a sphere, how much it is seen, whether nothing shows through it. d: the picture's size.
@vertex
fn surface(@location(0) uv: vec2f) -> Seen {
    var at: vec3f;
    if item.c.x > 0.5 {
        let turn = (uv.x - 0.5) * item.b.y;
        let rise = mix(item.b.z, item.b.w, uv.y);
        at = vec3f(sin(turn) * cos(rise), sin(rise), -cos(turn) * cos(rise)) * item.b.x;
    } else {
        at = vec3f((uv.x - 0.5) * item.b.x, (0.5 - uv.y) * item.b.y, 0.0);
        if item.b.z > 0.0 {
            let angle = at.x / item.b.z;
            at.x = item.b.z * sin(angle);
            at.z = item.b.z * (1.0 - cos(angle));
        }
    }
    var out: Seen;
    out.clip = frame.clip * (item.place * vec4f(at, 1.0));
    out.uv = uv;
    return out;
}

// How much of a pixel is inside the rounded corners.
fn inside(uv: vec2f, size: vec2f, corner: f32) -> f32 {
    let at = abs((uv - 0.5) * size) - size * 0.5 + corner;
    let far = length(max(at, vec2f(0.0))) + min(max(at.x, at.y), 0.0) - corner;
    return clamp(0.5 - far / max(fwidth(far), 1e-6), 0.0, 1.0);
}

fn cover(uv: vec2f) -> f32 {
    if item.c.x > 0.5 {
        return item.c.y;
    }
    return inside(uv, item.b.xy, item.b.w) * item.c.y;
}

@fragment
fn shown(seen: Seen) -> @location(0) vec4f {
    var colour = read(seen.uv, item.a, item.d.xy);
    if item.c.z > 0.5 {
        colour.a = 1.0;
    }
    return colour * cover(seen.uv);
}

// The runtime shows the picture itself, under this one.
@fragment
fn hole(seen: Seen) -> @location(0) vec4f {
    return vec4f(0.0, 0.0, 0.0, cover(seen.uv));
}

struct Mark {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
}

// a: one end and half its width. b: the other end and its kind. c: its colour and how much of it is seen. d: more, by kind.
// 0: a ray. 1: a dot. 2: a ring on the floor. 3: a small light along a line. 4: a name.
@vertex
fn mark(@builtin(vertex_index) k: u32) -> Mark {
    let corner = vec2f(f32(k & 1u), f32(k >> 1u));
    let kind = i32(item.b.w);
    var at: vec3f;
    var out: Mark;
    out.at = corner * 2.0 - 1.0;
    if kind == 0 || kind == 3 {
        let along = item.b.xyz - item.a.xyz;
        var here = mix(item.a.xyz, item.b.xyz, corner.y);
        let to = normalize(frame.eye.xyz - here);
        let side = normalize(cross(along, to) + vec3f(1e-6, 0.0, 0.0));
        var wide = item.a.w;
        if kind == 0 {
            // It keeps at least a pixel and a half to each side, however far it goes.
            wide = max(wide, 1.5 * frame.eye.w * distance(frame.eye.xyz, here));
        } else {
            here += normalize(along) * out.at.y * wide + to * item.d.z;
        }
        at = here + side * out.at.x * wide;
        out.at.y = corner.y;
        if kind == 3 {
            let long = length(along);
            out.at = vec2f(out.at.x * wide, mix(-wide, long + wide, corner.y));
        }
    } else if kind == 2 {
        at = item.a.xyz + vec3f(out.at.x, 0.0, out.at.y) * item.a.w;
    } else {
        let to = normalize(frame.eye.xyz - item.a.xyz);
        var up = vec3f(0.0, 1.0, 0.0);
        let side = normalize(cross(up, to) + vec3f(1e-6, 0.0, 0.0));
        var size = item.d.xy;
        if kind == 1 {
            up = cross(to, side);
            size = vec2f(max(item.a.w, 3.0 * frame.eye.w) * distance(frame.eye.xyz, item.a.xyz));
        }
        at = item.a.xyz + side * out.at.x * size.x + up * out.at.y * size.y + to * item.d.z;
    }
    out.clip = frame.clip * vec4f(at, 1.0);
    return out;
}

@fragment
fn marked(seen: Mark) -> @location(0) vec4f {
    let kind = i32(item.b.w);
    // Asked for here, where every pixel comes by.
    let name = read(vec2f(seen.at.x * 0.5 + 0.5, 0.5 - seen.at.y * 0.5), vec4f(0.0, 0.0, 1.0, 1.0), max(item.e.xy, vec2f(1.0)));
    let far = length(seen.at);
    let step = max(fwidth(far), 1e-5);
    var much = 0.0;
    var colour = item.c.rgb;
    if kind == 0 {
        // Faint at the hand, whole a little further, and then fading out.
        let t = seen.at.y;
        let edge = 1.0 - seen.at.x * seen.at.x;
        much = edge * edge * smoothstep(0.0, 0.10, t) * mix(1.0, item.d.x, smoothstep(0.05, 1.0, t));
    } else if kind == 1 {
        // A light dot with a soft dark edge, to be seen on white and on black.
        let dot_ = 1.0 - smoothstep(0.52 - step, 0.52 + step, far);
        let dark = 0.45 * (1.0 - smoothstep(0.50, 1.0, far));
        much = max(dot_, dark);
        colour *= dot_ / max(much, 1e-4);
    } else if kind == 2 {
        let ring = exp(-pow((far - 0.70) / 0.060, 2.0)) + 0.30 * exp(-pow((far - 0.70) / 0.16, 2.0));
        much = ring * (1.0 - smoothstep(0.90, 1.0, far)) + 0.10 * (1.0 - smoothstep(0.0, 0.70, far));
    } else if kind == 3 {
        let long = item.d.w;
        let off = vec2f(seen.at.x, seen.at.y - clamp(seen.at.y, 0.0, long));
        let r = length(off);
        let core = 1.0 - smoothstep(item.d.x * 0.7, item.d.x * 1.15, r);
        let glow = pow(max(1.0 - r / item.a.w, 0.0), 3.0) * 0.26;
        colour = mix(colour, vec3f(1.0), core * 0.35);
        // The glow is light, and covers nothing.
        return vec4f(colour * max(core, glow), core) * item.c.a;
    } else {
        return name * item.c.a;
    }
    much *= item.c.a;
    return vec4f(colour * much, much);
}

struct Closing {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn closing(@builtin(vertex_index) k: u32) -> Closing {
    let at = vec2f(f32(k & 1u) * 4.0 - 1.0, f32(k >> 1u) * 4.0 - 1.0);
    let half = at * 0.5 + 0.5;
    var out: Closing;
    out.clip = vec4f(at, 0.0, 1.0);
    out.at = vec2f(mix(frame.edges.x, frame.edges.y, half.x), mix(frame.edges.w, frame.edges.z, half.y));
    return out;
}

// The view closes in from its edges, by angle and so the same for both eyes.
@fragment
fn closed(seen: Closing) -> @location(0) vec4f {
    let angle = atan(length(seen.at));
    let much = item.a.x;
    let open = mix(1.15, 0.33, much);
    let shut = mix(1.55, 0.68, much);
    let one = fract(52.9829189 * fract(dot(floor(seen.clip.xy), vec2f(0.06711056, 0.00583715))));
    return vec4f(0.0, 0.0, 0.0, clamp(smoothstep(open, shut, angle) * min(much * 4.0, 1.0) + (one - 0.5) / 255.0, 0.0, 1.0));
}
