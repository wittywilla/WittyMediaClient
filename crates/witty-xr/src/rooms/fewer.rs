//! A room with fewer triangles, for a phone's chip. First goes what nobody can see from any of the person's seats, also
//! standing up or leaning. Then points are taken away one by one, always the one that changes the least of what the eyes
//! see: far ones before near ones, and none where the light or an edge would look different.
//!
//! Only the triangles change. The points stay where they were, with the light that was worked out for them.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use glam::Vec3;

use super::shape::Mesh;
use super::{EYES, Plan, Vertex, bake};

/// How much of a room is kept, and how much where the rest wouldn't be missed.
const KEPT: f32 = 0.5;
const LEAST: f32 = 0.35;

pub fn fewer(mesh: &Mesh, points: &[Vertex], plan: &Plan) -> Vec<u32> {
    let [target, least] = [KEPT, LEAST].map(|part| (mesh.corners.len() as f32 / 3.0 * part) as usize);
    let mut left = Left::new(points, seen(mesh, plan), plan);
    let before = left.threes.len();
    let (count, wrong) = left.thin(target, least);
    log::info!(
        "{} triangles, {before} of them seen, {count} left, and at most {wrong:.1} wrong",
        mesh.corners.len() / 3
    );
    left.threes.iter().filter(|three| three[0] != three[1]).flatten().copied().collect()
}

/// Where the person's eyes may be.
fn eyes(plan: &Plan) -> Vec<Vec3> {
    let mut all = Vec::new();
    for seat in &plan.rows {
        for (high, wide) in [(EYES, 0.0), (EYES, 0.35), (EYES + 0.55, 0.0), (EYES + 0.55, 0.45), (EYES + 0.55, 0.9)] {
            for (x, z) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                all.push(seat.point(Vec3::new(x * wide, high, z * wide)));
                if wide == 0.0 {
                    break;
                }
            }
        }
    }
    all
}

/// The triangles that can be seen, and those beside them, since only a few places on each are tried.
fn seen(mesh: &Mesh, plan: &Plan) -> Vec<[u32; 3]> {
    let (tree, eyes) = (bake::Tree::new(mesh, true), eyes(plan));
    let threes = mesh.corners.as_chunks::<3>().0;
    let at = |k: u32| mesh.points[k as usize].at;
    // Turned away from everybody, hidden, or seen.
    let found = bake::spread_out(threes.len(), |k| {
        let [a, b, c] = threes[k].map(at);
        let (up, middle) = ((b - a).cross(c - a), (a + b + c) / 3.0);
        let mut ahead = eyes.iter().filter(|&&eye| up.dot(eye - a) > 0.0).peekable();
        if ahead.peek().is_none() {
            return 0_u8;
        }
        let places = [middle, middle.lerp(a, 0.8), middle.lerp(b, 0.8), middle.lerp(c, 0.8)];
        1 + u8::from(ahead.any(|&eye| places.iter().any(|&place| tree.open(eye, place))))
    });
    let mut near = HashMap::new();
    for (three, _) in threes.iter().zip(&found).filter(|(_, found)| **found == 2) {
        for &k in three {
            near.insert(at(k).to_array().map(f32::to_bits), ());
        }
    }
    let beside = |k: u32| near.contains_key(&at(k).to_array().map(f32::to_bits));
    let kept = |(three, found): (&[u32; 3], &u8)| {
        (*found == 2 || *found == 1 && three.iter().any(|&k| beside(k))).then_some(*three)
    };
    threes.iter().zip(&found).filter_map(kept).collect()
}

/// What is left of the triangles. One that is gone has the same corner three times.
struct Left<'a> {
    points: &'a [Vertex],
    threes: Vec<[u32; 3]>,
    /// How each point looks: with the lamps up, and by the film alone.
    looks: Vec<[Vec3; 2]>,
    /// Points at the same place, which have to move together: the place of each point, and the triangles around each place.
    place: Vec<u32>,
    around: Vec<Vec<u32>>,
    at: Vec<Vec3>,
    /// How far away the nearest eyes are.
    far: Vec<f32>,
    /// How much is wrong at a place already.
    wrong: Vec<f32>,
    /// How often its surroundings changed.
    turn: Vec<u32>,
}

/// One point that could go: how much it would show, which place, the one it goes to, and the turns this was worked out in.
type Step = Reverse<(u32, u32, u32, u32, u32)>;

impl<'a> Left<'a> {
    fn new(points: &'a [Vertex], threes: Vec<[u32; 3]>, plan: &Plan) -> Self {
        let mut places = HashMap::new();
        let mut at = Vec::new();
        let place: Vec<u32> = points
            .iter()
            .map(|p| {
                *places.entry(p.at.map(f32::to_bits)).or_insert_with(|| {
                    at.push(Vec3::from_array(p.at));
                    at.len() as u32 - 1
                })
            })
            .collect();
        let mut around = vec![Vec::new(); at.len()];
        for (k, three) in threes.iter().enumerate() {
            for &corner in three {
                around[place[corner as usize] as usize].push(k as u32);
            }
        }
        let eyes: Vec<Vec3> = plan.rows.iter().map(|seat| seat.point(Vec3::Y * EYES)).collect();
        let far =
            at.iter().map(|p| eyes.iter().map(|eye| eye.distance(*p)).fold(f32::MAX, f32::min).max(0.6)).collect();
        let (wrong, turn) = (vec![0.0; at.len()], vec![0; at.len()]);
        Self { points, threes, looks: points.iter().map(looks).collect(), place, around, at, far, wrong, turn }
    }

