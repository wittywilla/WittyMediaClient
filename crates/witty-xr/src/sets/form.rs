//! What the sets are shaped with. Everything is rings that follow each other: a cabinet, a knob, a slot in the back. Edges are
//! always round, and the normals come from the shape itself afterwards, large faces counting most, so that a narrow round edge
//! between two flat sides catches the light as a real one does.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Affine3A, Quat, Vec2, Vec3};

/// How the skin lies on what is made.
#[derive(Clone, Copy, Debug)]
pub enum Lay {
    /// In metres, along the ring and across the rings: a veneer that is bent round a cabinet.
    Around,
    /// The same turned by a quarter.
    Across,
    /// In metres, straight through, with the grain along x, y or z.
    Grain(usize),
    /// A picture on the art sheet: its corner and size there, and which rectangle of x and y it covers.
    Art { corner: Vec2, size: Vec2, from: Vec2, to: Vec2 },
}

#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub at: Vec3,
    pub uv: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub struct Three {
    pub corners: [Corner; 3],
    pub skin: u8,
    pub part: u8,
    /// Faces that meet at more than this (a cosine) keep an edge between them.
    pub crease: f32,
}

pub type Ring = Vec<Vec3>;

#[derive(Clone, Debug)]
pub struct Form {
    pub threes: Vec<Three>,
    pub place: Affine3A,
    pub skin: u8,
    pub part: u8,
    pub lay: Lay,
    pub crease: f32,
    /// How finely round things are cut: 1 is the full set.
    pub fine: f32,
}

pub fn at(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::new(x, y, z))
}

impl Form {
    pub fn new(fine: f32) -> Self {
        Self { threes: Vec::new(), place: Affine3A::IDENTITY, skin: 0, part: 0, lay: Lay::Grain(0), crease: 0.72, fine }
    }

    pub fn steps(&self, full: u32, least: u32) -> usize {
        ((full as f32 * self.fine).round() as u32).max(least) as usize
    }

    pub fn skin(&mut self, skin: u8, lay: Lay) -> &mut Self {
        self.skin = skin;
        self.lay = lay;
        self
    }

    /// Whatever `make` makes is put at `place`, seen from where this one is.
    pub fn at(&mut self, place: Affine3A, make: impl FnOnce(&mut Self)) {
        let before = self.place;
        self.place = before * place;
        make(self);
        self.place = before;
    }

