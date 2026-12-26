//! Draws the room and what is in it, for both eyes, with wgpu alone: the same on a headset, and to a picture with none.

use glam::{Mat4, Vec3};

use crate::rooms::Kind;
use crate::space::{Eye, Pose, Surface};

/// The colour targets are sRGB: the shaders write light, and the hardware turns it into what a screen is sent.
pub const TARGET: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// What is behind everything else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Behind {
    /// One of the rooms.
    Room(Kind),
    /// The real one: the picture is left see-through where nothing is drawn.
    Real,
    /// Nothing but black, such as around a 360° film.
    Dark,
}

/// The light the film throws into the room, already smoothed and held back by the flash guard (`around.rs`): linear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glow {
    /// The average light of the picture's left, middle and right thirds, from the top row to the bottom: [row][third].
    pub parts: [[Vec3; 3]; 2],
    /// How much of it reaches the walls, from 0 to 1.
    pub strength: f32,
}

/// A hand or a controller.
#[derive(Clone, Debug, PartialEq)]
pub struct Hand {
    pub held: Held,
    /// Where its ray starts and points. `None`: it isn't pointing at anything, so there is no ray.
    pub ray: Option<Pose>,
    /// How far along the ray it meets something, in metres.
    pub far: Option<f32>,
    /// How far the trigger or the pinch is closed, from 0 to 1.
    pub pressed: f32,
    /// It did something last, so its ray shows whole; the other's is faint.
    pub leads: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Held {
    /// Our own plain drawing of a controller, at its grip.
    Controller { grip: Pose, left: bool },
    /// The 26 joints of `XR_EXT_hand_tracking` in its order, and the radius of each.
    Hand { joints: Box<[(Vec3, f32); 26]> },
    /// A television's remote is drawn there with the sets, so only the ray is.
    Remote,
    /// A computer's mouse, which points from the eyes: only the dot where it meets something is drawn.
    Nothing,
}

/// Somebody else in a watch party: a seat with their name over it. Never a face.
#[derive(Clone, Debug)]
pub struct Guest {
    /// The floor under their seat, in the same space as everything else here: a seat of [`crate::rooms::Plan`] put through
    /// `World::room`.
    pub seat: Pose,
    /// Their colour, linear.
    pub colour: Vec3,
    /// Their name, drawn (premultiplied, as a [`Surface`]'s) with its size in pixels.
    pub name: Option<(wgpu::TextureView, (u32, u32))>,
    /// Paused, or not caught up: drawn fainter.
    pub away: bool,
}

/// Everything there is to draw in one frame.
pub struct World<'a> {
    pub behind: Behind,
    /// Where the room's floor under the middle seat is.
    pub room: Mat4,
    /// How light the room is, from 0 (only the film's light) to 1.
    pub lamps: f32,
    /// How much light is left to the real room, where that is behind everything.
    pub real: f32,
    pub glow: Glow,
    pub surfaces: &'a [Surface],
    /// The runtime shows these itself, under this picture: they are drawn as holes. The others are drawn whole.
    pub layered: &'a [crate::space::Which],
    pub hands: &'a [Hand],
    pub guests: &'a [Guest],
    /// Soft light on a sphere around the person, equirectangular with the middle ahead; the guarded cells of
    /// `around.rs`, to be sampled smoothly and never sharpened. Linear light.
    pub around: Option<&'a wgpu::TextureView>,
    /// Which way that sphere's middle is.
    pub ahead: f32,
    /// How far the view closes in from its edges, from 0 to 1.
    pub vignette: f32,
    /// How much of the room is seen, for the fade from one to another: 1 is all of it. Surfaces don't fade with it.
    pub seen: f32,
}

/// Both eyes' targets.
pub struct Targets<'a> {
    pub eyes: [&'a wgpu::TextureView; 2],
    pub size: (u32, u32),
    /// Straight to a picture for looking at, on black; otherwise premultiplied alpha is left for the compositor. There is no
    /// compositor then, so `World::layered` is not looked at and every surface is drawn whole.
    pub flat: bool,
}

mod painter;
mod parts;
mod things;
pub use painter::{Cost, Painter};

/// Near and far, in metres.
pub const RANGE: (f32, f32) = (0.05, 120.0);

/// Both eyes, for a head at `head`, with nothing known of the headset: what `--look` uses.
pub fn eyes_at(head: Pose, fov: crate::space::Fov) -> [Eye; 2] {
    [-0.0315_f32, 0.0315].map(|side| Eye { pose: head.then(&Pose { at: Vec3::X * side, ..Pose::IDENTITY }), fov })
}
