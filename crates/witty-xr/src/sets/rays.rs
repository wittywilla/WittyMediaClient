//! Triangles that rays can be sent at: for the soft shadows a set has on itself, and for what is mirrored in it.

use glam::{Vec3, Vec3A};

struct Node {
    least: Vec3A,
    most: Vec3A,
    /// The first of its two parts, or the first triangle when `count` isn't 0.
    first: u32,
    count: u32,
}

pub struct Rays {
    nodes: Vec<Node>,
    /// A corner, the two sides from it, and which triangle it was.
    threes: Vec<(Vec3A, Vec3A, Vec3A, u32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub far: f32,
    /// Which triangle, and how much of its second and third corner.
    pub three: usize,
    pub share: (f32, f32),
    pub front: bool,
}

impl Rays {
    pub fn new(threes: impl Iterator<Item = [Vec3; 3]>) -> Self {
        let threes: Vec<_> =
            threes.enumerate().map(|(k, [a, b, c])| (a.into(), (b - a).into(), (c - a).into(), k as u32)).collect();
        let count = threes.len();
        let mut all = Self { nodes: vec![Node { least: Vec3A::ZERO, most: Vec3A::ZERO, first: 0, count: 0 }], threes };
        all.split(0, 0, count);
        all
    }

    fn split(&mut self, node: usize, from: usize, to: usize) {
        let (mut least, mut most) = (Vec3A::INFINITY, Vec3A::NEG_INFINITY);
        for &(a, ab, ac, _) in &self.threes[from..to] {
            for p in [a, a + ab, a + ac] {
                least = least.min(p);
                most = most.max(p);
            }
        }
        if to - from <= 4 {
            self.nodes[node] = Node { least, most, first: from as u32, count: (to - from) as u32 };
            return;
        }
        let wide = most - least;
        let axis = if wide.x > wide.y.max(wide.z) { 0 } else { 1 + usize::from(wide.z > wide.y) };
        let half = (to - from) / 2;
        let middle = |t: &(Vec3A, Vec3A, Vec3A, u32)| (t.0 + (t.1 + t.2) / 3.0)[axis];
        self.threes[from..to].select_nth_unstable_by(half, |a, b| middle(a).total_cmp(&middle(b)));
        let first = self.nodes.len();
        for _ in 0..2 {
            self.nodes.push(Node { least, most, first: 0, count: 0 });
        }
        self.nodes[node] = Node { least, most, first: first as u32, count: 0 };
        self.split(first, from, from + half);
        self.split(first + 1, from + half, to);
    }

    /// The nearest triangle within `far`, or with `any` just whether there is one.
    pub fn meet(&self, from: Vec3, way: Vec3, mut far: f32, any: bool) -> Option<Hit> {
        let (from, way) = (Vec3A::from(from), Vec3A::from(way));
        let over = way.recip();
        let mut best = None;
        let mut stack = [0_u32; 64];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let node = &self.nodes[stack[top] as usize];
            let (one, two) = ((node.least - from) * over, (node.most - from) * over);
            if one.min(two).max_element().max(0.0) > one.max(two).min_element().min(far) {
                continue;
            }
            if node.count == 0 {
                stack[top] = node.first;
                stack[top + 1] = node.first + 1;
                top += 2;
                continue;
            }
            for &(a, ab, ac, three) in &self.threes[node.first as usize..(node.first + node.count) as usize] {
                let p = way.cross(ac);
                let det = ab.dot(p);
                if det.abs() < 1e-14 {
                    continue;
                }
                let s = from - a;
                let b = s.dot(p) / det;
                let q = s.cross(ab);
                let (c, d) = (way.dot(q) / det, ac.dot(q) / det);
                if b >= 0.0 && c >= 0.0 && b + c <= 1.0 && d > 1e-5 && d < far {
                    far = d;
                    best = Some(Hit { far, three: three as usize, share: (b, c), front: det > 0.0 });
                    if any {
                        return best;
                    }
                }
            }
        }
        best
    }
}

/// Directions over the half around +z, more of them where they count more, spread evenly.
pub fn spread(count: u32) -> Vec<Vec3> {
    (0..count)
        .map(|k| {
            let r = ((k as f32 + 0.5) / count as f32).sqrt();
            let turn = k as f32 * 2.399_963;
            Vec3::new(r * turn.cos(), r * turn.sin(), (1.0 - r * r).sqrt())
        })
        .collect()
}

/// Runs `work` for every number below `count`, on a few threads.
pub fn each<T: Clone + Default + Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut all = vec![T::default(); count];
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 8));
    let share = count.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (k, part) in all.chunks_mut(share).enumerate() {
            let work = &work;
            scope.spawn(move || {
                for (i, one) in part.iter_mut().enumerate() {
                    *one = work(k * share + i);
                }
            });
        }
    });
    all
}