    /// Whatever `make` makes is the part of this number, which can move by itself.
    pub fn part(&mut self, part: u8, make: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.part, part);
        make(self);
        self.part = before;
    }

    pub fn three(&mut self, a: Corner, b: Corner, c: Corner) {
        let size = (b.at - a.at).cross(c.at - a.at).length();
        debug_assert!(size.is_finite(), "a triangle that is nowhere");
        if size < 1e-11 || !size.is_finite() {
            return;
        }
        let mirrored = self.place.matrix3.determinant() < 0.0;
        let put = |c: Corner| Corner { at: self.place.transform_point3(c.at), uv: c.uv };
        let corners = if mirrored { [put(a), put(c), put(b)] } else { [put(a), put(b), put(c)] };
        self.threes.push(Three { corners, skin: self.skin, part: self.part, crease: self.crease });
    }

    /// `a` to `d` against the clock.
    pub fn four(&mut self, [mut a, mut b, mut c, mut d]: [Corner; 4]) {
        let normal = (c.at - a.at).cross(d.at - b.at).abs();
        for p in [&mut a, &mut b, &mut c, &mut d] {
            match self.lay {
                Lay::Around => {}
                Lay::Across => p.uv = Vec2::new(p.uv.y, -p.uv.x),
                Lay::Grain(along) => {
                    let (one, two) = ((along + 1) % 3, (along + 2) % 3);
                    p.uv = if normal[along] > normal[one].max(normal[two]) * 1.5 {
                        Vec2::new(p.at[one], p.at[two])
                    } else if normal[one] > normal[two] {
                        Vec2::new(p.at[along], p.at[two])
                    } else {
                        Vec2::new(p.at[along], -p.at[one])
                    };
                }
                Lay::Art { corner, size, from, to } => {
                    let on = (Vec2::new(p.at.x, p.at.y) - from) / (to - from);
                    p.uv = corner + size * Vec2::new(on.x, 1.0 - on.y);
                }
            }
        }
        // Over the shorter way across.
        if (a.at - c.at).length_squared() <= (b.at - d.at).length_squared() {
            self.three(a, b, c);
            self.three(a, c, d);
        } else {
            self.three(a, b, d);
            self.three(b, c, d);
        }
    }

    /// Joins rings that have as many points each. They go against the clock around the way they follow each other, and are
    /// then seen from outside.
    pub fn loft(&mut self, rings: &[Ring]) {
        let count = rings[0].len();
        // How far it is around, on the longest ring, and across.
        let length = |ring: &Ring| -> f32 { (0..count).map(|k| ring[k].distance(ring[(k + 1) % count])).sum() };
        let long = rings.iter().max_by(|a, b| length(a).total_cmp(&length(b))).unwrap_or(&rings[0]);
        let mut around = vec![0.0];
        for k in 0..count {
            around.push(around[k] + long[k].distance(long[(k + 1) % count]));
        }
        let mut across = 0.0;
        for two in rings.windows(2) {
            let step = (0..count).map(|k| two[0][k].distance(two[1][k])).fold(0.0, f32::max);
            for k in 0..count {
                let next = (k + 1) % count;
                let corner = |ring: usize, k: usize, u: usize| Corner {
                    at: two[ring][k],
                    uv: Vec2::new(around[u], across + step * ring as f32),
                };
                self.four([corner(0, k, k), corner(0, next, k + 1), corner(1, next, k + 1), corner(1, k, k)]);
            }
            across += step;
        }
    }

    /// Fills a ring, as seen when it goes against the clock. `rows`: how many rings the filling has.
    pub fn fill(&mut self, ring: &Ring, rows: usize) {
        self.cushion(ring, rows, |_| 0.0);
    }

    /// The same as `dome`, but drawn in towards the middle line of something long rather than to one point: its triangles stay
    /// as wide as they are long, so that a soft shadow on it keeps its shape.
    pub fn cushion(&mut self, ring: &Ring, rows: usize, raised: impl Fn(f32) -> f32) {
        let middle = ring.iter().sum::<Vec3>() / ring.len() as f32;
        let half = ring.iter().fold(Vec2::splat(1e-6), |most, p| most.max((*p - middle).truncate().abs()));
        let line = (half - half.min_element()) / half;
        let rings: Vec<Ring> = (0..=rows)
            .map(|k| {
                let out = 1.0 - k as f32 / rows as f32;
                let to = |p: &Vec3| middle + (*p - middle) * line.extend(0.0);
                ring.iter().map(|p| to(p).lerp(*p, out) + Vec3::Z * (raised(out) - raised(1.0))).collect()
            })
            .collect();
        self.loft(&rings);
    }

    /// The same, raised along z by how far out it is (0 in the middle, 1 at the ring).
    pub fn dome(&mut self, ring: &Ring, rows: usize, raised: impl Fn(f32) -> f32) {
        let middle = ring.iter().sum::<Vec3>() / ring.len() as f32;
        let rings: Vec<Ring> = (0..=rows)
            .map(|k| {
                let out = 1.0 - k as f32 / rows as f32;
                ring.iter().map(|p| middle + (*p - middle) * out + Vec3::Z * (raised(out) - raised(1.0))).collect()
            })
            .collect();
        self.loft(&rings);
    }

    /// A rounded slab about its middle, with its large sides towards z: `corner` rounds its outline, `edge` its edges.
    pub fn slab(&mut self, size: Vec3, corner: f32, edge: f32) {
        self.slab_cut(size, corner, edge, 0.0);
    }

    /// The same, its large sides cut into pieces of about `cut`, for the soft shadows on them.
    pub fn slab_cut(&mut self, size: Vec3, corner: f32, edge: f32, cut: f32) {
        let half = size / 2.0;
        let edge = edge.min(half.min_element() * 0.98);
        let corner = corner.max(edge).min(half.x.min(half.y) * 0.999);
        let round = if edge < 0.0012 { 1 } else { self.steps(3, 1) };
        let turn = self.steps(if corner < 0.0025 { 2 } else { 5 }, 1);
        let parts = |long: f32| if cut > 0.0 { (long / cut).ceil().max(1.0) as usize } else { 1 };
        let sides = [parts(size.x), parts(size.y)];
        let outline = |inset: f32, z: f32| {
            rounded(Vec2::new(half.x - inset, half.y - inset), (corner - inset).max(1e-5), turn, sides, z)
        };
        let mut rings = Vec::new();
        for k in 0..=round {
            let angle = FRAC_PI_2 * k as f32 / round as f32;
            rings.push(outline(edge * (1.0 - angle.sin()), -half.z + edge * (1.0 - angle.cos())));
        }
        let deep = parts(size.z - 2.0 * edge);
        for k in 1..deep {
            rings.push(outline(0.0, -half.z + edge + (size.z - 2.0 * edge) * k as f32 / deep as f32));
        }
        for k in (0..=round).rev() {
            let angle = FRAC_PI_2 * k as f32 / round as f32;
            rings.push(outline(edge * (1.0 - angle.sin()), half.z - edge * (1.0 - angle.cos())));
        }
        self.loft(&rings);
        let rows = if cut > 0.0 { parts(size.x.min(size.y) / 2.0) } else { 1 };
        self.fill(&rings[rings.len() - 1], rows);
        let mut back = rings.swap_remove(0);
        back.reverse();
        self.fill(&back, rows);
    }

    /// Turned about z: `line` is (how far out, how high), from low to high as seen from outside.
    pub fn turned(&mut self, line: &[(f32, f32)], around: u32) {
        self.fluted(line, around, |_, _| 1.0);
    }

    /// The same, `shape(which point of the line, angle)` times as far out, for what is ribbed or knurled.
    pub fn fluted(&mut self, line: &[(f32, f32)], around: u32, shape: impl Fn(usize, f32) -> f32) {
        let around = self.steps(around, 8);
        let rings: Vec<Ring> = line
            .iter()
            .enumerate()
            .map(|(n, &(r, z))| {
                (0..around)
                    .map(|k| {
                        let angle = TAU * k as f32 / around as f32;
                        let r = r * shape(n, angle);
                        Vec3::new(r * angle.cos(), r * angle.sin(), z)
                    })
                    .collect()
            })
            .collect();
        self.loft(&rings);
    }

    /// A round bar along a path, with round ends.
    pub fn bar(&mut self, path: &[Vec3], thick: f32, around: u32) {
        let section: Vec<Vec2> = {
            let n = self.steps(around, 5);
            (0..n).map(|k| Vec2::from_angle(TAU * k as f32 / n as f32) * thick).collect()
        };
        self.drawn(path, &section, |_| 1.0, None);
    }

    /// An outline (against the clock) drawn along a path, `size(0 to 1)` times as large. `up`: where the outline's y points;
    /// otherwise it turns as little as it can.
    pub fn drawn(&mut self, path: &[Vec3], section: &[Vec2], size: impl Fn(f32) -> f32, up: Option<Vec3>) {
        let last = path.len() - 1;
        let mut side = Vec3::ZERO;
        let mut rings: Vec<Ring> = Vec::new();
        for (k, &p) in path.iter().enumerate() {
            let ahead = (path[(k + 1).min(last)] - path[k.saturating_sub(1)]).normalize_or(Vec3::Z);
            side = match up {
                Some(up) => up.cross(ahead).normalize_or(ahead.any_orthonormal_vector()),
                None if k == 0 => ahead.any_orthonormal_vector(),
                None => (side - ahead * side.dot(ahead)).normalize_or(ahead.any_orthonormal_vector()),
            };
            let other = ahead.cross(side);
            let much = size(k as f32 / last as f32);
            rings.push(section.iter().map(|s| p + (side * s.x + other * s.y) * much).collect());
        }
        // The ends, a little round.
        let end = |ring: &Ring, out: Vec3| -> Vec<Ring> {
            let middle = ring.iter().sum::<Vec3>() / ring.len() as f32;
            let wide = ring.iter().map(|p| p.distance(middle)).fold(f32::INFINITY, f32::min);
            [0.55_f32, 0.0]
                .iter()
                .map(|&r| {
                    let up = out * wide * 0.55 * (1.0 - r * r).sqrt();
                    ring.iter().map(|p| middle + (*p - middle) * r + up).collect()
                })
                .collect()
        };
        let first = end(&rings[0], (path[0] - path[1]).normalize_or(Vec3::Z));
        let tail = end(&rings[last], (path[last] - path[last - 1]).normalize_or(Vec3::Z));
        let mut all: Vec<Ring> = first.into_iter().rev().collect();
        all.append(&mut rings);
        all.extend(tail);
        self.loft(&all);
    }

    /// An outline drawn along a path in the plane of x and y, its corners mitred and its ends flat. The outline's y is z.
    pub fn ribbon(&mut self, path: &[Vec3], section: &[Vec2]) {
        let last = path.len() - 1;
        let rings: Vec<Ring> = path
            .iter()
            .enumerate()
            .map(|(k, &p)| {
                let one = (p - path[k.saturating_sub(1)]).normalize_or_zero();
                let two = (path[(k + 1).min(last)] - p).normalize_or_zero();
                let ahead = (one + two).normalize_or(two);
                let side = Vec3::Z.cross(ahead);
                let wide = if k == 0 || k == last { 1.0 } else { (1.0 / ahead.dot(two).max(0.45)).min(1.8) };
                section.iter().map(|s| p + side * (s.x * wide) + Vec3::Z * s.y).collect()
            })
            .collect();
        self.loft(&rings);
        self.fill(&rings[last], 1);
        let mut first = rings[0].clone();
        first.reverse();
        self.fill(&first, 1);
    }

    /// A flat piece with holes, each in a cell of its own: `across` by `down` cells over `size` about the middle, towards z.
    /// `hole(column, row)` is the half width and half height of its hole, if it has one. They are `deep`, and round.
    pub fn pierced(&mut self, size: Vec2, across: u32, down: u32, deep: f32, hole: impl Fn(u32, u32) -> Option<Vec2>) {
        let cell = size / Vec2::new(across as f32, down as f32);
        let turn = self.steps(3, 1);
        for row in 0..down {
            for column in 0..across {
                let middle = Vec2::new(column as f32 + 0.5, row as f32 + 0.5) * cell - size / 2.0;
                let put = |ring: Ring| -> Ring { ring.into_iter().map(|p| p + middle.extend(0.0)).collect() };
                let outer = put(rounded(cell / 2.0, 1e-6, turn, [1, 1], 0.0));
                match hole(column, row) {
                    None => {
                        // In parts, or the soft shadows on it would be drawn out along it.
                        let parts = if self.fine > 0.7 { (cell.x / cell.y).round().max(1.0) as usize } else { 1 };
                        let low = middle - cell / 2.0;
                        for k in 0..parts {
                            let x = |k: usize| low.x + cell.x * k as f32 / parts as f32;
                            let put = |x: f32, y: f32| Corner { at: Vec3::new(x, y, 0.0), uv: Vec2::ZERO };
                            let high = low.y + cell.y;
                            self.four([put(x(k), low.y), put(x(k + 1), low.y), put(x(k + 1), high), put(x(k), high)]);
                        }
                    }
                    Some(half) => {
                        let corner = half.min_element();
                        let ring =
                            |grow: f32, z: f32| put(rounded(half + Vec2::splat(grow), corner + grow, turn, [1, 1], z));
                        let soft = (corner * 0.35).min(0.0009);
                        self.loft(&[
                            outer,
                            ring(soft, 0.0),
                            ring(soft * 0.3, -soft * 0.3),
                            ring(0.0, -soft),
                            ring(0.0, -deep),
                        ]);
                    }
                }
            }
        }
    }

    /// A sheet through `place(u, v)`, both from 0 to 1.
    pub fn sheet(&mut self, across: usize, up: usize, place: impl Fn(f32, f32) -> Vec3) {
        let long = |a: Vec3, b: Vec3| a.distance(b);
        let wide = long(place(0.0, 0.5), place(0.5, 0.5)) + long(place(0.5, 0.5), place(1.0, 0.5));
        let tall = long(place(0.5, 0.0), place(0.5, 0.5)) + long(place(0.5, 0.5), place(0.5, 1.0));
        for j in 0..up {
            for i in 0..across {
                let corner = |i: usize, j: usize| {
                    let (u, v) = (i as f32 / across as f32, j as f32 / up as f32);
                    Corner { at: place(u, v), uv: Vec2::new(u * wide, v * tall) }
                };
                self.four([corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)]);
            }
        }
    }

    /// Changes the places of everything made since `start`, as an outer hand would bend it.
    pub fn bend(&mut self, start: usize, change: impl Fn(Vec3) -> Vec3) {
        for three in &mut self.threes[start..] {
            for corner in &mut three.corners {
                corner.at = change(corner.at);
            }
        }
    }
}

