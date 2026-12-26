// The television sets. Everything on them is one draw: what a point is made of is in the point.

struct Frame {
    clip: mat4x4f,
    /// From a place to the lamp's own picture of what it shines on.
    lamp: mat4x4f,
    /// The eye, and how light the whole is.
    eye: vec4f,
    /// The one lamp that throws a clear shadow, how light it is, and how soft its shadow's edge is.
    lamp_at: vec4f,
    lamp_colour: vec4f,
    /// Where the light around was seen from, its walls, and how much of it there is. The first wall has the time, in seconds.
    probe: vec4f,
    least: vec4f,
    most: vec4f,
    soft: array<vec4f, 9>,
}

struct Skin {
    tint_coat: vec4f,
    sheet: vec4f,
    rough: vec4f,
    glow: vec4f,
    more: vec4f,
    last: vec4f,
}

struct Item {
    place: mat4x4f,
    /// The picture's average light, and how much of it there is.
    shine: vec4f,
    /// Its middle on the set, and how high the picture is (below 0: how much of the dot is left); then half its size, how much
    /// of the picture there is, and how much static.
    screen_at: vec4f,
    screen_half: vec4f,
    /// On, grey instead of coloured, how strong its lines are, and how far the picture is behind the glass.
    screen: vec4f,
    /// The channel, how much of it is seen, how it is drawn (0 as white light, 1 as green), and one more than what comes after
    /// its point (0: nothing does).
    channel: vec4f,
    /// How strong the band of interference is, and 1 for a remote; the rest is free.
    more: vec4f,
    /// The floor's shade: how far it reaches, and how dark it is.
    shade: vec4f,
    /// A key that is pressed: its middle and half its size; then how far it goes in, and which part it is one of.
    dip: vec4f,
    dip_by: vec4f,
    parts: array<mat4x4f, 32>,
    skins: array<Skin, 32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var around: texture_2d<f32>;
@group(0) @binding(2) var around_with: sampler;
@group(0) @binding(3) var shadow: texture_depth_2d;
@group(0) @binding(4) var shadow_with: sampler_comparison;

@group(1) @binding(0) var<uniform> item: Item;
@group(1) @binding(1) var colours: texture_2d_array<f32>;
@group(1) @binding(2) var reliefs: texture_2d_array<f32>;
@group(1) @binding(3) var again: sampler;
@group(1) @binding(4) var picture: texture_2d<f32>;
@group(1) @binding(5) var once: sampler;
@group(1) @binding(6) var shade_map: texture_2d<f32>;
@group(1) @binding(7) var numbers: texture_2d<f32>;

const PI: f32 = 3.14159265;
/// How light the set's own key, fill and back light are.
const KEY: f32 = 0.85;
const FILL: f32 = 0.30;
const RIM: f32 = 0.40;

struct Point {
    @location(0) at: vec3f,
    @location(1) uv: vec2f,
    @location(2) normal: vec2f,
    @location(3) along: vec4f,
    @location(4) kind: vec4u,
}

struct Seen {
    @builtin(position) clip: vec4f,
    @location(0) at: vec3f,
    @location(1) uv: vec2f,
    @location(2) normal: vec3f,
    @location(3) along: vec4f,
    @location(4) open: vec2f,
    @location(5) shine: vec3f,
    @location(6) @interpolate(flat) skin: u32,
    @location(7) lit: vec4f,
    @location(8) own: vec3f,
}

fn unfolded(e: vec2f) -> vec3f {
    var n = vec3f(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}

// A point as it is with the pressed key down.
fn dipped(point: Point) -> vec4f {
    let on = abs(point.at.xy - item.dip.xy) < item.dip.zw;
    let down = item.dip_by.x > 0.0 && point.kind.y == u32(item.dip_by.y) && all(on);
    return vec4f(point.at.xy, point.at.z - select(0.0, item.dip_by.x, down), 1.0);
}

@vertex
fn standing(point: Point) -> Seen {
    let part = item.place * item.parts[point.kind.y];
    let at = (part * dipped(point)).xyz;
    var out: Seen;
    out.at = at;
    out.clip = frame.clip * vec4f(at, 1.0);
    out.uv = point.uv;
    out.normal = normalize((part * vec4f(unfolded(point.normal), 0.0)).xyz);
    out.along = vec4f(normalize((part * vec4f(point.along.xyz, 0.0)).xyz), point.along.w);
    out.open = vec2f(point.kind.zw) / 255.0;
    out.skin = point.kind.x;
    out.lit = frame.lamp * vec4f(at + out.normal * 0.0015, 1.0);
    out.own = point.at;
    // The picture's light on what is around it: from four places on the glass.
    var shine = vec3f(0.0);
    if item.shine.w > 0.0 {
        for (var k = 0; k < 4; k++) {
            let on = vec3f(f32(k & 1) - 0.5, f32(k >> 1) - 0.5, 0.0) * item.screen_half.xyz + item.screen_at.xyz;
            let way = (item.place * vec4f(on, 1.0)).xyz - at;
            let far = max(dot(way, way), 1e-4);
            let to = way * inverseSqrt(far);
            let out_of = max(-dot((item.place * vec4f(0.0, 0.0, 1.0, 0.0)).xyz, to), 0.0);
            let area = item.screen_half.x * item.screen_half.y;
            shine += item.shine.rgb * (max(dot(out.normal, to), 0.0) * out_of * area / (PI * far + area));
        }
    }
    out.shine = shine * item.shine.w;
    return out;
}

@vertex
fn thrown(point: Point) -> @builtin(position) vec4f {
    return frame.lamp * (item.place * item.parts[point.kind.y] * dipped(point));
}

fn soft_light(n: vec3f) -> vec3f {
    let s = &frame.soft;
    return max(
        (*s)[0].rgb + (*s)[1].rgb * n.y + (*s)[2].rgb * n.z + (*s)[3].rgb * n.x + (*s)[4].rgb * (n.x * n.y)
            + (*s)[5].rgb * (n.y * n.z) + (*s)[6].rgb * (3.0 * n.z * n.z - 1.0) + (*s)[7].rgb * (n.x * n.z)
            + (*s)[8].rgb * (n.x * n.x - n.y * n.y),
        vec3f(0.0),
    ) * frame.probe.w;
}

// What is mirrored from a place: where the look meets the walls, as seen from where the light around was seen.
fn mirrored(at: vec3f, way: vec3f, rough: f32) -> vec3f {
    let over = 1.0 / (way + vec3f(1e-6));
    let far = max((frame.most.xyz - at) * over, (frame.least.xyz - at) * over);
    let to = normalize(at + way * max(min(far.x, min(far.y, far.z)), 0.05) - frame.probe.xyz);
    let on = vec2f(0.5 + atan2(to.x, -to.z) / (2.0 * PI), 0.5 - asin(clamp(to.y, -1.0, 1.0)) / PI);
    return textureSampleLevel(around, around_with, on, rough * 5.0).rgb * frame.probe.w;
}

// How the lamp's distance changes along what is lit, so that a wide look around doesn't take a slope for its own shadow.
fn slope_of(lit: vec4f) -> vec2f {
    let p = lit.xyz / lit.w;
    let a = dpdx(p);
    let b = dpdy(p);
    let whole = a.x * b.y - a.y * b.x;
    if abs(whole) < 1e-14 {
        return vec2f(0.0);
    }
    let slope = vec2f(b.y * a.z - a.y * b.z, a.x * b.z - b.x * a.z) / whole;
    return slope * min(1.0, 0.8 / max(length(slope), 1e-6));
}

fn in_lamp(lit: vec4f, slope: vec2f, facing: f32) -> f32 {
    let p = lit.xyz / lit.w;
    let on = vec2f(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    if any(on < vec2f(0.0)) || any(on > vec2f(1.0)) || lit.w <= 0.0 || p.z >= 1.0 {
        return 1.0;
    }
    let size = frame.lamp_colour.w;
    let deep = p.z - 0.00006 - 0.00012 * (1.0 - facing);
    var sum = 0.0;
    for (var k = 0; k < 12; k++) {
        let r = sqrt((f32(k) + 0.5) / 12.0) * size;
        let turn = f32(k) * 2.399963;
        let by = vec2f(cos(turn), sin(turn)) * r;
        let own = dot(slope, vec2f(by.x, -by.y) * 2.0);
        sum += textureSampleCompareLevel(shadow, shadow_with, on + by, deep + own - abs(own) * 0.05);
    }
    return sum / 12.0;
}

fn shape(n: f32, much: f32) -> f32 {
    let a = much * much;
    let d = n * n * (a - 1.0) + 1.0;
    return a / (PI * d * d);
}

// How much is mirrored at an angle: what is needed for the light all around.
fn part_mirrored(f0: vec3f, rough: f32, nv: f32) -> vec3f {
    let r = rough * vec4f(-1.0, -0.0275, -0.572, 0.022) + vec4f(1.0, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let ab = vec2f(-1.04, 1.04) * a + r.zw;
    return f0 * ab.x + vec3f(ab.y);
}

fn lamp_mirrored(n: vec3f, v: vec3f, l: vec3f, rough: f32, f0: vec3f) -> vec3f {
    let h = normalize(v + l);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 1e-3);
    let much = max(rough * rough, 0.004);
    let k = much * 0.5;
    let f = f0 + (vec3f(1.0) - f0) * pow(1.0 - max(dot(v, h), 0.0), 5.0);
    let g = 1.0 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k) * 4.0);
    return f * (min(shape(max(dot(n, h), 0.0), much), 60.0) * g * nl);
}

// As the rooms have it up to a middle light, and then softly to white.
fn shown(light: vec3f) -> vec3f {
    let x = max(light, vec3f(0.0)) * frame.eye.w;
    let knee = vec3f(0.55);
    let over = max(x - knee, vec3f(0.0));
    return min(x, knee) + (vec3f(1.0) - knee) * (over / (over + (vec3f(1.0) - knee)));
}

fn dither(colour: vec3f, pixel: vec2f) -> vec3f {
    let one = fract(52.9829189 * fract(dot(floor(pixel), vec2f(0.06711056, 0.00583715))));
    let root = sqrt(max(colour, vec3f(0.0))) + (one - 0.5) / 255.0;
    return max(root, vec3f(0.0)) * max(root, vec3f(0.0));
}

struct Made {
    colour: vec3f,
    light: vec3f,
}

fn lighten(seen: Seen, front: bool) -> vec4f {
    let skin = item.skins[seen.skin];
    let lit_slope = slope_of(seen.lit);
    var flat_normal = normalize(seen.normal);
    if !front {
        flat_normal = -flat_normal;
    }
    let sight = seen.at - frame.eye.xyz;
    let v = -normalize(sight);

    var uv = seen.uv * select(vec2f(1.0), skin.sheet.yz, skin.sheet.y > 0.0);
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    var turn = vec2f(1.0);
    if skin.last.x > 0.5 {
        // Every second leaf is turned over.
        let half = fract(uv * 0.5) * 2.0;
        turn = select(vec2f(1.0), vec2f(-1.0), half > vec2f(1.0));
        uv = 1.0 - abs(1.0 - half);
    }
    let sheet = i32(skin.sheet.x);
    let paint = textureSampleGrad(colours, again, uv, sheet, dx * turn, dy * turn);
    let relief = textureSampleGrad(reliefs, again, uv, sheet, dx * turn, dy * turn);

    let along = normalize(seen.along.xyz - flat_normal * dot(seen.along.xyz, flat_normal));
    let across = cross(flat_normal, along) * seen.along.w;
    let slope = (relief.xy * 2.0 - 1.0) * skin.sheet.w * turn;
    // The sheets are painted from the top down.
    let normal = normalize(flat_normal + along * slope.x + across * slope.y);

    var albedo = paint.rgb * skin.tint_coat.rgb;
    var metal = clamp(skin.rough.z + relief.a, 0.0, 1.0);
    var rough = mix(skin.rough.x, skin.rough.y, paint.a);
    var coat = skin.tint_coat.w;
    var coat_rough = max(skin.more.x * (1.0 + 1.4 * (paint.a - 0.45)), 0.015);
    let open = seen.open.x * relief.b;

    // Edges are worn by years of hands, and dust stays where no cloth comes, and on what looks up.
    let blot = textureSampleLevel(colours, again, seen.uv * 3.1 + seen.own.xy, 3, 2.0).a;
    let worn = skin.more.z * smoothstep(0.45, 0.95, seen.open.y + 0.6 * (blot - 0.5));
    albedo = mix(albedo, albedo * 1.7 + 0.02, worn * (1.0 - metal));
    rough = mix(rough, 0.62, worn * 0.6);
    coat *= 1.0 - 0.6 * worn;
    let lies = smoothstep(0.55, 1.0, flat_normal.y) * 0.35 + (1.0 - smoothstep(0.10, 0.55, seen.open.x)) * 0.65;
    let dust = skin.more.w * lies * (0.55 + 0.9 * blot) * 0.55;
    albedo = mix(albedo, vec3f(0.17, 0.155, 0.135), dust * 0.55);
    metal *= 1.0 - 0.5 * dust;
    rough = mix(rough, 0.9, dust * 0.6);
    coat *= 1.0 - 0.75 * dust;
    coat_rough = mix(coat_rough, 0.5, dust * 0.5);

    // Where the surface turns within a pixel it can't be mirrored clearly.
    let turns = dpdx(seen.normal);
    let turns2 = dpdy(seen.normal);
    let spread = min(0.5 * (dot(turns, turns) + dot(turns2, turns2)), 0.25);
    rough = sqrt(sqrt(clamp(pow(rough, 4.0) + spread, 0.0, 1.0)));
    coat_rough = sqrt(sqrt(clamp(pow(coat_rough, 4.0) + spread, 0.0, 1.0)));

    let nv = max(dot(normal, v), 1e-3);
    let f0 = mix(vec3f(skin.glow.w), albedo, metal);
    let matte = albedo * (1.0 - metal);

    // The light all around.
    let a = 2.0404 * matte - 0.3324;
    let b = -4.7951 * matte + 0.6417;
    let c = 2.7552 * matte + 0.6903;
    let shut = max(vec3f(open), ((open * a + b) * open + c) * open);
    var light = matte * soft_light(normal) * shut;
    var bounce = reflect(-v, normal);
    if skin.more.y > 0.0 {
        // Spun metal draws what it mirrors out across its grain.
        let grain = normalize(cross(cross(along, v), along));
        bounce = reflect(-v, normalize(mix(normal, grain, skin.more.y * 0.75)));
    }
    let hidden = clamp(pow(nv + open, exp2(-16.0 * rough - 1.0)) - 1.0 + open, 0.0, 1.0);
    // Nothing is mirrored from under the surface.
    let over = clamp(1.0 + 1.3 * dot(bounce, flat_normal), 0.0, 1.0);
    let part = part_mirrored(f0, rough, nv);
    let around_light = mirrored(seen.at, bounce, rough);
    light += around_light * part * (hidden * over * over);

    // The lamp.
    let way = frame.lamp_at.xyz - seen.at;
    let far = dot(way, way);
    let l = way * inverseSqrt(far);
    let nl = dot(normal, l);
    let facing = dot(flat_normal, l);
    let lit = select(0.0, in_lamp(seen.lit, lit_slope, clamp(facing, 0.0, 1.0)), facing > 0.0) * smoothstep(0.0, 0.12, facing);
    let lamp = frame.lamp_colour.rgb * (lit / far);
    let narrow = rough + 0.04;
    light += lamp * (matte / PI * max(nl, 0.0) + lamp_mirrored(normal, v, l, narrow, f0));

    // A soft key and fill of the set's own, so that its materials can be read in any room: from before it, high to the
    // left and low to the right, and a little from behind for who walks round it. A remote has them from the eye's side,
    // however it is held. Nothing else in the room gets them.
    var ahead = normalize(item.place[2].xyz);
    var side = normalize(item.place[0].xyz);
    if item.more.y > 0.5 {
        ahead = v;
        side = normalize(cross(vec3f(0.0, 1.0, 0.0), v) + vec3f(1e-4, 0.0, 0.0));
    }
    let up = vec3f(0.0, 1.0, 0.0);
    let soft_narrow = max(rough, 0.34);
    var comes = array<vec3f, 3>(
        ahead * 0.80 - side * 0.70 + up * 0.70,
        ahead * 0.70 + side * 0.90 + up * 0.10,
        -ahead * 0.80 + side * 0.35 + up * 0.60,
    );
    var strong = array<vec3f, 3>(
        vec3f(1.0, 0.93, 0.83) * KEY,
        vec3f(0.84, 0.90, 1.0) * FILL,
        vec3f(1.0, 0.96, 0.92) * RIM,
    );
    for (var k = 0; k < 3; k++) {
        let to = normalize(comes[k]);
        // Wrapped a little past the edge, as light from something wide is.
        let wide = clamp((dot(normal, to) + 0.25) / 1.25, 0.0, 1.0);
        light += strong[k] * (matte * wide + lamp_mirrored(normal, v, to, soft_narrow, f0)) * open;
    }

    // The picture.
    light += seen.shine * (matte + f0 * 0.35 * (1.0 - rough));

    // Cloth catches light along its threads.
    if skin.rough.w > 0.0 {
        let edge = pow(1.0 - nv, 3.0);
        light += albedo * soft_light(normal) * (skin.rough.w * edge * open * 2.0);
    }
    // The lacquer over it.
    if coat > 0.0 {
        let cv = max(dot(flat_normal, v), 1e-3);
        let f = part_mirrored(vec3f(0.04), coat_rough, cv).x * coat;
        let smooth_normal = normalize(flat_normal + (along * slope.x + across * slope.y) * 0.35);
        let mirror = reflect(-v, smooth_normal);
        let hides = clamp(pow(cv + seen.open.x, exp2(-16.0 * coat_rough - 1.0)) - 1.0 + seen.open.x, 0.0, 1.0);
        light = light * (1.0 - f) * (1.0 - f)
            + mirrored(seen.at, mirror, coat_rough) * (f * hides)
            + lamp * lamp_mirrored(smooth_normal, v, l, coat_rough + 0.04, vec3f(0.04)) * coat;
    }
    light += skin.glow.rgb * paint.rgb * (0.3 + 0.7 * nv);
    return vec4f(light, 1.0);
}

@fragment
fn solid(seen: Seen, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    return vec4f(dither(shown(lighten(seen, front).rgb), seen.clip.xy), 1.0);
}

// What is seen through: its own colour thinly, and all that it mirrors.
@fragment
fn clear(seen: Seen, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let cover = 1.0 - item.skins[seen.skin].last.y;
    return vec4f(shown(lighten(seen, front).rgb), cover);
}

fn hash(p: vec3f) -> f32 {
    let q = fract(p * vec3f(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

// Static: small soft grain that changes a few times a second, each grain in its own time, so that all of it together stays
// as light as it was. Where the grains are too small to be told apart they are that even light.
fn snow(uv: vec2f) -> vec3f {
    let wide = item.screen_half.x / item.screen_half.y;
    let on = uv * vec2f(120.0 * wide, 135.0);
    let cell = floor(on);
    let own = hash(vec3f(cell, 7.0));
    let time = frame.least.w * 7.0 + own * 5.0;
    let step_ = floor(time);
    let one = hash(vec3f(cell, step_ % 211.0));
    let next = hash(vec3f(cell, (step_ + 1.0) % 211.0));
    let grain = mix(one, next, smoothstep(0.0, 1.0, time - step_));
    let small = clamp(1.5 - max(fwidth(on.x), fwidth(on.y)) * 1.1, 0.0, 1.0);
    return mix(vec3f(0.92, 1.0, 1.08), vec3f(1.0), item.screen.y) * (0.15 + (grain - 0.5) * 0.62 * small);
}

// How near a point of a row of numbers is to a line of theirs. `many` of them, from the left.
fn digit_at(p: vec2f, value: f32, many: f32) -> f32 {
    if p.x <= 0.0 || p.x >= many || p.y <= 0.0 || p.y >= 1.0 {
        return 0.0;
    }
    let which = clamp(floor(p.x), 0.0, many - 1.0);
    let digit = floor(value / pow(10.0, many - 1.0 - which) + 0.001) % 10.0;
    let cell = clamp(vec2f(p.x - which, p.y), vec2f(0.01), vec2f(0.99));
    return textureSampleLevel(numbers, once, vec2f((digit + cell.x) / 10.0, cell.y), 0.0).r;
}

fn digits(value: f32) -> f32 {
    return select(1.0, 2.0, value > 9.5) + select(0.0, 1.0, value > 99.5) + select(0.0, 1.0, value > 999.5)
        + select(0.0, 1.0, value > 9999.5);
}

@fragment
fn glass(seen: Seen) -> @location(0) vec4f {
    let lit_slope = slope_of(seen.lit);
    let n = normalize(seen.normal);
    let v = normalize(frame.eye.xyz - seen.at);
    let nv = max(dot(n, v), 1e-3);
    let tilt = transpose(mat3x3f(item.place[0].xyz, item.place[1].xyz, item.place[2].xyz)) * v;
    // The picture is on the inside of thick glass.
    let deep = item.screen.w;
    let bent = tilt.xy / max(sqrt(2.31 - 1.0 + tilt.z * tilt.z), 0.4) * deep;
    let uv = seen.uv + vec2f(-bent.x, bent.y) / (2.0 * item.screen_half.xy);
    let off = abs(uv * 2.0 - 1.0);
    let inside = (1.0 - smoothstep(0.985, 1.01, off.x)) * (1.0 - smoothstep(0.985, 1.01, off.y));

    // Off, it is the grey of the powder behind dark glass.
    let blot = textureSampleLevel(colours, again, seen.uv * vec2f(1.7, 1.3), 3, 1.0).a;
    let base = mix(vec3f(0.0035), vec3f(0.062, 0.068, 0.062), min(item.screen.z * 1.5, 1.0));
    let open = mix(0.35, 1.0, seen.open.x);
    var light = base * soft_light(n) * open;

    let on = item.screen.x * inside;
    // All that is sampled by how fast it changes from pixel to pixel comes before anything that not every pixel does.
    let grain = snow(uv);
    let open_ = max(item.screen_at.w, 0.004);
    let in_line = select(1.0 - smoothstep(open_, open_ + 0.02, off.y), 1.0, item.screen_at.w >= 1.0);
    if item.screen_at.w < 0.0 {
        // The dot that is left of the picture.
        let p = (uv - 0.5) * 2.0 * vec2f(item.screen_half.x / item.screen_half.y, 1.0);
        light += vec3f(0.80, 0.92, 1.0) * (1.1 * exp(-dot(p, p) * 1500.0) + 0.05 * exp(-dot(p, p) * 60.0)) * -item.screen_at.w * inside;
    } else if on > 0.0 {
        let whole = vec2f(uv.x, (uv.y - 0.5) / open_ + 0.5);
        // Interference: a soft, faint band that rolls slowly up the picture, which leans a little inside it. It takes
        // eight seconds to pass, so that nothing of it can flicker.
        let rolled = fract(uv.y + frame.least.w * 0.125) - 0.5;
        let band = item.more.x * exp(-rolled * rolled * 60.0);
        let leans = vec2f(band * 0.006 * sin(uv.y * 90.0), 0.0);
        // What the app paints is as a screen is sent it; the light it stands for is what is added up here.
        let sent = textureSampleLevel(picture, once, clamp(whole + leans, vec2f(0.0), vec2f(1.0)), 0.0).rgb;
        var film = pow(sent, vec3f(2.2)) * item.screen_half.z;
        // The set's own contrast and brightness knobs.
        film = max((film - 0.2) * (1.0 + item.more.w) + 0.2, vec3f(0.0)) * (1.0 + item.more.z);
        film *= 1.0 - 0.16 * band;
        let grey = dot(film, vec3f(0.25, 0.65, 0.10));
        film = mix(film, grey * vec3f(0.90, 1.0, 1.10), item.screen.y);
        // The lines it is drawn with, as far as they can be told apart.
        let row = uv.y * 243.0;
        let thin = clamp(1.6 - fwidth(row) * 2.2, 0.0, 1.0) * item.screen.z;
        film *= 1.0 - thin * (0.36 - 0.36 * cos(row * 2.0 * PI)) * (1.0 - 0.5 * grey);
        // Three colours beside each other, on a coloured one.
        let stripe = uv.x * 420.0;
        let near = clamp(1.4 - fwidth(stripe) * 2.4, 0.0, 1.0) * item.screen.z * (1.0 - item.screen.y);
        let three = 0.5 + 0.5 * cos((stripe - vec3f(0.0, 0.333, 0.667)) * 2.0 * PI);
        film *= mix(vec3f(1.0), 0.35 + 1.3 * three, near);
        let edge = 1.0 - 0.30 * item.screen.z * smoothstep(0.55, 1.35, dot(off, off));
        // The powder is never quite black while the beam is on.
        light += (film * 1.35 + grain * item.screen_half.w * 1.4 + vec3f(0.010, 0.012, 0.014) * item.screen.z) * edge * on * in_line;

        if item.channel.y > 0.0 {
            // The number, at the upper right.
            let high = 0.180;
            let wide = high * 0.60 * item.screen_half.y / item.screen_half.x;
            let main = digits(item.channel.x);
            let part = item.channel.w - 1.0;
            let more = select(0.0, 0.45 + digits(part), part >= 0.0);
            let p = vec2f((uv.x - 0.940) / wide + main + more, (uv.y - 0.055) / high);
            if p.x > 0.0 && p.x < main + more && p.y > 0.0 && p.y < 1.0 {
                var far = digit_at(p, item.channel.x, main);
                if part >= 0.0 {
                    far = max(far, digit_at(p - vec2f(main + 0.45, 0.0), part, digits(part)));
                    let point = vec2f((p.x - main - 0.225) * 0.60, p.y - 0.80);
                    far = max(far, clamp(0.5 + (0.075 - length(point)) * 5.0, 0.0, 1.0));
                }
                let soft = max(fwidth(p.y) * 0.8, 0.02);
                let ink = smoothstep(0.5 - soft, 0.5 + soft, far);
                let halo = smoothstep(0.05, 0.5, far) * 0.22;
                let dark = smoothstep(0.30, 0.42, far) * 0.55;
                let colour = mix(vec3f(0.92, 0.98, 1.0), vec3f(0.22, 1.0, 0.30), item.channel.z);
                light = mix(light, light * (1.0 - dark), item.channel.y);
                light = mix(light, colour * 1.1, ink * item.channel.y) + colour * (halo * item.channel.y * 0.5);
            }
        }
    }
    // What the glass mirrors.
    let f = 0.043 + 0.957 * pow(1.0 - nv, 5.0);
    let clean = 0.012 + 0.05 * blot * blot;
    light = light * (1.0 - f) + mirrored(seen.at, reflect(-v, n), clean) * (f * open);
    let way = frame.lamp_at.xyz - seen.at;
    let far = dot(way, way);
    let l = way * inverseSqrt(far);
    let lamp = frame.lamp_colour.rgb * (in_lamp(seen.lit, lit_slope, clamp(dot(n, l), 0.0, 1.0)) / far);
    light += lamp * (base / PI * max(dot(n, l), 0.0) + lamp_mirrored(n, v, l, clean + 0.06, vec3f(0.043)));
    return vec4f(dither(shown(light), seen.clip.xy), 1.0);
}

struct Floor {
    @builtin(position) clip: vec4f,
    @location(0) on: vec2f,
    @location(1) lit: vec4f,
}

@vertex
fn floor_(@builtin(vertex_index) k: u32) -> Floor {
    let on = vec2f(f32(k & 1u), f32(k >> 1u)) * 2.0 - 1.0;
    let at = item.place * vec4f(on.x * item.shade.x, 0.0015, -on.y * item.shade.y, 1.0);
    var out: Floor;
    out.clip = frame.clip * at;
    out.on = vec2f(on.x, -on.y) * 0.5 + 0.5;
    out.lit = frame.lamp * at;
    return out;
}

// Darkens the floor that is there already, a drawn one or the real one.
@fragment
fn shaded(seen: Floor) -> @location(0) vec4f {
    let lit_slope = slope_of(seen.lit);
    let open = textureSample(shade_map, once, seen.on).r;
    let edge = max(abs(seen.on.x - 0.5), abs(seen.on.y - 0.5)) * 2.0;
    let lamp = mix(1.0, in_lamp(seen.lit, lit_slope, 1.0), item.shade.w * (1.0 - smoothstep(0.7, 1.0, edge)));
    return vec4f(0.0, 0.0, 0.0, 1.0 - mix(1.0, open, item.shade.z) * lamp);
}
