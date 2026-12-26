//! Draws the sets, into a pass that is already there: one draw for all that is solid, one for the picture, and one for the
//! shade on the floor. Knows nothing of rooms but the light in them.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};
use wgpu::util::DeviceExt;

use super::probe::{LEVELS, Probe};
use super::{Level, PARTS, SHADE, SKINS, Set, Skin, Tube, Vertex, letters, skin};

const SLOT: u64 = 256;
const SHADOW: u32 = 1536;
/// How many things can stand in one frame: every set with its remote.
pub const MOST: usize = 12;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Frame {
    clip: Mat4,
    lamp: Mat4,
    eye: Vec4,
    lamp_at: Vec4,
    lamp_colour: Vec4,
    probe: Vec4,
    least: Vec4,
    most: Vec4,
    soft: [Vec4; 9],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Item {
    place: Mat4,
    shine: Vec4,
    screen_at: Vec4,
    screen_half: Vec4,
    screen: Vec4,
    channel: Vec4,
    more: Vec4,
    shade: Vec4,
    dip: Vec4,
    dip_by: Vec4,
    parts: [Mat4; PARTS],
    skins: [Skin; SKINS],
}

/// What a set is standing in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// The lamp whose shadow is seen: where it is, and how light it makes something white one metre away.
    pub lamp: Vec3,
    pub colour: Vec3,
    /// How wide it is.
    pub size: f32,
    /// How dark its shadow makes a floor that isn't drawn here.
    pub dark: f32,
    /// Where its shadow is looked for: the middle, and how far around it.
    pub over: Vec3,
    pub reach: f32,
    /// How much of the light around there is, and of the whole picture (1: as it is).
    pub around: f32,
    pub whole: f32,
    /// The seconds that go by, for what moves by itself: the grain of static.
    pub time: f32,
}

/// A set, or its remote, as it is in one frame.
#[derive(Clone, Debug)]
pub struct Standing {
    /// Which set, as [`Sets::put`] said.
    pub set: usize,
    pub place: Mat4,
    /// The remote instead of the set.
    pub remote: bool,
    /// How coarse: 0 is the finest, for who stands before it.
    pub level: usize,
    /// How each part is moved, in the order of [`super::parts`]; those that aren't here are where they were made.
    pub moved: Vec<Mat4>,
    pub picture: Option<wgpu::TextureView>,
    /// Its picture's average light.
    pub shine: Vec3,
    /// How far it has come on, from 0 to 1.
    pub on: f32,
    /// How much of its light is the picture, and how much is static.
    pub film: f32,
    pub snow: f32,
    /// How strong the soft band of interference is that rolls up the picture.
    pub bars: f32,
    /// How high the picture is, from 0 to 1 (all of it), and how much of the dot in its middle is left, as when a tube is
    /// switched off.
    pub open: f32,
    pub dot: f32,
    /// How much of the colour is taken out: 1 is all.
    pub grey: f32,
    /// How much brighter and how much harder its picture is than usual: 0 is usual, -1 none at all.
    pub levels: Vec2,
    /// The channel it was switched to, with what comes after its point, and how much of the number is still seen: for a
    /// moment only.
    pub channel: Option<((u32, Option<u32>), f32)>,
    /// How dark the floor is under it: 0 where there is none.
    pub shade: f32,
    /// One key of a part that has many, pressed down.
    pub dip: Option<Dip>,
}

/// A key that is pressed down while the others of its part stay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dip {
    pub part: usize,
    /// Its middle, and half of what belongs to it each way.
    pub at: Vec2,
    pub half: Vec2,
    /// How far it goes in.
    pub by: f32,
}

/// What one eye took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    pub triangles: u32,
    pub draws: u32,
}