/// A rounded rectangle against the clock, seen from +z: half its size, its corners' radius, their steps, and how many parts
/// its sides have along x and y.
pub fn rounded(half: Vec2, corner: f32, turn: usize, sides: [usize; 2], z: f32) -> Ring {
    let corner = corner.min(half.x.min(half.y));
    let inner = half - Vec2::splat(corner);
    let mut ring = Vec::with_capacity(4 * (turn + sides[0].max(sides[1])));
    let quarter = [Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0), Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0)];
    for (n, sign) in quarter.into_iter().enumerate() {
        let on = |n: usize, k: usize| {
            let angle = FRAC_PI_2 * (n as f32 + k as f32 / turn as f32);
            quarter[n % 4] * inner + Vec2::from_angle(angle) * corner
        };
        debug_assert!(sign == quarter[n]);
        ring.extend((0..=turn).map(|k| on(n, k)));
        // The side to the next corner: along x after the first and third.
        let (from, to) = (on(n, turn), on((n + 1) % 4, 0));
        let parts = sides[n % 2];
        ring.extend((1..parts).map(|k| from.lerp(to, k as f32 / parts as f32)));
    }
    ring.into_iter().map(|p| p.extend(z)).collect()
}

/// The outline of an old tube: its sides bow out as well.
pub fn tube(half: Vec2, corner: f32, bow: Vec2, turn: usize, side: usize, z: f32) -> Ring {
    let mut ring = rounded(half - bow, corner, turn, [side, side], z);
    for p in &mut ring {
        let q = Vec2::new(p.x, p.y) / (half - bow);
        p.x += q.x * bow.x * (1.0 - q.y * q.y).max(0.0);
        p.y += q.y * bow.y * (1.0 - q.x * q.x).max(0.0);
    }
    ring
}