    fn thin(&mut self, target: usize, least: usize) -> (usize, f32) {
        let mut heap: BinaryHeap<Step> = BinaryHeap::new();
        for from in 0..self.at.len() as u32 {
            self.offer(from, &mut heap);
        }
        let (mut count, mut most) = (self.threes.len(), 0.0_f32);
        while count > least {
            let Some(Reverse((cost, from, to, one, two))) = heap.pop() else { break };
            if self.turn[from as usize] != one || self.turn[to as usize] != two {
                continue;
            }
            // From here on only what nobody can see.
            if count <= target && f32::from_bits(cost) > 1.0 {
                break;
            }
            let Some(change) = self.change(from, to) else { continue };
            let mut ring = self.beside(from);
            for (k, three) in change {
                self.threes[k as usize] = three;
                if three[0] == three[1] {
                    count -= 1;
                } else {
                    self.around[to as usize].push(k);
                }
            }
            most = most.max(f32::from_bits(cost));
            self.around[from as usize].clear();
            self.turn[from as usize] += 1;
            self.wrong[to as usize] = self.wrong[to as usize].max(f32::from_bits(cost));
            ring.extend(self.beside(to));
            ring.push(to);
            ring.sort_unstable();
            ring.dedup();
            // Those that are gone leave the lists of all that they touched.
            let threes = &self.threes;
            for &near in &ring {
                self.around[near as usize].retain(|&k| threes[k as usize][0] != threes[k as usize][1]);
            }
            for &near in &ring {
                self.turn[near as usize] += 1;
            }
            for near in ring {
                self.offer(near, &mut heap);
            }
        }
        (count, most)
    }

