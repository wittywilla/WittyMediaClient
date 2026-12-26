//! The drawing itself: one pass for each eye, with everything a frame needs written to the card once before them.

use std::mem::size_of;
use std::thread::JoinHandle;

use bytemuck::Pod;
use glam::{Mat4, Vec3, Vec4};
use wgpu::util::DeviceExt;

use super::parts::{self, Dot, Frame, Item, Patch};
use super::things::{self, Skin};
use super::{Behind, DEPTH, Glow, Held, RANGE, TARGET, Targets, World};
use crate::plate;
use crate::rooms::{self, Kind, Part, Room, Vertex};
use crate::sets::draw::{Light, Sets, Standing};
use crate::space::{Eye, Pose, Shape, Surface, Which};

/// Items stand this far apart in their buffer: what every card can do.
const SLOT: u64 = 256;
/// How many things there can be in one frame, for both eyes together.
const ITEMS: usize = 160;
const BONES: u64 = 1024;
const SAMPLES: u32 = 4;
/// A room comes up softly over this many frames once it is built.
const RISE: u32 = 30;
/// A picture that wasn't shown for this many frames is let go of.
const KEEP: u32 = 60;
/// How much of the film's light the walls get: a little more than they would, as eyes that are used to the dark see it.
const THROWN: f32 = 2.4;
/// The panel's mesh is this many parts wide; the sphere's this many by half.
const BENT: u32 = 96;
const ROUND: u32 = 128;

/// What the last frame took, for one eye.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    pub triangles: u32,
    pub draws: u32,
}

struct Solid {
    points: wgpu::Buffer,
    corners: wgpu::Buffer,
    count: u32,
}

impl Solid {
    fn new<P: Pod>(device: &wgpu::Device, label: &str, points: &[P], corners: &[u32]) -> Self {
        let buffer = |contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
        };
        Self {
            points: buffer(bytemuck::cast_slice(points), wgpu::BufferUsages::VERTEX),
            corners: buffer(bytemuck::cast_slice(corners), wgpu::BufferUsages::INDEX),
            count: corners.len() as u32,
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, cost: &mut Cost) {
        pass.set_vertex_buffer(0, self.points.slice(..));
        pass.set_index_buffer(self.corners.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.count, 0, 0..1);
        cost.triangles += self.count / 3;
        cost.draws += 1;
    }
}

struct Here {
    mesh: Solid,
    parts: Vec<Part>,
    sky: Option<wgpu::TextureView>,
    stars: Option<(wgpu::Buffer, u32)>,
    shown: u32,
}

enum Place {
    Empty,
    /// Being built, on its own thread.
    Coming(JoinHandle<Room>),
    Here(Box<Here>),
    /// It couldn't be built, and would not be the next time either.
    Failed,
}

struct Buffers {
    size: (u32, u32),
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
}

struct Pipes {
    room: wgpu::RenderPipeline,
    thing: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    stars: wgpu::RenderPipeline,
    shown: wgpu::RenderPipeline,
    hole: wgpu::RenderPipeline,
    mark: wgpu::RenderPipeline,
    closed: wgpu::RenderPipeline,
    hand_depth: wgpu::RenderPipeline,
    hand: wgpu::RenderPipeline,
}

/// A picture's bind group, kept while the picture is shown.
struct Kept {
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
    last: u32,
}

/// Draws a [`World`]. Rooms are built on a thread of their own when they are first needed: until one is there it is black
/// behind the surfaces and the hands.
///
/// What a frame needs is written into the same buffers every time, so there is one [`Painter::draw`] to each submission.
pub struct Painter {
    pipes: Pipes,
    frame_layout: wgpu::BindGroupLayout,
    item_layout: wgpu::BindGroupLayout,
    frames: wgpu::Buffer,
    items: wgpu::Buffer,
    bones: wgpu::Buffer,
    bones_group: wgpu::BindGroup,
    repeating: wgpu::Sampler,
    clamping: wgpu::Sampler,
    grain: wgpu::TextureView,
    nothing: wgpu::TextureView,
    frame_groups: Vec<Kept>,
    item_groups: Vec<Kept>,
    rooms: [Place; 3],
    /// The room the last frame was in.
    asked: Option<Kind>,
    light: bool,
    panel: Solid,
    sphere: Solid,
    controller: Solid,
    hand: Solid,
    /// The television sets, once there is one, and how they stand in the room.
    sets: Option<Box<Sets>>,
    standing: Option<(Light, Vec<Standing>)>,
    /// The name of what a hand points at, with where it is.
    tag: Option<(Vec3, wgpu::TextureView, (u32, u32), f32)>,
    /// A screen that isn't one of the surfaces, and throws the room's light instead of them.
    lamp: Option<(Pose, Shape)>,
    buffers: Option<Buffers>,
    count: u32,
    /// Written over every frame, and never let go.
    staged: Vec<u8>,
    steps: Vec<(Step, u32)>,
    cost: Cost,
    shadow: Cost,
}

/// One thing to draw, in their order. `group` is the picture it is drawn with.
#[derive(Clone, Copy)]
enum Step {
    Controller {
        group: usize,
    },
    Room {
        group: usize,
    },
    Sky {
        group: usize,
    },
    /// The television sets that stand in the room.
    Sets {
        group: usize,
    },
    /// `own`: the person's own, which nothing of the room covers.
    Surface {
        hole: bool,
        sphere: bool,
        own: bool,
        group: usize,
    },
    Mark {
        own: bool,
        group: usize,
    },
    Hand {
        which: u64,
    },
    Closing {
        group: usize,
    },
}

