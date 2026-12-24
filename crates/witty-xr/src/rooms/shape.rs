//! What the rooms are built with: bent sheets, soft blocks, turned and drawn-out shapes. All of it is worked out here, so
//! there is no file to load.

use glam::{Affine3A, Vec2, Vec3};

/// What something is made of.
#[derive(Clone, Copy, Debug)]
pub struct Paint {
    /// How much of each colour it gives back, linear.
    pub colour: Vec3,
    /// How much of the grain of cloth, of wood, and of soft uneven patches shows in it.
    pub cloth: f32,
    pub wood: f32,
    pub patches: f32,
    /// How clearly the film is mirrored in it, from 0 to 1.
    pub gloss: f32,
    /// Its own light with the lamps up, and its own light always, in parts of its colour.
    pub lamp: f32,
    pub always: f32,
    /// Light goes through it, so it throws no shadow: a lampshade, a leaf.
    pub clear: bool,
}

impl Paint {
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self {
            colour: Vec3::new(r, g, b),
            cloth: 0.0,
            wood: 0.0,
            patches: 0.0,
            gloss: 0.0,
            lamp: 0.0,
            always: 0.0,
            clear: false,
        }
    }

    pub const fn cloth(mut self, much: f32) -> Self {
        self.cloth = much;
        self
    }

    pub const fn wood(mut self, much: f32) -> Self {
        self.wood = much;
        self
    }

    pub const fn patches(mut self, much: f32) -> Self {
        self.patches = much;
        self
    }

    pub const fn gloss(mut self, much: f32) -> Self {
        self.gloss = much;
        self
    }

    pub const fn lamp(mut self, much: f32) -> Self {
        self.lamp = much;
        self
    }

    pub const fn always(mut self, much: f32) -> Self {
        self.always = much;
        self
    }

    pub const fn clear(mut self) -> Self {
        self.clear = true;
        self
    }

    /// The same, lighter or darker.
    pub fn times(mut self, by: f32) -> Self {
        self.colour *= by;
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub at: Vec3,
    pub normal: Vec3,
    /// In metres along the surface, for its grain.
    pub uv: Vec2,
    pub paint: Paint,
}

/// Triangles that share their points; seen from the side they turn against the clock.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub points: Vec<Point>,
    pub corners: Vec<u32>,
}

/// The sides of a block, to leave out those that are never seen.
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const UNDER: u8 = 4;
pub const TOP: u8 = 8;
pub const BACK: u8 = 16;
pub const FRONT: u8 = 32;

/// How a block is made.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub size: Vec3,
    /// How round its edges are, in metres, and in how many steps.
    pub round: f32,
    pub steps: u32,
    /// How many parts each side is cut into, along x, y and z.
    pub cuts: [u32; 3],
    pub without: u8,
}

impl Block {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { size: Vec3::new(x, y, z), round: 0.004, steps: 1, cuts: [1; 3], without: 0 }
    }

    pub const fn round(mut self, round: f32, steps: u32) -> Self {
        self.round = round;
        self.steps = steps;
        self
    }

    pub const fn cuts(mut self, x: u32, y: u32, z: u32) -> Self {
        self.cuts = [x, y, z];
        self
    }

    /// As many parts as make each about `long`.
    pub fn cut_to(mut self, long: f32) -> Self {
        self.cuts = self.size.to_array().map(|side| (side / long).round().max(1.0) as u32);
        self
    }

    pub const fn without(mut self, sides: u8) -> Self {
        self.without = sides;
        self
    }
}

pub fn at(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::new(x, y, z))
}

pub fn turned(x: f32, y: f32, z: f32, about_up: f32) -> Affine3A {
    at(x, y, z) * Affine3A::from_rotation_y(about_up)
}

/// The number between 0 and 1 that always belongs to `seed`.
pub fn chance(seed: u32) -> f32 {
    let mut n = seed.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    n = (n ^ (n >> 15)).wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 13)).wrapping_mul(0xc2b2_ae35);
    ((n ^ (n >> 16)) >> 8) as f32 / 16_777_216.0
}

