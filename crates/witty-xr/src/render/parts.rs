//! The numbers and textures the shaders are given.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};

use crate::rooms::{chance, smooth};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Patch {
    /// Its middle, and how large it is in square metres.
    pub at: Vec4,
    pub facing: Vec4,
    pub colour: Vec4,
}

/// What every shader knows of one eye's picture. As `Frame` in common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Frame {
    pub clip: Mat4,
    pub back: Mat4,
    pub room: Mat4,
    pub film: Mat4,
    /// The eye, and how large a pixel is in radians.
    pub eye: Vec4,
    /// The lamps, how much of the room is seen, how much light is around, and how many guests there are.
    pub light: Vec4,
    /// Between the eyes, and which way the light around looks.
    pub head: Vec4,
    /// Half the film's width and height, and whether it is mirrored in things.
    pub shape: Vec4,
    pub average: Vec4,
    /// The eye's edges, as tangents: left, right, up, down.
    pub edges: Vec4,
    pub patches: [Patch; 6],
    /// Each guest's light: where, then its colour.
    pub guests: [[Vec4; 2]; 8],
}

/// One thing that is drawn. What `a` to `e` are is in the shader that draws it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Item {
    pub place: Mat4,
    pub a: Vec4,
    pub b: Vec4,
    pub c: Vec4,
    pub d: Vec4,
    pub e: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Dot {
    pub way: Vec3,
    pub size: f32,
    pub colour: Vec3,
    pub moon: f32,
}

pub const GRAIN: u32 = 512;

/// Cloth, wood and soft patches, one in each colour, around a middle of a half; every smaller size after it. It repeats.
pub fn grain() -> Vec<Vec<u8>> {
    let hill = |x: f32, y: f32, across: u32, up: u32, seed: u32| {
        let (x, y) = (x * across as f32, y * up as f32);
        let (cx, cy) = (x.floor(), y.floor());
        let (fx, fy) = (smooth(0.0, 1.0, x - cx), smooth(0.0, 1.0, y - cy));
        let at = |dx: u32, dy: u32| {
            chance(((cx as u32 + dx) % across) * 7919 + ((cy as u32 + dy) % up) * 104_729 + seed * 15_485_863)
        };
        let low = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
        let high = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
        low + (high - low) * fy - 0.5
    };
    let size = GRAIN as usize;
    let mut now = vec![0.0_f32; size * size * 4];
    for (k, out) in now.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((k % size) as f32 / size as f32, (k / size) as f32 / size as f32);
        let weave = (x * 128.0 * std::f32::consts::TAU).sin() * (y * 128.0 * std::f32::consts::TAU).sin();
        out[0] =
            0.10 * weave + 0.55 * hill(x, y, 256, 256, 1) + 0.35 * hill(x, y, 90, 90, 2) + 0.2 * hill(x, y, 24, 24, 3);
        let bend = y + 0.012 * hill(x, y, 3, 4, 4);
        out[1] = 0.55 * hill(x, bend.rem_euclid(1.0), 3, 46, 5)
            + 0.50 * hill(x, bend.rem_euclid(1.0), 7, 150, 6)
            + 0.45 * hill(x, y, 2, 11, 7);
        out[2] = 0.7 * hill(x, y, 3, 3, 8)
            + 0.45 * hill(x, y, 7, 7, 9)
            + 0.3 * hill(x, y, 17, 17, 10)
            + 0.12 * hill(x, y, 60, 60, 11);
        out[3] = 0.0;
    }
    let mut sizes = Vec::new();
    let mut side = size;
    loop {
        sizes.push(now.iter().map(|x| ((x + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8).collect());
        if side == 1 {
            return sizes;
        }
        let half = side / 2;
        let mut next = vec![0.0; half * half * 4];
        for (k, out) in next.iter_mut().enumerate() {
            let (c, x, y) = (k % 4, k / 4 % half * 2, k / 4 / half * 2);
            let at = |x: usize, y: usize| now[(y * side + x) * 4 + c];
            *out = (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0;
        }
        now = next;
        side = half;
    }
}