pub fn circle(radius: f32, around: usize, z: f32) -> Ring {
    (0..around).map(|k| (Vec2::from_angle(TAU * k as f32 / around as f32) * radius).extend(z)).collect()
}

/// A smooth line through the points, `each` steps between two.
pub fn through(points: &[Vec3], each: usize) -> Vec<Vec3> {
    let mut out = Vec::with_capacity(points.len() * each);
    let last = points.len() - 1;
    for k in 0..last {
        let (a, b, c, d) = (points[k.saturating_sub(1)], points[k], points[k + 1], points[(k + 2).min(last)]);
        for n in 0..each {
            let t = n as f32 / each as f32;
            let (t2, t3) = (t * t, t * t * t);
            out.push(
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (3.0 * b - a - 3.0 * c + d) * t3),
            );
        }
    }
    out.push(points[last]);
    out
}

/// From looking along +z to looking along `way`.
pub fn towards(at: Vec3, way: Vec3) -> Affine3A {
    Affine3A::from_rotation_translation(Quat::from_rotation_arc(Vec3::Z, way.normalize_or(Vec3::Z)), at)
}

/// A point as it is finished.
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub at: Vec3,
    pub normal: Vec3,
    /// Along the skin's u, and which way its v goes.
    pub along: Vec3,
    pub flip: bool,
    pub uv: Vec2,
    pub skin: u8,
    pub part: u8,
    /// How much an edge stands out here, from 0 to 1: it is worn there.
    pub edge: f32,
}