impl Step {
    fn is_own(self) -> bool {
        match self {
            Self::Controller { .. } | Self::Hand { .. } | Self::Closing { .. } => true,
            Self::Room { .. } | Self::Sky { .. } | Self::Sets { .. } => false,
            Self::Surface { own, .. } | Self::Mark { own, .. } => own,
        }
    }

    fn group(self) -> usize {
        match self {
            Self::Hand { .. } => 0,
            Self::Controller { group }
            | Self::Room { group }
            | Self::Sky { group }
            | Self::Sets { group }
            | Self::Surface { group, .. }
            | Self::Mark { group, .. }
            | Self::Closing { group } => group,
        }
    }
}

impl Here {
    /// The parts of the room that can be seen. Those beside each other go in one draw.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, sight: &Mat4, cost: &mut Cost) {
        pass.set_vertex_buffer(0, self.mesh.points.slice(..));
        pass.set_index_buffer(self.mesh.corners.slice(..), wgpu::IndexFormat::Uint32);
        let mut draw = |from: u32, to: u32| {
            if to > from {
                pass.draw_indexed(from..to, 0, 0..1);
                cost.triangles += (to - from) / 3;
                cost.draws += 1;
            }
        };
        let (mut from, mut to) = (0, 0);
        for part in &self.parts {
            if !is_seen(sight, part) {
                continue;
            }
            if part.corners.0 != to {
                draw(from, to);
                from = part.corners.0;
            }
            to = part.corners.1;
        }
        draw(from, to);
    }
}

/// Whether some of a part can be inside the eye's edges.
fn is_seen(sight: &Mat4, part: &Part) -> bool {
    if part.corners.0 == part.corners.1 {
        return false;
    }
    let mut outside = [true; 5];
    for k in 0..8 {
        let pick = |bit: usize, axis: usize| if k & bit == 0 { part.least[axis] } else { part.most[axis] };
        let at = *sight * Vec4::new(pick(1, 0), pick(2, 1), pick(4, 2), 1.0);
        for (out, over) in outside.iter_mut().zip([at.x + at.w, at.w - at.x, at.y + at.w, at.w - at.y, at.z]) {
            *out &= over < 0.0;
        }
    }
    !outside.contains(&true)
}

/// Everything that differs between two pipelines.
#[derive(Clone, Copy)]
struct Pipe<'a> {
    label: &'a str,
    module: &'a wgpu::ShaderModule,
    vertex: &'a str,
    fragment: &'a str,
    layout: &'a wgpu::PipelineLayout,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    blend: Option<wgpu::BlendState>,
    writes: wgpu::ColorWrites,
    strip: bool,
    cull: bool,
    depth_write: bool,
    depth: wgpu::CompareFunction,
}

