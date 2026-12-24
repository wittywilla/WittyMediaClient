// A hand that follows its bones: clear blue-grey, like frosted glass, and no skin.

@group(1) @binding(0) var<uniform> bones: array<vec4f, 64>;

struct Point {
    @location(0) at: vec3f,
    @location(1) normal: vec4f,
    @location(2) bones: vec4u,
    @location(3) shares: vec4f,
}

struct Seen {
    @builtin(position) @invariant clip: vec4f,
    @location(0) at: vec3f,
    @location(1) normal: vec3f,
    @location(2) along: f32,
}

@vertex
fn follow(point: Point) -> Seen {
    let place = vec4f(point.at, 1.0);
    let turn = vec4f(point.normal.xyz, 0.0);
    var at = vec3f(0.0);
    var normal = vec3f(0.0);
    var whole = 0.0;
    for (var k = 0; k < 4; k++) {
        let b = point.bones[k] * 3u;
        let share = point.shares[k];
        at += share * vec3f(dot(bones[b], place), dot(bones[b + 1u], place), dot(bones[b + 2u], place));
        normal += share * vec3f(dot(bones[b], turn), dot(bones[b + 1u], turn), dot(bones[b + 2u], turn));
        whole += share;
    }
    at /= whole;
    var out: Seen;
    out.clip = frame.clip * vec4f(at, 1.0);
    out.at = at;
    out.normal = normalize(normal);
    // It ends softly at the wrist.
    out.along = smoothstep(0.026, -0.022, point.at.z);
    return out;
}

@fragment
fn glass(seen: Seen) -> @location(0) vec4f {
    let normal = normalize(seen.normal);
    let view = normalize(seen.at - frame.eye.xyz);
    let edge = 1.0 - clamp(abs(dot(normal, view)), 0.0, 1.0);
    let up = normal.y * 0.5 + 0.5;
    let shine = pow(max(dot(reflect(view, normal), normalize(vec3f(0.25, 0.9, 0.35))), 0.0), 14.0);
    let bright = 0.52 + 0.7 * frame.light.x;
    var light = mix(vec3f(0.085, 0.110, 0.155), vec3f(0.250, 0.300, 0.375), up) * bright;
    light += film_on(seen.at, normal, vec3f(0.6)) * vec3f(0.42, 0.47, 0.55);
    light += vec3f(0.42, 0.56, 0.78) * (0.42 * edge * edge * edge + 0.10 * shine) * bright;
    // Pressed, its tips glow a little: bones[60].x.
    light *= 1.0 + 0.35 * bones[60].x;
    let alpha = mix(0.66, 0.94, edge * edge) * seen.along;
    return vec4f(dither(light, seen.clip.xy) * alpha, alpha);
}