    /// The places that share an edge with one.
    fn beside(&self, from: u32) -> Vec<u32> {
        let corners = self.around[from as usize].iter().flat_map(|&k| self.threes[k as usize]);
        let mut all: Vec<u32> = corners.map(|k| self.place[k as usize]).filter(|&p| p != from).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Puts the best way for a place to go on the heap.
    fn offer(&self, from: u32, heap: &mut BinaryHeap<Step>) {
        let costs = self.beside(from).into_iter().filter_map(|to| Some((self.cost(from, to)?, to)));
        if let Some((cost, to)) = costs.min_by(|a, b| a.0.total_cmp(&b.0)) {
            heap.push(Reverse((cost.to_bits(), from, to, self.turn[from as usize], self.turn[to as usize])));
        }
    }

    /// The triangles about a place, once it has moved to another. None where that can't be: each surface that meets at the
    /// first has to go on at the second, or a gap would open between them.
    fn change(&self, from: u32, to: u32) -> Option<Vec<(u32, [u32; 3])>> {
        let around = &self.around[from as usize];
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        for &k in around {
            let three = self.threes[k as usize];
            let find = |place: u32| three.into_iter().find(|&p| self.place[p as usize] == place);
            if let (Some(a), Some(b)) = (find(from), find(to))
                && !pairs.contains(&(a, b))
            {
                pairs.push((a, b));
            }
        }
        let mut all = Vec::with_capacity(around.len());
        for &k in around {
            let three = self.threes[k as usize];
            if three.iter().any(|&p| self.place[p as usize] == to) {
                all.push((k, [three[0]; 3]));
                continue;
            }
            let mut new = three;
            for corner in &mut new {
                if self.place[*corner as usize] == from {
                    *corner = pairs.iter().find(|(a, _)| a == corner)?.1;
                }
            }
            let up = |three: [u32; 3]| {
                let [a, b, c] = three.map(|p| self.at[self.place[p as usize] as usize]);
                (b - a).cross(c - a)
            };
            // None may turn over or fold.
            let (was, is) = (up(three), up(new));
            if is.dot(was) <= 0.5 * is.length() * was.length() {
                return None;
            }
            all.push((k, new));
        }
        Some(all)
    }

    /// Its height as a part of its longest side: 0.87 when all sides are the same.
    fn thick(&self, three: [u32; 3]) -> f32 {
        let [a, b, c] = three.map(|p| self.at[self.place[p as usize] as usize]);
        let long = a.distance_squared(b).max(b.distance_squared(c)).max(c.distance_squared(a));
        (b - a).cross(c - a).length() / long.max(1e-12)
    }

    /// How differently its corners look.
    fn varies(&self, three: [u32; 3]) -> f32 {
        let [a, b, c] = three.map(|p| self.looks[p as usize]);
        let of = |k: usize| (a[k].max(b[k]).max(c[k]) - a[k].min(b[k]).min(c[k])).max_element();
        of(0).max(of(1))
    }

    /// How much it shows when a place moves to another: about 1 is what can just be seen.
    fn cost(&self, from: u32, to: u32) -> Option<f32> {
        let change = self.change(from, to)?;
        let was = self.at[from as usize];
        let mut most = 0.0_f32;
        let mut done: Vec<u32> = Vec::new();
        for &(k, _) in &change {
            let three = self.threes[k as usize];
            let Some(old) = three.into_iter().find(|&p| self.place[p as usize] == from) else { continue };
            if done.contains(&old) {
                continue;
            }
            done.push(old);
            // Where the point was, on what is there now.
            let mut best = (was.distance_squared(self.at[to as usize]), [to; 3], [1.0, 0.0, 0.0]);
            let mut met = false;
            for &(k, new) in &change {
                if new[0] == new[1] || !self.threes[k as usize].contains(&old) {
                    continue;
                }
                let share = nearest(was, new.map(|p| self.at[self.place[p as usize] as usize]));
                let on: Vec3 = new.iter().zip(share).map(|(&p, s)| self.at[self.place[p as usize] as usize] * s).sum();
                let off = on.distance_squared(was);
                if !met || off < best.0 {
                    best = (off, new, share);
                    met = true;
                }
            }
            most = most.max(best.0.sqrt() / self.far[from as usize] / 0.0015);
            if !met {
                continue;
            }
            let (_, new, share) = best;
            let mixed =
                |part: &dyn Fn(u32) -> Vec3| new.iter().zip(share).map(|(&p, s)| part(p) * s).sum::<Vec3>() - part(old);
            for look in [|two: [Vec3; 2]| two[0], |two: [Vec3; 2]| two[1]] {
                most = most.max(mixed(&|p| look(self.looks[p as usize])).abs().max_element() / 0.005);
            }
            let normal = |p: u32| {
                let n = self.points[p as usize].normal;
                Vec3::new(f32::from(n[0]), f32::from(n[1]), f32::from(n[2])) / 127.0
            };
            most = most.max(mixed(&normal).length() / 0.35);
            let uv = |p: u32| Vec3::new(self.points[p as usize].uv[0], self.points[p as usize].uv[1], 0.0);
            most = most.max(mixed(&uv).length() / 0.08);
        }
        // Light that changes along a splinter is a streak, however right its corners are.
        for &(k, new) in change.iter().filter(|(_, new)| new[0] != new[1]) {
            let thicker = (self.thick(new) / self.thick(self.threes[k as usize]).max(1e-6)).min(1.0);
            most = most.max(self.varies(new) * (1.0 - thicker) * (1.0 - self.thick(new) / 0.5) / 0.025);
        }
        // Small mistakes that follow each other add up.
        Some(most + self.wrong[from as usize])
    }
}

/// About how a point looks on the display, from 0 to 1.
fn looks(point: &Vertex) -> [Vec3; 2] {
    let root = |c: [u8; 4]| Vec3::new(f32::from(c[0]), f32::from(c[1]), f32::from(c[2])) / 255.0;
    let square = |c: [u8; 4]| root(c) * root(c);
    let last = |c: [u8; 4]| f32::from(c[3]) / 255.0;
    let (colour, still) = (square(point.colour), square(point.still) * 4.0);
    let own = last(point.colour);
    let always = f32::from(point.normal[3]) / 127.0;
    let film = root(point.film).element_sum() / 3.0 * 0.25 + last(point.still).powi(2) * 0.25;
    let shown = |light: Vec3, own: f32| (colour * (light + own)).max(Vec3::ZERO).min(Vec3::ONE).map(f32::sqrt);
    [shown(square(point.lamps) * 4.0 + still, own + always), shown(still + film, always)]
}

/// The shares of a triangle's corners in the place on it that is nearest to a point.
fn nearest(p: Vec3, [a, b, c]: [Vec3; 3]) -> [f32; 3] {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let up = ab.cross(ac);
    let all = up.length_squared().max(1e-20);
    let v = ap.cross(ac).dot(up) / all;
    let w = ab.cross(ap).dot(up) / all;
    if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
        return [1.0 - v - w, v, w];
    }
    let on =
        |from: Vec3, to: Vec3| ((p - from).dot(to - from) / (to - from).length_squared().max(1e-20)).clamp(0.0, 1.0);
    let (one, two, three) = (on(a, b), on(b, c), on(c, a));
    let sides = [
        (a.lerp(b, one), [1.0 - one, one, 0.0]),
        (b.lerp(c, two), [0.0, 1.0 - two, two]),
        (c.lerp(a, three), [three, 0.0, 1.0 - three]),
    ];
    sides
        .into_iter()
        .min_by(|a, b| a.0.distance_squared(p).total_cmp(&b.0.distance_squared(p)))
        .map_or([1.0, 0.0, 0.0], |s| s.1)
}
