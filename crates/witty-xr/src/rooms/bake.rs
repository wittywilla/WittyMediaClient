//! The light that never moves, worked out once for every point of a room: the lamps, what is always there (dusk, the
//! moon, the steps' small lights), how much of the film each point can see, and what all of these throw back once.
//! Drawing then costs next to nothing.

use std::collections::HashMap;

use glam::{Vec3, Vec3A};

use super::shape::{Mesh, Point};

#[derive(Clone, Copy, Debug)]
pub enum Beam {
    /// To every side.
    All,
    /// About a direction, whole inside the first angle and nothing outside the second (as cosines).
    Cone { along: Vec3, whole: f32, none: f32 },
    /// From a flat piece that looks along here, such as a window.
    Side { along: Vec3 },
}

#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub at: Vec3,
    /// How light it makes something white one metre away.
    pub colour: Vec3,
    /// Its own size, which softens its shadows.
    pub size: f32,
    pub beam: Beam,
}

impl Light {
    fn on(&self, from: Vec3, at: Vec3, normal: Vec3) -> Vec3 {
        let way = from - at;
        let far = way.length_squared();
        let way = way / far.sqrt().max(1e-4);
        let shape = match self.beam {
            Beam::All => 1.0,
            Beam::Cone { along, whole, none } => super::shape::smooth(none, whole, -way.dot(along)),
            Beam::Side { along } => (-way.dot(along)).max(0.0),
        };
        self.colour * (shape * normal.dot(way).max(0.0) / far.max(self.size * self.size).max(0.01))
    }
}

/// What lights a room.
pub struct Lights {
    /// With the lamps up.
    pub lamps: Vec<Light>,
    /// Always.
    pub still: Vec<Light>,
    /// What comes from outside where a ray meets nothing: always there.
    pub sky: fn(Vec3) -> Vec3,
    /// The film's screen where it usually is: the middle, half its width and half its height. It looks along +z.
    pub screen: (Vec3, f32, f32),
}

/// What is worked out for each point.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lit {
    pub lamps: Vec3,
    pub still: Vec3,
    /// How much it sees of the left, middle and right of the film.
    pub film: [f32; 3],
    /// How much of the film's light comes to it from the rest of the room.
    pub back: f32,
    /// How open it is to what is around, from 0 to 1.
    pub open: f32,
}

struct Three {
    a: Vec3A,
    ab: Vec3A,
    ac: Vec3A,
    points: [u32; 3],
}

struct Node {
    least: Vec3A,
    most: Vec3A,
    /// The first of its two parts, or the first triangle when `count` isn't 0.
    first: u32,
    count: u32,
}

/// The room's triangles, for rays.
pub struct Tree {
    nodes: Vec<Node>,
    threes: Vec<Three>,
}

struct Hit {
    far: f32,
    three: usize,
    b: f32,
    c: f32,
    front: bool,
}

impl Tree {
    /// `all`: also those that light goes through.
    pub fn new(mesh: &Mesh, all: bool) -> Self {
        let mut threes = Vec::with_capacity(mesh.corners.len() / 3);
        for c in mesh.corners.as_chunks::<3>().0.iter() {
            let points = [c[0], c[1], c[2]];
            let [a, b, c] = points.map(|k| &mesh.points[k as usize]);
            if a.paint.clear && !all {
                continue;
            }
            threes.push(Three { a: a.at.into(), ab: (b.at - a.at).into(), ac: (c.at - a.at).into(), points });
        }
        let mut tree = Self { nodes: Vec::with_capacity(threes.len()), threes };
        tree.nodes.push(Node { least: Vec3A::ZERO, most: Vec3A::ZERO, first: 0, count: 0 });
        let count = tree.threes.len();
        tree.split(0, 0, count);
        tree
    }