/// Between `least` and `most`, the same for the same seed.
pub fn between(seed: u32, least: f32, most: f32) -> f32 {
    least + (most - least) * chance(seed)
}

pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Soft hills of chance between -1 and 1, about one to a unit.
pub fn noise(p: Vec3) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let corner = |x: f32, y: f32, z: f32| {
        let c = cell + Vec3::new(x, y, z);
        let seed = (c.x as i32 as u32).wrapping_mul(0x8da6_b343)
            ^ (c.y as i32 as u32).wrapping_mul(0xd816_3841)
            ^ (c.z as i32 as u32).wrapping_mul(0xcb1a_b31f);
        chance(seed) * 2.0 - 1.0
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let low = mix(
        mix(corner(0., 0., 0.), corner(1., 0., 0.), f.x),
        mix(corner(0., 1., 0.), corner(1., 1., 0.), f.x),
        f.y,
    );
    let high = mix(
        mix(corner(0., 0., 1.), corner(1., 0., 1.), f.x),
        mix(corner(0., 1., 1.), corner(1., 1., 1.), f.x),
        f.y,
    );
    mix(low, high, f.z)
}

/// The same with finer and fainter ones on top.
pub fn layered_noise(mut p: Vec3, layers: u32) -> f32 {
    let (mut sum, mut much, mut whole) = (0.0, 1.0, 0.0);
    for _ in 0..layers {
        sum += noise(p) * much;
        whole += much;
        much *= 0.5;
        p = p * 2.03 + Vec3::new(17.1, 9.2, 5.7);
    }
    sum / whole
}

impl Mesh {
    pub fn triangles(&self) -> usize {
        self.corners.len() / 3
    }

    pub fn here(&self) -> usize {
        self.points.len()
    }

    /// Changes every point made since [`Mesh::here`].
    pub fn since(&mut self, start: usize, mut change: impl FnMut(&mut Point)) {
        for point in &mut self.points[start..] {
            change(point);
        }
    }

    /// Another mesh, put somewhere.
    pub fn add(&mut self, other: &Self, place: Affine3A) {
        let base = self.points.len() as u32;
        let turn = place.matrix3.inverse().transpose();
        self.points.extend(other.points.iter().map(|point| Point {
            at: place.transform_point3(point.at),
            normal: (turn * glam::Vec3A::from(point.normal)).normalize_or_zero().into(),
            ..*point
        }));
        let mirrored = place.matrix3.determinant() < 0.0;
        for three in other.corners.chunks_exact(3) {
            let (b, c) = if mirrored { (three[2], three[1]) } else { (three[1], three[2]) };
            self.corners.extend([base + three[0], base + b, base + c]);
        }
    }

    /// A sheet through `place(u, v)`, both from 0 to 1, in `nu` by `nv` parts. It is seen from the side that (along u) x
    /// (along v) points to.
    pub fn sheet(&mut self, nu: u32, nv: u32, paint: Paint, place: impl Fn(f32, f32) -> Vec3) {
        let base = self.points.len() as u32;
        let long = |a: Vec3, b: Vec3| (b - a).length();
        // The grain keeps its size: how long the sheet is through its middle, each way.
        let (mut wide, mut tall) = (0.0, 0.0);
        for i in 0..nu {
            wide += long(place(i as f32 / nu as f32, 0.5), place((i + 1) as f32 / nu as f32, 0.5));
        }
        for j in 0..nv {
            tall += long(place(0.5, j as f32 / nv as f32), place(0.5, (j + 1) as f32 / nv as f32));
        }
        let e = 1e-3;
        for j in 0..=nv {
            for i in 0..=nu {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let at = place(u, v);
                let (u0, u1) = ((u - e).max(0.0), (u + e).min(1.0));
                let (v0, v1) = ((v - e).max(0.0), (v + e).min(1.0));
                let du = place(u1, v) - place(u0, v);
                let dv = place(u, v1) - place(u, v0);
                let mut normal = du.cross(dv);
                if normal.length_squared() < 1e-16 {
                    // Where the sheet comes together in a point: a little way in.
                    let inner = (v * 0.98 + 0.01).clamp(0.01, 0.99);
                    normal = (place(u1, inner) - place(u0, inner)).cross(place(u, inner + 0.005) - place(u, inner - 0.005));
                }
                let normal = normal.normalize_or(Vec3::Y);
                self.points.push(Point { at, normal, uv: Vec2::new(u * wide, v * tall), paint });
            }
        }
        let row = nu + 1;
        for j in 0..nv {
            for i in 0..nu {
                let a = base + j * row + i;
                self.corners.extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
            }
        }
    }