impl Form {
    /// The points, each once, and the triangles over them.
    pub fn finish(&self) -> (Vec<Point>, Vec<u32>) {
        let key = |at: Vec3, part: u8| {
            let k = (at * 40_000.0).round();
            (k.x as i32, k.y as i32, k.z as i32, part)
        };
        // Every face at a place: how it looks, and how much it counts there.
        let mut at_place: HashMap<_, Vec<(Vec3, f32)>> = HashMap::with_capacity(self.threes.len());
        let faces: Vec<Vec3> = self
            .threes
            .iter()
            .map(|three| {
                let [a, b, c] = three.corners.map(|c| c.at);
                (b - a).cross(c - a)
            })
            .collect();
        for (three, face) in self.threes.iter().zip(&faces) {
            let size = face.length();
            for k in 0..3 {
                let p = three.corners[k].at;
                let one = (three.corners[(k + 1) % 3].at - p).normalize_or_zero();
                let two = (three.corners[(k + 2) % 3].at - p).normalize_or_zero();
                let angle = one.dot(two).clamp(-1.0, 1.0).acos();
                at_place.entry(key(p, three.part)).or_default().push((*face / size, size * angle));
            }
        }
        let (mut points, mut corners) = (Vec::new(), Vec::with_capacity(self.threes.len() * 3));
        let mut known: HashMap<_, Vec<u32>> = HashMap::new();
        for (three, face) in self.threes.iter().zip(&faces) {
            let face = face.normalize();
            let [a, b, c] = three.corners;
            let (e1, e2, d1, d2) = (b.at - a.at, c.at - a.at, b.uv - a.uv, c.uv - a.uv);
            let turn = d1.x * d2.y - d2.x * d1.y;
            let along = if turn.abs() < 1e-14 { Vec3::ZERO } else { (e1 * d2.y - e2 * d1.y) / turn };
            for corner in three.corners {
                let around = &at_place[&key(corner.at, three.part)];
                let mut normal = Vec3::ZERO;
                for (other, much) in around {
                    if other.dot(face) > three.crease {
                        normal += *other * *much;
                    }
                }
                let normal = normal.normalize_or(face);
                let along = (along - normal * along.dot(normal)).normalize_or(normal.any_orthonormal_vector());
                let look = (normal * 500.0).round().as_ivec3().to_array();
                let uv = (corner.uv * 20_000.0).round().as_ivec2().to_array();
                let same = known.entry((key(corner.at, three.part), look, uv, three.skin, turn < 0.0)).or_default();
                // Beside each other on something round, the skin turns a little from face to face: that is one point.
                let near = same.iter().copied().find(|&k| {
                    let before: &Point = &points[k as usize];
                    before.along.dot(along) > 0.8 * before.along.length()
                });
                let index = near.unwrap_or_else(|| {
                    points.push(Point {
                        at: corner.at,
                        normal,
                        along: Vec3::ZERO,
                        flip: turn < 0.0,
                        uv: corner.uv,
                        skin: three.skin,
                        part: three.part,
                        edge: 0.0,
                    });
                    same.push(points.len() as u32 - 1);
                    points.len() as u32 - 1
                });
                points[index as usize].along += along;
                corners.push(index);
            }
        }
        for point in &mut points {
            point.along = point.along.normalize_or(point.normal.any_orthonormal_vector());
        }
        // An edge stands out where the places beside a point lie under its surface.
        let mut bent = vec![(0.0_f32, 0.0_f32); points.len()];
        for three in corners.as_chunks::<3>().0 {
            for k in 0..3 {
                let (p, q) = (three[k] as usize, three[(k + 1) % 3] as usize);
                let way = points[q].at - points[p].at;
                let far = way.length().max(1e-6);
                let turn = (points[q].normal - points[p].normal).dot(way / far) / far;
                for k in [p, q] {
                    bent[k].0 += turn;
                    bent[k].1 += 1.0;
                }
            }
        }
        for (point, (sum, count)) in points.iter_mut().zip(bent) {
            // Whole where the edge's radius is about two millimetres.
            point.edge = (sum / count.max(1.0) / 250.0).clamp(0.0, 1.0);
        }
        (points, corners)
    }
}