fn pipeline(device: &wgpu::Device, pipe: &Pipe<'_>) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(pipe.label),
        layout: Some(pipe.layout),
        vertex: wgpu::VertexState {
            module: pipe.module,
            entry_point: Some(pipe.vertex),
            compilation_options: Default::default(),
            buffers: pipe.buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: if pipe.strip {
                wgpu::PrimitiveTopology::TriangleStrip
            } else {
                wgpu::PrimitiveTopology::TriangleList
            },
            cull_mode: pipe.cull.then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(pipe.depth_write),
            depth_compare: Some(pipe.depth),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: pipe.module,
            entry_point: Some(pipe.fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format: TARGET, blend: pipe.blend, write_mask: pipe.writes })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn make_pipes(
    device: &wgpu::Device,
    frame: &wgpu::BindGroupLayout,
    item: &wgpu::BindGroupLayout,
    bones: &wgpu::BindGroupLayout,
) -> Pipes {
    let module = |label: &str, source: &str| {
        let source = format!("{}\n{source}", include_str!("common.wgsl"));
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        })
    };
    let layout = |second: &wgpu::BindGroupLayout| {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("room"),
            bind_group_layouts: &[Some(frame), Some(second)],
            immediate_size: 0,
        })
    };
    let (with_item, with_bones) = (layout(item), layout(bones));
    let (room, sky, surface, hand) = (
        module("room", include_str!("room.wgsl")),
        module("sky", include_str!("sky.wgsl")),
        module("surface", include_str!("surface.wgsl")),
        module("hand", include_str!("hand.wgsl")),
    );
    let points = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x2, 2 => Snorm8x4, 3 => Unorm8x4,
        4 => Unorm8x4, 5 => Unorm8x4, 6 => Unorm8x4, 7 => Unorm8x4
    ];
    let grid = wgpu::vertex_attr_array![0 => Float32x2];
    let dots = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
    let skin = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Uint8x4, 3 => Unorm8x4];
    fn stride<P>(
        attributes: &[wgpu::VertexAttribute],
        each: wgpu::VertexStepMode,
    ) -> [Option<wgpu::VertexBufferLayout<'_>>; 1] {
        [Some(wgpu::VertexBufferLayout { array_stride: size_of::<P>() as u64, step_mode: each, attributes })]
    }
    let points = stride::<Vertex>(&points, wgpu::VertexStepMode::Vertex);
    let grid = stride::<[f32; 2]>(&grid, wgpu::VertexStepMode::Vertex);
    let dots = stride::<Dot>(&dots, wgpu::VertexStepMode::Instance);
    let skin = stride::<Skin>(&skin, wgpu::VertexStepMode::Vertex);
    let blend = |src_factor, dst_factor| {
        let one = wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
        Some(wgpu::BlendState { color: one, alpha: one })
    };
    let far = wgpu::CompareFunction::LessEqual;
    let whole = Pipe {
        label: "room",
        module: &room,
        vertex: "in_room",
        fragment: "room",
        layout: &with_item,
        buffers: &points,
        blend: None,
        writes: wgpu::ColorWrites::ALL,
        strip: false,
        cull: true,
        depth_write: true,
        depth: wgpu::CompareFunction::Less,
    };
    let clear = Pipe {
        module: &surface,
        vertex: "surface",
        buffers: &grid,
        blend: blend(wgpu::BlendFactor::One, wgpu::BlendFactor::OneMinusSrcAlpha),
        cull: false,
        ..whole
    };
    let hands =
        Pipe { module: &hand, vertex: "follow", fragment: "glass", layout: &with_bones, buffers: &skin, ..clear };
    let outside = Pipe { module: &sky, buffers: &[], cull: false, depth_write: false, depth: far, ..whole };
    let make = |pipe: Pipe<'_>| pipeline(device, &pipe);
    Pipes {
        room: make(whole),
        thing: make(Pipe { label: "controller", vertex: "carried", fragment: "thing", cull: false, ..whole }),
        sky: make(Pipe { label: "sky", vertex: "whole", fragment: "sky", ..outside }),
        stars: make(Pipe {
            label: "stars",
            vertex: "star",
            fragment: "dot_",
            buffers: &dots,
            blend: blend(wgpu::BlendFactor::One, wgpu::BlendFactor::One),
            strip: true,
            ..outside
        }),
        shown: make(Pipe { label: "surface", fragment: "shown", ..clear }),
        hole: make(Pipe {
            label: "hole",
            fragment: "hole",
            blend: blend(wgpu::BlendFactor::Zero, wgpu::BlendFactor::OneMinusSrcAlpha),
            ..clear
        }),
        mark: make(Pipe {
            label: "mark",
            vertex: "mark",
            fragment: "marked",
            buffers: &[],
            strip: true,
            depth_write: false,
            ..clear
        }),
        closed: make(Pipe {
            label: "closing",
            vertex: "closing",
            fragment: "closed",
            buffers: &[],
            depth_write: false,
            depth: wgpu::CompareFunction::Always,
            ..clear
        }),
        hand_depth: make(Pipe { label: "hand's depth", blend: None, writes: wgpu::ColorWrites::empty(), ..hands }),
        hand: make(Pipe { label: "hand", depth_write: false, depth: far, ..hands }),
    }
}

/// A flat grid of places from 0 to 1, for a surface to be bent from.
fn grid(device: &wgpu::Device, wide: u32, tall: u32) -> Solid {
    let points: Vec<[f32; 2]> =
        (0..=tall).flat_map(|y| (0..=wide).map(move |x| [x as f32 / wide as f32, y as f32 / tall as f32])).collect();
    let row = wide + 1;
    let corners: Vec<u32> = (0..tall)
        .flat_map(|y| (0..wide).map(move |x| y * row + x))
        .flat_map(|a| [a, a + row, a + row + 1, a, a + row + 1, a + 1])
        .collect();
    Solid::new(device, "grid", &points, &corners)
}

/// The film's shape as six soft lamps, and how it lies for being mirrored.
struct Thrown {
    patches: [Patch; 6],
    average: Vec3,
    film: Mat4,
    shape: Vec4,
}

fn thrown(glow: &Glow, surfaces: &[Surface], lamp: Option<(Pose, Shape)>) -> Thrown {
    let strength = glow.strength.clamp(0.0, 1.0) * THROWN;
    let average = glow.parts.iter().flatten().sum::<Vec3>() / 6.0 * strength;
    let mut out = Thrown { patches: [Patch::default(); 6], average, film: Mat4::IDENTITY, shape: Vec4::ZERO };
    if average.max_element() <= 0.0 {
        out.average = Vec3::ZERO;
        return out;
    }
    let find = |which: Which| surfaces.iter().find(|surface| surface.which == which && surface.seen > 0.0);
    let found = |which| find(which).map(|from| (from.pose, from.shape, from.seen));
    let from = found(Which::Film).or(lamp.map(|(pose, shape)| (pose, shape, 1.0)));
    let Some((pose, shape, seen)) = from.or_else(|| found(Which::Music)).or_else(|| found(Which::App)) else {
        return out;
    };
    let Shape::Panel { size, radius } = shape else { return out };
    for (k, patch) in out.patches.iter_mut().enumerate() {
        let (row, third) = (k / 3, k % 3);
        let place = |u: f32, v: f32| pose.point(shape.point(u, v));
        let (u, v) = ((third as f32 + 0.5) / 3.0, (row as f32 + 0.5) / 2.0);
        let facing = (place(u + 0.1, v) - place(u - 0.1, v)).cross(place(u, v - 0.1) - place(u, v + 0.1));
        *patch = Patch {
            at: place(u, v).extend(size.x * size.y / 6.0),
            facing: facing.normalize_or(pose.turn * Vec3::Z).extend(0.0),
            colour: (glow.parts[row][third] * strength * seen).extend(0.0),
        };
    }
    // A bent screen is mirrored as the flat one through its middle.
    let deep = if radius.is_finite() { radius * (1.0 - (size.x / 4.0 / radius).cos()) } else { 0.0 };
    out.film = pose.then(&Pose { at: Vec3::Z * deep, ..Pose::IDENTITY }).inverse().matrix();
    out.shape = Vec4::new(size.x / 2.0, size.y / 2.0, 1.0, 0.0);
    out
}