    /// A flat rectangle from a corner along two sides, in parts of about `long`.
    pub fn flat(&mut self, corner: Vec3, along: Vec3, up: Vec3, long: f32, paint: Paint) {
        let count = |side: Vec3| (side.length() / long).round().max(1.0) as u32;
        self.sheet(count(along), count(up), paint, |u, v| corner + along * u + up * v);
    }

    /// The same without the rectangles of `holes` in it, each from (u, v) to (u, v) in metres from the corner. The parts keep
    /// to the holes' edges.
    pub fn flat_with_holes(
        &mut self,
        corner: Vec3,
        along: Vec3,
        up: Vec3,
        long: f32,
        paint: Paint,
        holes: &[(Vec2, Vec2)],
    ) {
        let (wide, tall) = (along.length(), up.length());
        let edges = |whole: f32, of: &dyn Fn(&(Vec2, Vec2)) -> [f32; 2]| {
            let mut edges = vec![0.0, whole];
            edges.extend(holes.iter().flat_map(of));
            edges.sort_by(f32::total_cmp);
            edges.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            edges
        };
        let (us, vs) = (edges(wide, &|h| [h.0.x, h.1.x]), edges(tall, &|h| [h.0.y, h.1.y]));
        let (along, up) = (along / wide, up / tall);
        for v in vs.windows(2) {
            for u in us.windows(2) {
                let middle = Vec2::new((u[0] + u[1]) / 2.0, (v[0] + v[1]) / 2.0);
                if holes.iter().any(|h| middle.cmpgt(h.0).all() && middle.cmplt(h.1).all()) {
                    continue;
                }
                let start = self.here();
                self.flat(corner + along * u[0] + up * v[0], along * (u[1] - u[0]), up * (v[1] - v[0]), long, paint);
                self.since(start, |p| p.uv += Vec2::new(u[0], v[0]));
            }
        }
    }

    pub fn block(&mut self, block: Block, place: Affine3A, paint: Paint) {
        self.bent_block(block, place, paint, |p| p);
    }