struct Here {
    points: wgpu::Buffer,
    corners: wgpu::Buffer,
    levels: Vec<Level>,
    skins: [Skin; SKINS],
    sheets: [wgpu::TextureView; 2],
    shade: wgpu::TextureView,
    reach: Vec2,
    tube: Tube,
    /// The picture's middle and half its size.
    screen: (Vec3, Vec2),
    /// How much memory it takes on the card.
    bytes: usize,
}

struct Pipes {
    solid: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    clear: wgpu::RenderPipeline,
    floor: wgpu::RenderPipeline,
    thrown: wgpu::RenderPipeline,
}

struct Around {
    group: wgpu::BindGroup,
    soft: [Vec4; 9],
    at: Vec3,
    walls: (Vec3, Vec3),
}

pub struct Sets {
    pipes: Pipes,
    frame_layout: wgpu::BindGroupLayout,
    item_layout: wgpu::BindGroupLayout,
    frames: wgpu::Buffer,
    items: wgpu::Buffer,
    shadow: wgpu::TextureView,
    lamp_group: wgpu::BindGroup,
    shadow_with: wgpu::Sampler,
    around_with: wgpu::Sampler,
    again: wgpu::Sampler,
    once: wgpu::Sampler,
    numbers: wgpu::TextureView,
    nothing: wgpu::TextureView,
    here: Vec<Here>,
    around: Option<Around>,
    groups: Vec<wgpu::BindGroup>,
    shown: Vec<Standing>,
    /// How often every set was let go of, so that whoever keeps a number of one knows when it is gone.
    generation: u32,
}

fn frame_slot() -> u64 {
    (size_of::<Frame>() as u64).next_multiple_of(SLOT)
}

fn item_slot() -> u64 {
    (size_of::<Item>() as u64).next_multiple_of(SLOT)
}

fn texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    format: wgpu::TextureFormat,
    size: wgpu::Extent3d,
    layers: &[Vec<&[u8]>],
    array: bool,
) -> wgpu::TextureView {
    let bytes: Vec<u8> = layers.iter().flatten().flat_map(|level| level.iter().copied()).collect();
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: layers[0].len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &bytes,
        )
        .create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(if array { wgpu::TextureViewDimension::D2Array } else { wgpu::TextureViewDimension::D2 }),
            ..Default::default()
        })
}

fn flat(wide: usize, tall: usize, deep: usize) -> wgpu::Extent3d {
    wgpu::Extent3d { width: wide as u32, height: tall as u32, depth_or_array_layers: deep as u32 }
}

/// The ten numbers beside each other, as how near their lines are.
fn numbers(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let (wide, tall) = (48, 80);
    let words: Vec<_> = (0..10).map(|k| letters::word(&k.to_string(), 0.0)).collect();
    let bytes: Vec<u8> = (0..wide * 10 * tall)
        .map(|k| {
            let (x, y) = (k % (wide * 10), k / (wide * 10));
            let (lines, long) = &words[x / wide];
            // The number is two thirds of its cell's height, so that its glow ends inside it.
            let scale = 1.5 / tall as f32;
            let p = Vec2::new(
                ((x % wide) as f32 + 0.5 - wide as f32 / 2.0) * scale + long / 2.0,
                0.5 - (y as f32 + 0.5 - tall as f32 / 2.0) * scale,
            );
            let far = lines
                .iter()
                .flat_map(|line| line.windows(2))
                .map(|two| {
                    let way = two[1] - two[0];
                    p.distance(two[0] + way * ((p - two[0]).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0))
                })
                .fold(1.0, f32::min);
            ((0.5 + (0.085 - far) * 4.0).clamp(0.0, 1.0) * 255.0) as u8
        })
        .collect();
    texture(
        device,
        queue,
        "numbers",
        wgpu::TextureFormat::R8Unorm,
        flat(wide * 10, tall, 1),
        &[vec![&bytes[..]]],
        false,
    )
}