    fn split(&mut self, node: usize, from: usize, to: usize) {
        let (mut least, mut most) = (Vec3A::INFINITY, Vec3A::NEG_INFINITY);
        let (mut low, mut high) = (least, most);
        let middle = |t: &Three| t.a + (t.ab + t.ac) / 3.0;
        for t in &self.threes[from..to] {
            for p in [t.a, t.a + t.ab, t.a + t.ac] {
                least = least.min(p);
                most = most.max(p);
            }
            low = low.min(middle(t));
            high = high.max(middle(t));
        }
        if to - from <= 4 {
            self.nodes[node] = Node { least, most, first: from as u32, count: (to - from) as u32 };
            return;
        }
        let wide = high - low;
        let axis = if wide.x > wide.y.max(wide.z) {
            0
        } else if wide.y > wide.z {
            1
        } else {
            2
        };
        let half = (to - from) / 2;
        self.threes[from..to].select_nth_unstable_by(half, |a, b| middle(a)[axis].total_cmp(&middle(b)[axis]));
        let first = self.nodes.len();
        for _ in 0..2 {
            self.nodes.push(Node { least, most, first: 0, count: 0 });
        }
        self.nodes[node] = Node { least, most, first: first as u32, count: 0 };
        self.split(first, from, from + half);
        self.split(first + 1, from + half, to);
    }

    /// The nearest thing within `far`, or with `any` just whether there is one.
    fn meet(&self, from: Vec3A, way: Vec3A, far: f32, any: bool) -> Option<Hit> {
        let over = way.recip();
        let mut best: Option<Hit> = None;
        let mut far = far;
        let mut stack = [0_u32; 48];
        let mut top = 1;
        let enter = |node: &Node, far: f32| {
            let (one, two) = ((node.least - from) * over, (node.most - from) * over);
            let near = one.min(two).max_element().max(0.0);
            (near <= one.max(two).min_element().min(far)).then_some(near)
        };
        while top > 0 {
            top -= 1;
            let node = &self.nodes[stack[top] as usize];
            if enter(node, far).is_none() {
                continue;
            }
            if node.count == 0 {
                let (a, b) = (node.first, node.first + 1);
                let near = |k: u32| enter(&self.nodes[k as usize], far).unwrap_or(f32::INFINITY);
                let (a, b) = if near(a) < near(b) { (b, a) } else { (a, b) };
                stack[top] = a;
                stack[top + 1] = b;
                top += 2;
                continue;
            }
            for k in node.first..node.first + node.count {
                let t = &self.threes[k as usize];
                let p = way.cross(t.ac);
                let det = t.ab.dot(p);
                if det.abs() < 1e-12 {
                    continue;
                }
                let s = from - t.a;
                let b = s.dot(p) / det;
                let q = s.cross(t.ab);
                let c = way.dot(q) / det;
                let d = t.ac.dot(q) / det;
                if b >= 0.0 && c >= 0.0 && b + c <= 1.0 && d > 1e-4 && d < far {
                    far = d;
                    best = Some(Hit { far: d, three: k as usize, b, c, front: det > 0.0 });
                    if any {
                        return best;
                    }
                }
            }
        }
        best
    }

    /// The first thing before `to`, for who looks from `from`.
    #[cfg(test)]
    pub fn between(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = (to - from).normalize();
        self.meet(from.into(), way.into(), from.distance(to) - 0.01, false).map(|hit| from + way * hit.far)
    }

    pub fn open(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let far = way.length();
        self.meet(from.into(), (way / far.max(1e-6)).into(), far - 0.01, true).is_none()
    }
}

/// Directions over the half around +z, more of them where they count more, spread evenly.
fn spread(count: u32) -> Vec<Vec3> {
    (0..count)
        .map(|k| {
            let r = ((k as f32 + 0.5) / count as f32).sqrt();
            let turn = k as f32 * 2.399_963;
            Vec3::new(r * turn.cos(), r * turn.sin(), (1.0 - r * r).sqrt())
        })
        .collect()
}

/// Runs `work` for every number below `count`, on a few threads.
pub fn spread_out<T: Copy + Default + Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut all = vec![T::default(); count];
    // Not every core: the headset is drawing at the same time.
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 8));
    let each = count.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (k, part) in all.chunks_mut(each).enumerate() {
            let work = &work;
            scope.spawn(move || {
                for (i, one) in part.iter_mut().enumerate() {
                    *one = work(k * each + i);
                }
            });
        }
    });
    all
}