    /// A block with rounded edges about the middle of `place`, bent by `bend` before it is put there.
    pub fn bent_block(&mut self, block: Block, place: Affine3A, paint: Paint, bend: impl Fn(Vec3) -> Vec3) {
        let half = block.size / 2.0;
        let round = block.round.min(half.min_element() * 0.999);
        let inner = half - Vec3::splat(round);
        // Where the points are along one side: close together around the edges.
        let marks = |axis: usize| {
            let mut marks = Vec::new();
            let bend = |k: u32| round * (std::f32::consts::FRAC_PI_4 * k as f32 / block.steps as f32).tan();
            marks.extend((1..=block.steps).rev().map(|k| -inner[axis] - bend(k)));
            let cuts = block.cuts[axis];
            marks.extend((0..=cuts).map(|k| inner[axis] * (2.0 * k as f32 / cuts as f32 - 1.0)));
            marks.extend((1..=block.steps).map(|k| inner[axis] + bend(k)));
            marks
        };
        let marks = [marks(0), marks(1), marks(2)];
        let turn = place.matrix3.inverse().transpose();
        let sides = [
            (LEFT, 0, -1.0, 2, 1),
            (RIGHT, 0, 1.0, 1, 2),
            (UNDER, 1, -1.0, 0, 2),
            (TOP, 1, 1.0, 2, 0),
            (BACK, 2, -1.0, 1, 0),
            (FRONT, 2, 1.0, 0, 1),
        ];
        let shift = Vec2::new(chance(self.here() as u32), chance(self.here() as u32 + 7)) * 3.0;
        for (side, axis, sign, a, b) in sides {
            if block.without & side != 0 {
                continue;
            }
            let base = self.points.len() as u32;
            for &v in &marks[b] {
                for &u in &marks[a] {
                    let mut p = Vec3::ZERO;
                    p[axis] = half[axis] * sign;
                    p[a] = u;
                    p[b] = v;
                    let core = p.clamp(-inner, inner);
                    let out = (p - core).normalize_or_zero();
                    let on = core + out * round;
                    let e = 1e-3;
                    let bent = bend(on);
                    // How the bending turns the surface, from two short steps along it.
                    let one = out.any_orthonormal_vector();
                    let two = out.cross(one);
                    let normal = (bend(on + one * e) - bent).cross(bend(on + two * e) - bent).normalize_or(out);
                    // The grain runs the long way.
                    let uv = if block.size[a] >= block.size[b] { Vec2::new(u, v) } else { Vec2::new(v, u) };
                    self.points.push(Point {
                        at: place.transform_point3(bent),
                        normal: (turn * glam::Vec3A::from(normal)).normalize_or_zero().into(),
                        uv: uv + shift,
                        paint,
                    });
                }
            }
            let row = marks[a].len() as u32;
            for j in 0..marks[b].len() as u32 - 1 {
                for i in 0..row - 1 {
                    let c = base + j * row + i;
                    self.corners.extend([c, c + 1, c + row + 1, c, c + row + 1, c + row]);
                }
            }
        }
    }

    /// Turned on a lathe about the upright: `line` is (how far out, how high) from the bottom to the top. A point given
    /// twice is a sharp edge.
    pub fn turned(&mut self, line: &[(f32, f32)], around: u32, place: Affine3A, paint: Paint) {
        let mut start = 0;
        while start + 1 < line.len() {
            let mut end = start + 1;
            while end + 1 < line.len() && line[end] != line[end + 1] {
                end += 1;
            }
            let part = &line[start..=end];
            let mut piece = Self::default();
            let steps = part.len() as u32 - 1;
            piece.sheet(around, steps, paint, |u, v| {
                let along = v * steps as f32;
                let k = (along as usize).min(part.len() - 2);
                let t = along - k as f32;
                let (r, y) = (part[k].0 + (part[k + 1].0 - part[k].0) * t, part[k].1 + (part[k + 1].1 - part[k].1) * t);
                let angle = -u * std::f32::consts::TAU;
                Vec3::new(r * angle.cos(), y, r * angle.sin())
            });
            self.add(&piece, place);
            start = end + 1;
            if start < line.len() && line[start] != line[end] {
                start = end;
            }
        }
    }

    /// A round bar along a path, open at its ends.
    pub fn bar(&mut self, path: &[Vec3], thick: impl Fn(f32) -> f32, around: u32, paint: Paint) {
        let last = path.len() - 1;
        let first = (path[1] - path[0]).normalize_or(Vec3::Y);
        let side = first.any_orthonormal_vector();
        let base = self.points.len() as u32;
        let (mut side, mut far) = (side, 0.0);
        for (k, &p) in path.iter().enumerate() {
            let ahead = (path[(k + 1).min(last)] - path[k.saturating_sub(1)]).normalize_or(Vec3::Y);
            side = (side - ahead * side.dot(ahead)).normalize_or(ahead.any_orthonormal_vector());
            let other = ahead.cross(side);
            if k > 0 {
                far += (p - path[k - 1]).length();
            }
            let r = thick(k as f32 / last as f32);
            for i in 0..=around {
                let angle = i as f32 / around as f32 * std::f32::consts::TAU;
                let normal = side * angle.cos() + other * angle.sin();
                self.points.push(Point { at: p + normal * r, normal, uv: Vec2::new(far, angle * r), paint });
            }
        }
        let row = around + 1;
        for k in 0..last as u32 {
            for i in 0..around {
                let a = base + k * row + i;
                self.corners.extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
            }
        }
    }
}