impl Painter {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let uniform = |size: u64| {
            entry(
                0,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(size),
                },
            )
        };
        let sampler = |binding| entry(binding, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering));
        let texture = |binding| {
            entry(
                binding,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            )
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
        };
        let frame_layout = layout("frame", &[uniform(size_of::<Frame>() as u64), sampler(1), texture(2), texture(3)]);
        let item_layout = layout("item", &[uniform(size_of::<Item>() as u64), sampler(1), texture(2)]);
        let bones_layout = layout("bones", &[uniform(BONES)]);
        let pipes = make_pipes(device, &frame_layout, &item_layout, &bones_layout);

        let buffer = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let bones = buffer("bones", BONES * 2);
        let bones_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bones"),
            layout: &bones_layout,
            entries: &[slot(&bones, BONES)],
        });
        let sampler = |address, anisotropy_clamp| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: address,
                address_mode_v: address,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp,
                ..Default::default()
            })
        };
        let sizes = parts::grain();
        let grain = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("grain"),
            size: wgpu::Extent3d { width: parts::GRAIN, height: parts::GRAIN, depth_or_array_layers: 1 },
            mip_level_count: sizes.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, bytes) in sizes.iter().enumerate() {
            let side = parts::GRAIN >> level;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { mip_level: level as u32, ..grain.as_image_copy() },
                bytes,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 4), rows_per_image: Some(side) },
                wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
            );
        }
        let nothing = picture(device, queue, "nothing", (1, 1), wgpu::TextureFormat::Rgba8Unorm, &[0; 4]);
        let controller = things::controller();
        let (skin, corners) = things::hand();
        Self {
            pipes,
            frames: buffer("frames", frame_slot() * 2),
            items: buffer("items", SLOT * ITEMS as u64),
            frame_layout,
            item_layout,
            bones,
            bones_group,
            repeating: sampler(wgpu::AddressMode::Repeat, 4),
            clamping: sampler(wgpu::AddressMode::ClampToEdge, 1),
            grain: grain.create_view(&Default::default()),
            nothing,
            frame_groups: Vec::new(),
            item_groups: Vec::new(),
            rooms: [Place::Empty, Place::Empty, Place::Empty],
            asked: None,
            light: cfg!(target_os = "android"),
            panel: grid(device, BENT, 1),
            sphere: grid(device, ROUND, ROUND / 2),
            controller: Solid::new(device, "controller", &rooms::loose(&controller), &controller.corners),
            hand: Solid::new(device, "hand", &skin, &corners),
            sets: None,
            standing: None,
            tag: None,
            lamp: None,
            buffers: None,
            count: 0,
            staged: Vec::new(),
            steps: Vec::new(),
            cost: Cost::default(),
            shadow: Cost::default(),
        }
    }

    /// Whether the rooms are drawn with about half their triangles, for a phone's chip. They are on Android, unless told
    /// otherwise. A change loads the room again.
    pub fn set_light(&mut self, light: bool) {
        if self.light != light {
            self.light = light;
            self.rooms = [Place::Empty, Place::Empty, Place::Empty];
        }
    }

    /// Starts loading a room, if it isn't there yet. Asked for ahead of a change, the change itself needn't wait.
    pub fn prepare(&mut self, kind: Kind) {
        let light = self.light;
        let place = &mut self.rooms[kind as usize];
        if matches!(place, Place::Empty) {
            *place = Place::Coming(std::thread::spawn(move || rooms::load(kind, light)));
        }
    }

    /// Whether the room of the last [`Painter::draw`] is built, so that the next one shows it. Also when there was none to
    /// build, or it couldn't be: there is nothing more to wait for.
    pub fn is_ready(&self) -> bool {
        self.asked.is_none_or(|kind| match &self.rooms[kind as usize] {
            Place::Empty => false,
            Place::Coming(thread) => thread.is_finished(),
            Place::Here(_) | Place::Failed => true,
        })
    }

    /// The television sets: to hand one to the card, and to say what is around them.
    pub fn sets(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> &mut Sets {
        self.sets.get_or_insert_with(|| Box::new(Sets::new(device, queue, (TARGET, DEPTH, SAMPLES), None)))
    }

    /// Which of them stand in the room from now on, seen from the room's own origin, and the lamp they stand under.
    pub fn stand(&mut self, standing: Option<(Light, Vec<Standing>)>) {
        self.standing = standing;
    }

    /// Stands these too, under the same lamp, whose shadow is widened to reach `over`. Nothing when nothing stands.
    pub fn stand_more(&mut self, more: Vec<Standing>, over: Vec3) {
        if let Some((light, standing)) = &mut self.standing {
            light.reach += light.over.distance(over) / 2.0;
            light.over = light.over.midpoint(over);
            standing.extend(more);
        }
    }

    /// Shows a name in the room from now on, turned to the eyes, before everything that stands there.
    pub fn tag(&mut self, tag: Option<(Vec3, wgpu::TextureView, (u32, u32), f32)>) {
        self.tag = tag;
    }

    /// Has the glow of [`World`] come from this screen, as long as no film's is there.
    pub fn throw(&mut self, lamp: Option<(Pose, Shape)>) {
        self.lamp = lamp;
    }

    /// What one eye of the last frame took.
    pub fn cost(&self) -> Cost {
        self.cost
    }

    /// What the last frame's shadows took, once for both eyes.
    pub fn shadow_cost(&self) -> Cost {
        self.shadow
    }

    /// Whether everything is made for a phone's chip.
    pub fn is_light(&self) -> bool {
        self.light
    }

    /// Hands a room to the card once it is built.
    fn take(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, kind: Kind) {
        let place = &mut self.rooms[kind as usize];
        if !matches!(place, Place::Coming(thread) if thread.is_finished()) {
            return;
        }
        let Place::Coming(thread) = std::mem::replace(place, Place::Failed) else { return };
        let Ok(room) = thread.join() else {
            log::error!("The room {kind:?} couldn't be built");
            return;
        };
        let sky = room.sky.map(|sky| {
            let bytes = bytemuck::cast_slice(&sky.light);
            picture(device, queue, "sky", sky.size, wgpu::TextureFormat::Rgba16Float, bytes)
        });
        let dots: Vec<Dot> = room
            .stars
            .iter()
            .map(|star| Dot { way: star.way, size: star.size, colour: star.colour, moon: f32::from(star.moon) })
            .collect();
        let stars = (!dots.is_empty()).then(|| {
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("stars"),
                contents: bytemuck::cast_slice(&dots),
                usage: wgpu::BufferUsages::VERTEX,
            });
            (buffer, dots.len() as u32)
        });
        let mesh = Solid::new(device, "room", &room.vertices, &room.corners);
        *place = Place::Here(Box::new(Here { mesh, parts: room.parts, sky, stars, shown: 0 }));
    }

    fn here(&self, kind: Option<Kind>) -> Option<&Here> {
        match &self.rooms[kind? as usize] {
            Place::Here(here) => Some(here),
            _ => None,
        }
    }

    /// The bind group for the frame and the light around.
    fn frame_group(&mut self, device: &wgpu::Device, around: Option<&wgpu::TextureView>) -> usize {
        let view = around.unwrap_or(&self.nothing);
        let (layout, frames, repeating, grain) = (&self.frame_layout, &self.frames, &self.repeating, &self.grain);
        keep(&mut self.frame_groups, view, self.count, || {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frame"),
                layout,
                entries: &[
                    slot(frames, size_of::<Frame>() as u64),
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(repeating) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(grain) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(view) },
                ],
            })
        })
    }

    fn item_group(&mut self, device: &wgpu::Device, view: Option<&wgpu::TextureView>) -> usize {
        let view = view.unwrap_or(&self.nothing);
        let (layout, items, clamping) = (&self.item_layout, &self.items, &self.clamping);
        keep(&mut self.item_groups, view, self.count, || {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("item"),
                layout,
                entries: &[
                    slot(items, size_of::<Item>() as u64),
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(clamping) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(view) },
                ],
            })
        })
    }

    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        targets: &Targets<'_>,
        eyes: &[Eye; 2],
        world: &World<'_>,
    ) {
        self.count = self.count.wrapping_add(1);
        self.make_buffers(device, targets.size);
        let kind = match world.behind {
            Behind::Room(kind) => Some(kind),
            Behind::Real | Behind::Dark => None,
        };
        self.asked = kind;
        let mut risen = 1.0;
        if let Some(kind) = kind {
            self.prepare(kind);
            self.take(device, queue, kind);
            if let Place::Here(here) = &mut self.rooms[kind as usize] {
                // A picture to look at is one frame, and has no time for it.
                here.shown = if targets.flat { RISE } else { (here.shown + 1).min(RISE) };
                risen = here.shown as f32 / RISE as f32;
            }
        }
        let seen = world.seen.clamp(0.0, 1.0);
        let shown = seen * risen;

        // Only what still counts is kept: a picture that went away must not stay on the card because of us.
        let now = self.count;
        for groups in [&mut self.frame_groups, &mut self.item_groups] {
            groups.retain(|kept| now.wrapping_sub(kept.last) < KEEP);
        }
        let frame_group = self.frame_group(device, world.around);
        let light = thrown(&world.glow, world.surfaces, self.lamp);
        let head = (eyes[0].pose.at + eyes[1].pose.at) / 2.0;
        let headrest = kind.map_or(Vec3::ZERO, |kind| rooms::plan(kind).headrest);
        let mut lights = [[Vec4::ZERO; 2]; 8];
        for (guest, light) in world.guests.iter().zip(&mut lights) {
            let much = if guest.away { 0.35 } else { 1.0 };
            *light = [guest.seat.point(headrest + Vec3::Y * 0.02).extend(0.0), (guest.colour * much).extend(0.0)];
        }
        let lit = if kind.is_some() { world.guests.len().min(lights.len()) } else { 0 };
        let sights = eyes.map(|eye| eye.fov.projection(RANGE.0, RANGE.1) * eye.pose.inverse().matrix());
        for (k, eye) in eyes.iter().enumerate() {
            let edges = Vec4::new(eye.fov.left.tan(), eye.fov.right.tan(), eye.fov.up.tan(), eye.fov.down.tan());
            let frame = Frame {
                clip: sights[k],
                back: Mat4::from_quat(eye.pose.turn),
                room: world.room,
                film: light.film,
                eye: eye.pose.at.extend((edges.z - edges.w) / targets.size.1.max(1) as f32),
                light: Vec4::new(world.lamps.clamp(0.0, 1.0), shown, flag(world.around.is_some()), lit as f32),
                head: head.extend(world.ahead),
                shape: light.shape,
                average: light.average.extend(0.0),
                edges,
                patches: light.patches,
                guests: lights,
            };
            queue.write_buffer(&self.frames, k as u64 * frame_slot(), bytemuck::bytes_of(&frame));
        }

        // Every small thing, in the order it is drawn, with one item for each eye.
        let mut steps = std::mem::take(&mut self.steps);
        let mut staged = std::mem::take(&mut self.staged);
        steps.clear();
        staged.clear();
        self.shadow = Cost::default();
        let mut put = |step: Step, pair: [Item; 2]| {
            let first = staged.len() / SLOT as usize;
            if first + 2 > ITEMS {
                return;
            }
            for item in pair {
                staged.extend_from_slice(bytemuck::bytes_of(&item));
                staged.resize(staged.len().next_multiple_of(SLOT as usize), 0);
            }
            steps.push((step, first as u32));
        };

        let plain = self.item_group(device, None);
        for hand in world.hands {
            if let Held::Controller { grip, left } = &hand.held {
                let side = Vec3::new(if *left { -1.0 } else { 1.0 }, 1.0, 1.0);
                let a = Vec4::X * (if hand.leads { 1.0 } else { 0.35 } + hand.pressed * 0.6);
                let item = Item { place: grip.matrix() * Mat4::from_scale(side), a, ..Item::default() };
                put(Step::Controller { group: plain }, [item; 2]);
            }
        }
        // What is held is nearest: drawn first, it saves drawing the room behind it.
        if self.here(kind).is_some() && shown > 0.0 {
            put(Step::Room { group: plain }, [Item::default(); 2]);
        }
        let own_sky = self.here(kind).and_then(|here| here.sky.clone());
        if own_sky.is_some() || (world.around.is_some() && world.behind == Behind::Dark) {
            let group = self.item_group(device, own_sky.as_ref());
            put(Step::Sky { group }, [Item { a: Vec4::X * flag(own_sky.is_some()), ..Item::default() }; 2]);
        }

        // After the sky, since there can be glass on them.
        if let (Some(sets), Some((light, standing))) = (&mut self.sets, &self.standing)
            && risen > 0.0
            && kind.map_or(world.behind == Behind::Real, |kind| matches!(self.rooms[kind as usize], Place::Here(_)))
        {
            let back = world.room.inverse();
            let from = [0, 1].map(|k: usize| (sights[k] * world.room, back.transform_point3(eyes[k].pose.at)));
            let lit = Light { whole: light.whole * shown, ..*light };
            let took = sets.prepare(device, queue, encoder, &from, &lit, standing);
            self.shadow = Cost { triangles: took.triangles, draws: took.draws };
            put(Step::Sets { group: plain }, [Item::default(); 2]);
        }

        // Before the film, which so covers them where they would be over it: its lower edge has the subtitles.
        for guest in world.guests {
            let much = if guest.away { 0.35 } else { 1.0 } * seen;
            let colour = guest.colour.extend(much);
            let mut mark = |a: Vec4, b: Vec4, d: Vec4| {
                put(Step::Mark { own: false, group: plain }, [Item { a, b, c: colour, d, ..Item::default() }; 2]);
            };
            let name_at = if kind.is_some() {
                // A slim light along the top of their seat.
                let at = |x: f32| guest.seat.point(headrest + Vec3::X * x);
                mark(at(-0.10).extend(0.13), at(0.10).extend(3.0), Vec4::new(0.0095, 0.0, 0.05, 0.20));
                guest.seat.point(headrest + Vec3::Y * 0.24)
            } else {
                mark((guest.seat.at + Vec3::Y * 0.01).extend(0.50), Vec4::W * 2.0, Vec4::ZERO);
                guest.seat.point(Vec3::Y * rooms::EYES)
            };
            if let Some((view, (wide, tall))) = &guest.name {
                let group = self.item_group(device, Some(view));
                let (wide, tall) = (*wide as f32, (*tall).max(1) as f32);
                // As large to the eye from any seat, so that it can be read.
                let points = tall / plate::NAME_SCALE;
                let high = name_at.distance(head) * (points * plate::NAME_DEGREES).to_radians();
                let item = Item {
                    a: name_at.extend(0.0),
                    b: Vec4::W * 4.0,
                    c: Vec4::splat(if guest.away { 0.5 } else { 1.0 } * seen),
                    d: Vec4::new(high / 2.0 * wide / tall, high / 2.0, 0.0, 0.0),
                    e: Vec4::new(wide, tall, 0.0, 0.0),
                    ..Item::default()
                };
                put(Step::Mark { own: false, group }, [item; 2]);
            }
        }
        // From the back to the front, whichever order they came in. The film stands in the room; the panels are the person's.
        let mut order: Vec<&Surface> = world.surfaces.iter().filter(|surface| surface.seen > 0.002).collect();
        order.sort_by_key(|surface| surface.which);
        for surface in order {
            let hole = !targets.flat && world.layered.contains(&surface.which);
            let group = self.item_group(device, (!hole).then_some(&surface.view));
            let (b, sphere) = match surface.shape {
                Shape::Panel { size, radius } => {
                    let corner = surface.corner.clamp(0.0, (size.min_element() / 2.0).max(0.0));
                    (Vec4::new(size.x, size.y, if radius.is_finite() { radius } else { 0.0 }, corner), false)
                }
                Shape::Sphere { radius, across, up, down } => (Vec4::new(radius, across, up, down), true),
            };
            let item = Item {
                place: surface.pose.matrix(),
                b,
                c: Vec4::new(flag(sphere), surface.seen.min(1.0), flag(surface.opaque), 0.0),
                d: Vec4::new(surface.size.0 as f32, surface.size.1 as f32, 0.0, 0.0),
                ..Item::default()
            };
            let pair = surface.parts.map(|part| Item { a: Vec4::from_array(part), ..item });
            let own = !matches!(surface.which, Which::Film | Which::Music);
            put(Step::Surface { hole, sphere, own, group }, pair);
        }

        // The hands go under the rays, and over everything else.
        let mut hands = 0;
        for hand in world.hands {
            if let Held::Hand { joints } = &hand.held
                && hands < 2
            {
                let mut all = [0.0_f32; 256];
                all[..240].copy_from_slice(things::follow(joints).as_flattened());
                all[240] = hand.pressed.clamp(0.0, 1.0);
                queue.write_buffer(&self.bones, hands * BONES, bytemuck::cast_slice(&all));
                put(Step::Hand { which: hands }, [Item::default(); 2]);
                hands += 1;
            }
        }
        for hand in world.hands {
            let Some(ray) = hand.ray else { continue };
            let pressed = hand.pressed.clamp(0.0, 1.0);
            let leads = if hand.leads { 1.0 } else { 0.35 };
            let white = Vec3::new(0.86, 0.93, 1.0);
            // Pointing at nothing it is a short stub: a long line into the air reads as a thing that is held.
            let end = ray.at + ray.ahead() * hand.far.unwrap_or(0.25).max(0.02);
            let item = Item {
                a: ray.at.extend(0.0011 + 0.0011 * pressed),
                b: end.extend(0.0),
                c: white.extend(leads * (0.55 + 0.45 * pressed)),
                // It fades out to nothing, unless it meets something.
                d: Vec4::X * if hand.far.is_some() { 0.10 } else { 0.0 },
                ..Item::default()
            };
            if hand.held != Held::Nothing {
                put(Step::Mark { own: true, group: plain }, [item; 2]);
            }
            // A look that is about to choose: a light that closes in on the dot.
            if hand.held == Held::Nothing && pressed > 0.0 && pressed < 1.0 && hand.far.is_some() {
                let item = Item {
                    a: end.extend(0.0075 + 0.024 * (1.0 - pressed)),
                    b: Vec4::W,
                    c: white.extend(0.15 + 0.35 * pressed),
                    d: Vec4::Z * 0.010,
                    ..Item::default()
                };
                put(Step::Mark { own: true, group: plain }, [item; 2]);
            }
            if hand.far.is_some() {
                let item = Item {
                    a: end.extend(0.0075 - 0.0018 * pressed),
                    b: Vec4::W,
                    c: white.lerp(Vec3::ONE, pressed).extend(leads * (0.85 + 0.15 * pressed)),
                    d: Vec4::Z * 0.012,
                    ..Item::default()
                };
                put(Step::Mark { own: true, group: plain }, [item; 2]);
            }
        }
        if let Some((at, view, (wide, tall), large)) = self.tag.clone() {
            let group = self.item_group(device, Some(&view));
            let (wide, tall) = (wide as f32, tall.max(1) as f32);
            let high = at.distance(head) * (tall / plate::NAME_SCALE * plate::NAME_DEGREES * large).to_radians();
            let item = Item {
                a: at.extend(0.0),
                b: Vec4::W * 4.0,
                c: Vec4::ONE,
                d: Vec4::new(high / 2.0 * wide / tall, high / 2.0, 0.0, 0.0),
                e: Vec4::new(wide, tall, 0.0, 0.0),
                ..Item::default()
            };
            put(Step::Mark { own: true, group }, [item; 2]);
        }
        if world.vignette > 0.002 {
            put(Step::Closing { group: plain }, [Item { a: Vec4::X * world.vignette.min(1.0), ..Item::default() }; 2]);
        }
        queue.write_buffer(&self.items, 0, &staged);

        let clear = if world.behind == Behind::Real && !targets.flat {
            // Black over the cameras' picture; what the runtime shows itself takes it away again.
            wgpu::Color { a: f64::from(1.0 - world.real.clamp(0.0, 1.0)), ..wgpu::Color::TRANSPARENT }
        } else {
            wgpu::Color::BLACK
        };
        if let Some(buffers) = &self.buffers {
            let mut cost = Cost::default();
            for (k, target) in targets.eyes.into_iter().enumerate() {
                cost = Cost::default();
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("eye"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &buffers.colour,
                        depth_slice: None,
                        resolve_target: Some(target),
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Discard },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &buffers.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                let frame = &self.frame_groups[frame_group].group;
                pass.set_bind_group(0, frame, &[(k as u64 * frame_slot()) as u32]);
                self.draw_eye(&mut pass, (k, frame), sights[k] * world.room, targets.size, &steps, &mut cost);
            }
            self.cost = cost;
        }
        self.steps = steps;
        self.staged = staged;
    }

    fn draw_eye(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        (eye, frame): (usize, &wgpu::BindGroup),
        sight: Mat4,
        size: (u32, u32),
        steps: &[(Step, u32)],
        cost: &mut Cost,
    ) {
        let simple = |pass: &mut wgpu::RenderPass<'_>, points: u32, many: u32, cost: &mut Cost| {
            pass.draw(0..points, 0..many);
            cost.triangles += (points - 2) * many;
            cost.draws += 1;
        };
        let here = self.here(self.asked);
        let mut before = None;
        for &(step, first) in steps {
            // What the person holds, and the panels that are theirs, have the nearest tenth of the depth to themselves. So no
            // seat or wall ever covers them, wherever they are carried, and among themselves they still know which is nearer.
            let own = step.is_own();
            if before != Some(own) {
                let (near, far) = if own { (0.0, 0.1) } else { (0.1, 1.0) };
                pass.set_viewport(0.0, 0.0, size.0 as f32, size.1 as f32, near, far);
                before = Some(own);
            }
            if let Step::Hand { which } = step {
                // Twice: how near it is, and then its colour, so that a finger behind a finger doesn't show through.
                pass.set_bind_group(1, &self.bones_group, &[(which * BONES) as u32]);
                for pipe in [&self.pipes.hand_depth, &self.pipes.hand] {
                    pass.set_pipeline(pipe);
                    self.hand.draw(pass, cost);
                }
                continue;
            }
            pass.set_bind_group(1, &self.item_groups[step.group()].group, &[(first + eye as u32) * SLOT as u32]);
            match step {
                Step::Hand { .. } => {}
                Step::Controller { .. } => {
                    pass.set_pipeline(&self.pipes.thing);
                    self.controller.draw(pass, cost);
                }
                Step::Room { .. } => {
                    if let Some(here) = here {
                        pass.set_pipeline(&self.pipes.room);
                        here.draw(pass, &sight, cost);
                    }
                }
                Step::Sky { .. } => {
                    pass.set_pipeline(&self.pipes.sky);
                    simple(pass, 3, 1, cost);
                    if let Some((stars, many)) = here.and_then(|here| here.stars.as_ref()) {
                        pass.set_pipeline(&self.pipes.stars);
                        pass.set_vertex_buffer(0, stars.slice(..));
                        simple(pass, 4, *many, cost);
                    }
                }
                Step::Sets { .. } => {
                    if let Some(sets) = &self.sets {
                        let took = sets.draw(pass, eye);
                        cost.triangles += took.triangles;
                        cost.draws += took.draws;
                        pass.set_bind_group(0, frame, &[(eye as u64 * frame_slot()) as u32]);
                    }
                }
                Step::Surface { hole, sphere, .. } => {
                    pass.set_pipeline(if hole { &self.pipes.hole } else { &self.pipes.shown });
                    if sphere { &self.sphere } else { &self.panel }.draw(pass, cost);
                }
                Step::Mark { .. } => {
                    pass.set_pipeline(&self.pipes.mark);
                    simple(pass, 4, 1, cost);
                }
                Step::Closing { .. } => {
                    pass.set_pipeline(&self.pipes.closed);
                    simple(pass, 3, 1, cost);
                }
            }
        }
    }

    fn make_buffers(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.buffers.as_ref().is_some_and(|buffers| buffers.size == size) {
            return;
        }
        // They live only while a pass runs: on a phone's chip in its own small memory, and never in the headset's.
        let make = |label, format| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: SAMPLES,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        };
        self.buffers = Some(Buffers { size, colour: make("samples", TARGET), depth: make("depth", DEPTH) });
    }
}

fn flag(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

fn frame_slot() -> u64 {
    (size_of::<Frame>() as u64).next_multiple_of(SLOT)
}

fn slot(buffer: &wgpu::Buffer, size: u64) -> wgpu::BindGroupEntry<'_> {
    let size = wgpu::BufferSize::new(size);
    let resource = wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer, offset: 0, size });
    wgpu::BindGroupEntry { binding: 0, resource }
}

fn keep(groups: &mut Vec<Kept>, view: &wgpu::TextureView, now: u32, make: impl FnOnce() -> wgpu::BindGroup) -> usize {
    if let Some(k) = groups.iter().position(|kept| kept.view == *view) {
        groups[k].last = now;
        return k;
    }
    groups.push(Kept { view: view.clone(), group: make(), last: now });
    groups.len() - 1
}

fn picture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    bytes: &[u8],
) -> wgpu::TextureView {
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        bytes,
    );
    texture.create_view(&Default::default())
}