/// Light that comes from all about changes slowly from place to place: what doesn't is only the few rays. So it is gathered
/// in a coarse grid, for each of the six ways a surface can look, and read from there again. Only the place and the way count,
/// so that there is no seam where two pieces of a wall meet.
fn even_out(all: &mut [Lit], mesh: &Mesh) {
    const CELL: f32 = 0.45;
    let around = |p: &Point, each: &mut dyn FnMut([i32; 4], f32)| {
        let place = p.at / CELL;
        let low = place.floor();
        let part = place - low;
        for axis in 0..3 {
            let way = p.normal[axis];
            if way * way < 0.02 {
                continue;
            }
            for corner in 0..8 {
                let up = [corner & 1, corner >> 1 & 1, corner >> 2];
                let near: f32 = (0..3).map(|k| if up[k] == 1 { part[k] } else { 1.0 - part[k] }).product();
                let at = |k: usize| low[k] as i32 + up[k];
                each([at(0), at(1), at(2), axis as i32 * 2 + i32::from(way > 0.0)], near * way * way + 1e-6);
            }
        }
    };
    let mut grid: HashMap<[i32; 4], (Vec3, Vec3, f32, f32)> = HashMap::new();
    for (lit, p) in all.iter().zip(&mesh.points) {
        around(p, &mut |key, much| {
            let sum = grid.entry(key).or_default();
            sum.0 += lit.lamps * much;
            sum.1 += lit.still * much;
            sum.2 += lit.back * much;
            sum.3 += much;
        });
    }
    for (lit, p) in all.iter_mut().zip(&mesh.points) {
        let mut sum = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0);
        around(p, &mut |key, much| {
            if let Some(&(lamps, still, back, count)) = grid.get(&key) {
                sum.0 += lamps / count * much;
                sum.1 += still / count * much;
                sum.2 += back / count * much;
                sum.3 += much;
            }
        });
        if sum.3 > 0.0 {
            (lit.lamps, lit.still, lit.back) = (sum.0 / sum.3, sum.1 / sum.3, sum.2 / sum.3);
        }
    }
}

/// How many rays are spent on a point.
#[derive(Clone, Copy, Debug)]
pub struct Care {
    /// All about it.
    pub ways: u32,
    /// To each lamp, and to each third of the film.
    pub lamp: u32,
    pub film: u32,
}

impl Care {
    /// For the rooms' files.
    pub const FULL: Self = Self { ways: 640, lamp: 32, film: 32 };
    /// For who is waiting for it.
    pub const QUICK: Self = Self { ways: 40, lamp: 3, film: 4 };
}