impl Sets {
    /// For a pass with these formats and this many samples. `source`: the shader's words, or the program's own.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (colour, depth, samples): (wgpu::TextureFormat, wgpu::TextureFormat, u32),
        source: Option<&str>,
    ) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let uniform = |size: usize| {
            entry(
                0,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(size as u64),
                },
            )
        };
        let picture = |binding, view_dimension, depth| {
            let sample_type = if depth {
                wgpu::TextureSampleType::Depth
            } else {
                wgpu::TextureSampleType::Float { filterable: true }
            };
            entry(binding, wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false })
        };
        let (one, many) = (wgpu::TextureViewDimension::D2, wgpu::TextureViewDimension::D2Array);
        let sampler = |binding| entry(binding, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering));
        let compared = entry(4, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison));
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
        };
        let frame_layout = layout(
            "sets' frame",
            &[uniform(size_of::<Frame>()), picture(1, one, false), sampler(2), picture(3, one, true), compared],
        );
        let lamp_layout = layout("sets' lamp", &[uniform(size_of::<Frame>())]);
        let item_layout = layout(
            "set",
            &[
                uniform(size_of::<Item>()),
                picture(1, many, false),
                picture(2, many, false),
                sampler(3),
                picture(4, one, false),
                sampler(5),
                picture(6, one, false),
                picture(7, one, false),
            ],
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sets"),
            source: wgpu::ShaderSource::Wgsl(source.unwrap_or(include_str!("../render/set.wgsl")).into()),
        });
        let points = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x2, 2 => Snorm16x2, 3 => Snorm8x4, 4 => Uint8x4
        ];
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &points,
        })];
        let pipe = |label: &str, vertex: &str, fragment: Option<&str>, blend: Option<wgpu::BlendState>| {
            let first = if fragment.is_some() { &frame_layout } else { &lamp_layout };
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(first), Some(&item_layout)],
                immediate_size: 0,
            });
            let floor = vertex == "floor_";
            // Alpha too: over the real room, what is drawn hides it, and the shade on its floor darkens it.
            let targets = [Some(wgpu::ColorTargetState { format: colour, blend, write_mask: wgpu::ColorWrites::ALL })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: if floor { &[] } else { &buffers },
                },
                primitive: wgpu::PrimitiveState {
                    topology: if floor {
                        wgpu::PrimitiveTopology::TriangleStrip
                    } else {
                        wgpu::PrimitiveTopology::TriangleList
                    },
                    cull_mode: (fragment.is_some() && !floor).then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: if fragment.is_some() { depth } else { wgpu::TextureFormat::Depth32Float },
                    depth_write_enabled: Some(blend.is_none()),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: if fragment.is_some() { samples } else { 1 },
                    ..Default::default()
                },
                fragment: fragment.map(|fragment| wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let blend = |src_factor, dst_factor| {
            let one = wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
            Some(wgpu::BlendState { color: one, alpha: one })
        };
        let over = wgpu::BlendFactor::OneMinusSrcAlpha;
        let pipes = Pipes {
            solid: pipe("set", "standing", Some("solid"), None),
            glass: pipe("set's glass", "standing", Some("glass"), None),
            clear: pipe("set, clear", "standing", Some("clear"), blend(wgpu::BlendFactor::One, over)),
            floor: pipe("set's shade", "floor_", Some("shaded"), blend(wgpu::BlendFactor::One, over)),
            thrown: pipe("set's shadow", "thrown", None, None),
        };
        let buffer = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let frames = buffer("sets' frames", frame_slot() * 2);
        let lamp_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sets' lamp"),
            layout: &lamp_layout,
            entries: &[slot(&frames, size_of::<Frame>())],
        });
        let sampler = |label, u, v, compare: Option<wgpu::CompareFunction>, anisotropy_clamp| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                address_mode_u: u,
                address_mode_v: v,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                compare,
                anisotropy_clamp,
                ..Default::default()
            })
        };
        let (repeat, clamp) = (wgpu::AddressMode::Repeat, wgpu::AddressMode::ClampToEdge);
        let shadow = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sets' shadow"),
            size: flat(SHADOW as usize, SHADOW as usize, 1),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let rgba = wgpu::TextureFormat::Rgba8Unorm;
        Self {
            pipes,
            frames,
            items: buffer("sets", item_slot() * MOST as u64),
            lamp_group,
            shadow: shadow.create_view(&Default::default()),
            shadow_with: sampler("shadow", clamp, clamp, Some(wgpu::CompareFunction::LessEqual), 1),
            around_with: sampler("around", repeat, clamp, None, 1),
            again: sampler("skins", repeat, repeat, None, 8),
            once: sampler("picture", clamp, clamp, None, 1),
            numbers: numbers(device, queue),
            nothing: texture(device, queue, "nothing", rgba, flat(1, 1, 1), &[vec![&[0, 0, 0, 255]]], false),
            frame_layout,
            item_layout,
            here: Vec::new(),
            around: None,
            groups: Vec::new(),
            shown: Vec::new(),
            generation: 0,
        }
    }

    /// Hands a set to the card, and says which it is from now on. `light`: for a headset's own chip, its relief half as fine.
    pub fn put(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, set: &Set, light: bool) -> usize {
        let less = [0, usize::from(light)];
        let buffer = |label, contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
        };
        let sheet = |which: usize, format| {
            let layers: Vec<Vec<&[u8]>> = set
                .sheets
                .iter()
                .map(|sheet| sheet[which][less[which]..].iter().map(Vec::as_slice).collect())
                .collect();
            let side = skin::SIDE >> less[which];
            texture(device, queue, "skins", format, flat(side, side, layers.len()), &layers, true)
        };
        let mut skins = [Skin::zeroed(); SKINS];
        for (to, from) in skins.iter_mut().zip(&set.skins) {
            *to = *from;
        }
        let glass = set.levels[0].screen;
        let mut box_ = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        if glass.0 == glass.1 {
            box_ = (Vec3::ZERO, Vec3::ONE);
        }
        for &k in &set.corners[glass.0 as usize..glass.1 as usize] {
            let at = Vec3::from_array(set.vertices[k as usize].at);
            box_ = (box_.0.min(at), box_.1.max(at));
        }
        let half = (box_.1 - box_.0) / 2.0;
        let pictures: usize =
            set.sheets.iter().flat_map(|two| (0..2).flat_map(|k| &two[k][less[k]..])).map(Vec::len).sum();
        let here = Here {
            points: buffer("set", bytemuck::cast_slice(&set.vertices), wgpu::BufferUsages::VERTEX),
            corners: buffer("set", bytemuck::cast_slice(&set.corners), wgpu::BufferUsages::INDEX),
            levels: set.levels.clone(),
            skins,
            sheets: [sheet(0, wgpu::TextureFormat::Rgba8UnormSrgb), sheet(1, wgpu::TextureFormat::Rgba8Unorm)],
            shade: texture(
                device,
                queue,
                "shade",
                wgpu::TextureFormat::R8Unorm,
                flat(SHADE, SHADE, 1),
                &[vec![&set.shade[..]]],
                false,
            ),
            reach: set.reach,
            tube: set.tube,
            screen: ((box_.0 + box_.1) / 2.0, Vec2::new(half.x, half.y)),
            bytes: pictures + set.vertices.len() * size_of::<Vertex>() + set.corners.len() * 4,
        };
        self.here.push(here);
        self.here.len() - 1
    }

    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// How many sets the card has, which is the number the next one gets.
    pub fn count(&self) -> usize {
        self.here.len()
    }

    /// Lets go of every set from `from` on.
    pub fn truncate(&mut self, from: usize) {
        self.here.truncate(from);
        (self.shown, self.groups) = (Vec::new(), Vec::new());
    }

    /// Lets go of every set.
    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        (self.here, self.shown, self.groups) = (Vec::new(), Vec::new(), Vec::new());
    }

    /// How much of the card's memory a set takes.
    pub fn bytes(&self, set: usize) -> usize {
        self.here[set].bytes
    }

    /// What is around from now on.
    pub fn surround(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, probe: &Probe) {
        let levels: Vec<&[u8]> = probe.levels.iter().map(|level| bytemuck::cast_slice(level)).collect();
        debug_assert!(levels.len() == LEVELS);
        let format = wgpu::TextureFormat::Rgba16Float;
        let view = texture(device, queue, "around", format, flat(probe.size.0, probe.size.1, 1), &[levels], false);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sets' frame"),
            layout: &self.frame_layout,
            entries: &[
                slot(&self.frames, size_of::<Frame>()),
                shows(1, &view),
                samples(2, &self.around_with),
                shows(3, &self.shadow),
                samples(4, &self.shadow_with),
            ],
        });
        self.around = Some(Around { group, soft: probe.soft, at: probe.at, walls: (probe.least, probe.most) });
    }

    /// Before the eyes' passes: writes what they need, and draws the lamp's shadows.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        eyes: &[(Mat4, Vec3); 2],
        light: &Light,
        shown: &[Standing],
    ) -> Cost {
        self.shown.clear();
        self.groups.clear();
        let mut cost = Cost::default();
        let Some(around) = &self.around else { return cost };
        let far = light.lamp.distance(light.over);
        let up = if (light.over - light.lamp).normalize_or(Vec3::Y).y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
        let open = 2.0 * (light.reach / far).min(0.95).asin();
        let near = (far - light.reach).max(0.05);
        let lamp = {
            let last = far + light.reach * 3.0;
            let depth = last / (last - near);
            let wide = 1.0 / (open / 2.0).tan();
            let see = Mat4::from_cols(
                Vec4::X * wide,
                Vec4::Y * wide,
                Vec4::new(0.0, 0.0, -depth, -1.0),
                Vec4::new(0.0, 0.0, -depth * near, 0.0),
            );
            see * glam::camera::rh::view::look_at_mat4(light.lamp, light.over, up)
        };
        for (k, (clip, eye)) in eyes.iter().enumerate() {
            let frame = Frame {
                clip: *clip,
                lamp,
                eye: eye.extend(light.whole),
                lamp_at: light.lamp.extend(1.0),
                // How wide the lamp's edge is on what is some 12 cm behind another thing.
                lamp_colour: light.colour.extend(light.size * 0.12 / far / (2.0 * light.reach)),
                probe: around.at.extend(light.around),
                least: around.walls.0.extend(light.time),
                most: around.walls.1.extend(0.0),
                soft: around.soft,
            };
            queue.write_buffer(&self.frames, k as u64 * frame_slot(), bytemuck::bytes_of(&frame));
        }
        for one in shown.iter().take(MOST) {
            let Some(here) = self.here.get(one.set) else { continue };
            let mut parts = [Mat4::IDENTITY; PARTS];
            for (to, from) in parts.iter_mut().zip(&one.moved) {
                *to = *from;
            }
            // Without a picture there is static, or the dark.
            let film = if one.picture.is_some() { one.film } else { 0.0 };
            let open = if one.dot > 0.0 { -one.dot } else { one.open };
            let on = one.on;
            let tube = here.tube;
            let item = Item {
                place: one.place,
                shine: one.shine.extend(on),
                screen_at: here.screen.0.extend(open),
                screen_half: here.screen.1.extend(film).extend(one.snow),
                screen: Vec4::new(on, tube.grey.max(one.grey), tube.lines, tube.deep),
                channel: one.channel.map_or(Vec4::ZERO, |((whole, part), seen)| {
                    Vec4::new(whole as f32, seen, tube.green, part.map_or(0.0, |part| part as f32 + 1.0))
                }),
                more: Vec4::new(one.bars, f32::from(u8::from(one.remote)), one.levels.x, one.levels.y),
                shade: here.reach.extend(one.shade).extend(one.shade * light.dark),
                dip: one.dip.map_or(Vec4::ZERO, |dip| Vec4::new(dip.at.x, dip.at.y, dip.half.x, dip.half.y)),
                dip_by: one.dip.map_or(Vec4::ZERO, |dip| Vec4::new(dip.by, dip.part as f32, 0.0, 0.0)),
                parts,
                skins: here.skins,
            };
            queue.write_buffer(&self.items, self.shown.len() as u64 * item_slot(), bytemuck::bytes_of(&item));
            self.groups.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("set"),
                layout: &self.item_layout,
                entries: &[
                    slot(&self.items, size_of::<Item>()),
                    shows(1, &here.sheets[0]),
                    shows(2, &here.sheets[1]),
                    samples(3, &self.again),
                    shows(4, one.picture.as_ref().unwrap_or(&self.nothing)),
                    samples(5, &self.once),
                    shows(6, &here.shade),
                    shows(7, &self.numbers),
                ],
            }));
            self.shown.push(one.clone());
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sets' shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.shadow,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.lamp_group, &[0]);
        pass.set_pipeline(&self.pipes.thrown);
        self.each(&mut pass, |here, level, pass| {
            let level = &here.levels[level];
            pass.draw_indexed(level.solid.0..level.screen.1, 0, 0..1);
            cost.triangles += (level.screen.1 - level.solid.0) / 3;
            cost.draws += 1;
        });
        cost
    }

    fn each(&self, pass: &mut wgpu::RenderPass<'_>, mut draw: impl FnMut(&Here, usize, &mut wgpu::RenderPass<'_>)) {
        for (k, (one, group)) in self.shown.iter().zip(&self.groups).enumerate() {
            let Some(here) = self.here.get(one.set) else { continue };
            pass.set_bind_group(1, group, &[(k as u64 * item_slot()) as u32]);
            pass.set_vertex_buffer(0, here.points.slice(..));
            pass.set_index_buffer(here.corners.slice(..), wgpu::IndexFormat::Uint32);
            let last = here.levels.len() - 1;
            draw(here, if one.remote { last } else { one.level.min(last - 1) }, pass);
        }
    }

    /// In an eye's pass, after what they stand on.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, eye: usize) -> Cost {
        let mut cost = Cost::default();
        let Some(around) = &self.around else { return cost };
        if self.shown.is_empty() {
            return cost;
        }
        pass.set_bind_group(0, &around.group, &[(eye as u64 * frame_slot()) as u32]);
        for (k, one) in self.shown.iter().enumerate() {
            if one.shade > 0.0 {
                pass.set_pipeline(&self.pipes.floor);
                pass.set_bind_group(1, &self.groups[k], &[(k as u64 * item_slot()) as u32]);
                pass.draw(0..4, 0..1);
                cost.triangles += 2;
                cost.draws += 1;
            }
        }
        for (pipe, which) in [(&self.pipes.solid, 0), (&self.pipes.glass, 1), (&self.pipes.clear, 2)] {
            pass.set_pipeline(pipe);
            self.each(pass, |here, level, pass| {
                let level = &here.levels[level];
                let (from, to) = [level.solid, level.screen, level.clear][which];
                if to > from {
                    pass.draw_indexed(from..to, 0, 0..1);
                    cost.triangles += (to - from) / 3;
                    cost.draws += 1;
                }
            });
        }
        cost
    }
}

fn slot(buffer: &wgpu::Buffer, size: usize) -> wgpu::BindGroupEntry<'_> {
    let size = wgpu::BufferSize::new(size as u64);
    let resource = wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer, offset: 0, size });
    wgpu::BindGroupEntry { binding: 0, resource }
}

fn shows(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
}

fn samples(binding: u32, sampler: &wgpu::Sampler) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(sampler) }
}