pub fn bake(mesh: &Mesh, lights: &Lights, care: Care) -> Vec<Lit> {
    let tree = Tree::new(mesh, false);
    // Where rays start: a little off the surface and in from its edge, or a corner would see behind its own walls.
    let mut inwards = vec![(Vec3::ZERO, 0.0_f32); mesh.points.len()];
    for c in mesh.corners.as_chunks::<3>().0.iter() {
        let three = [c[0], c[1], c[2]].map(|k| k as usize);
        let middle = three.iter().map(|&k| mesh.points[k].at).sum::<Vec3>() / 3.0;
        for k in three {
            inwards[k].0 += middle;
            inwards[k].1 += 1.0;
        }
    }
    let start: Vec<Vec3> = mesh
        .points
        .iter()
        .zip(&inwards)
        .map(|(p, (sum, count))| {
            let to = *sum / count.max(1.0) - p.at;
            p.at + p.normal * 0.008 + to.normalize_or_zero() * (to.length() * 0.2).min(0.02)
        })
        .collect();

    let (middle, half_wide, half_tall) = lights.screen;
    // Spots on each third of the film.
    let spots: Vec<Vec<Vec3>> = (0..3)
        .map(|third| {
            let spot = |k: u32| {
                let (x, y) =
                    ((k as f32 * 0.618_034 + 0.25).fract() - 0.5, (k as f32 + 0.5) / care.film as f32 * 2.0 - 1.0);
                middle + Vec3::new((third as f32 - 1.0 + x) * half_wide * 2.0 / 3.0, y * half_tall, 0.0)
            };
            (0..care.film).map(spot).collect()
        })
        .collect();
    let shine = |light: &Light, k: usize| {
        let (at, normal) = (start[k], mesh.points[k].normal);
        let whole = light.on(light.at, at, normal);
        if whole.max_element() < 1e-4 {
            return Vec3::ZERO;
        }
        // Some places on the lamp, or the edge of its shadow would be a hard line.
        let seen = (0..care.lamp)
            .filter(|&n| {
                let high = 1.0 - 2.0 * (n as f32 + 0.5) / care.lamp as f32;
                let (turn, wide) = (n as f32 * 2.399_963, (1.0 - high * high).sqrt());
                let off = Vec3::new(turn.cos() * wide, high, turn.sin() * wide) * light.size * 0.7;
                tree.open(at, light.at + off)
            })
            .count();
        whole * (seen as f32 / care.lamp as f32)
    };
    // How light the film alone would make each point, for a white film.
    let film_on = |at: Vec3, normal: Vec3, film: &[f32; 3]| {
        let area = half_wide * half_tall * 4.0 / 3.0;
        (0..3)
            .map(|third| {
                let from = middle + Vec3::X * (third as f32 - 1.0) * half_wide * 2.0 / 3.0;
                let way = from - at;
                let far = way.length_squared();
                let way = way / far.sqrt();
                film[third] * normal.dot(way).max(0.0) * (-way.z).max(0.0) * area / (std::f32::consts::PI * far + area)
            })
            .sum::<f32>()
    };
    let first: Vec<(Lit, f32)> = spread_out(mesh.points.len(), |k| {
        let (at, normal) = (start[k], mesh.points[k].normal);
        let film = std::array::from_fn(|third| {
            let seen = |spot: &&Vec3| normal.dot(**spot - at) > 0.0 && tree.open(at, **spot);
            spots[third].iter().filter(seen).count() as f32 / care.film as f32
        });
        let lit = Lit {
            lamps: lights.lamps.iter().map(|light| shine(light, k)).sum(),
            still: lights.still.iter().map(|light| shine(light, k)).sum(),
            film,
            ..Lit::default()
        };
        (lit, film_on(at, normal, &film))
    });

    let ways = spread(care.ways);
    let mut bounced = spread_out(mesh.points.len(), |k| {
        let (at, normal) = (start[k], mesh.points[k].normal);
        let side = normal.any_orthonormal_vector();
        let other = normal.cross(side);
        let (mut lamps, mut still, mut back, mut open) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0);
        for way in &ways {
            let way = side * way.x + other * way.y + normal * way.z;
            let Some(hit) = tree.meet(at.into(), way.into(), 60.0, false) else {
                still += (lights.sky)(way);
                open += 1.0;
                continue;
            };
            open += (hit.far / 1.6).min(1.0);
            if !hit.front {
                continue;
            }
            let points = tree.threes[hit.three].points.map(|p| p as usize);
            let share = [1.0 - hit.b - hit.c, hit.b, hit.c];
            let paint = &mesh.points[points[0]].paint;
            for (p, share) in points.into_iter().zip(share) {
                // A small spot right beside a lamp is met by one ray or by none: it counts for less.
                let lit = first[p].0.lamps;
                lamps += lit * (1.2 / lit.max_element().max(1.2)) * paint.colour * share;
                still += first[p].0.still * paint.colour * share;
                back += first[p].1 * paint.colour.element_sum() / 3.0 * share;
            }
        }
        let count = ways.len() as f32;
        Lit { lamps: lamps / count, still: still / count, back: back / count, open: open / count, ..Lit::default() }
    });
    even_out(&mut bounced, mesh);
    // What came back once comes back again, a little less each time.
    let again = 2.0;
    bounced
        .iter()
        .zip(&first)
        .map(|(bounced, (direct, _))| Lit {
            lamps: direct.lamps + bounced.lamps * again,
            still: direct.still + bounced.still * 1.3,
            film: direct.film,
            back: bounced.back * again,
            open: bounced.open,
        })
        .collect()
}
