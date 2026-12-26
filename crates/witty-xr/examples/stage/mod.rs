//! A corner of a plain room with a large window, for looking at the television sets as in a photograph.

use std::f32::consts::PI;
use std::path::Path;

use glam::{Affine2, Affine3A, Mat4, Vec2, Vec3, Vec4};
use wgpu::util::DeviceExt;

use crate::sets::draw::{Light, Sets, Standing};
use crate::sets::form::{Form, Lay, at};
use crate::sets::probe::Probe;
use crate::sets::skin::{self, Canvas, Texel, Wood, smooth};
use crate::sets::{Era, Set, Skin, Tube};

pub const COLOUR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The room: from corner to corner, with the wall behind the set at its least z.
const LEAST: Vec3 = Vec3::new(-2.3, 0.0, -0.95);
const MOST: Vec3 = Vec3::new(2.7, 2.6, 3.6);
const LAMP: Vec3 = Vec3::new(-2.05, 1.95, 1.75);

/// What is seen from a place in the room, but for the set itself.
fn seen(from: Vec3, way: Vec3) -> Vec3 {
    let over = way.recip();
    let far = ((MOST - from) * over).max((LEAST - from) * over);
    let t = far.min_element();
    let p = from + way * t;
    let in_box = |u: f32, v: f32, a: (f32, f32), b: (f32, f32)| u > a.0 && u < b.0 && v > a.1 && v < b.1;
    let paint = Vec3::new(0.50, 0.46, 0.40);
    // Light falls off from the window.
    let near = 1.0 / (0.7 + 0.32 * p.distance(LAMP - Vec3::Y * 0.3).powi(2));
    let glow = Vec3::new(1.0, 0.97, 0.92) * (0.10 + 1.45 * near);
    if t == far.y {
        if way.y < 0.0 {
            return Vec3::new(0.20, 0.115, 0.060) * glow * 0.9;
        }
        return Vec3::new(0.62, 0.60, 0.56) * glow * 0.75;
    }
    if t == far.x && way.x < 0.0 {
        // The window: two wings of three panes, with sky, a line of trees, and thin curtains beside them.
        let (u, v) = (p.z, p.y);
        if in_box(u, v, (0.55, 0.75), (2.75, 2.35)) {
            let bar = |x: f32, at: f32, half: f32| (x - at).abs() < half;
            if bar(u, 1.65, 0.045)
                || bar(v, 1.85, 0.022)
                || bar(u, 0.57, 0.04)
                || bar(u, 2.73, 0.04)
                || bar(v, 0.78, 0.04)
                || bar(v, 2.32, 0.04)
            {
                return Vec3::splat(0.75);
            }
            let trees = 1.18
                + 0.10 * skin::hills(Vec2::new(u * 5.0, 1.0), (999, 999), 4)
                + 0.05 * skin::hills(Vec2::new(u * 17.0, 1.0), (999, 999), 5);
            let sky = Vec3::new(5.2, 6.4, 8.2).lerp(Vec3::new(9.0, 9.2, 9.0), smooth(2.2, 1.1, v));
            return sky.lerp(Vec3::new(0.9, 1.15, 0.7), smooth(trees + 0.02, trees - 0.02, v));
        }
        if in_box(u, v, (0.10, 0.25), (3.20, 2.45)) {
            let fold = 0.5 + 0.5 * (u * 74.0).sin();
            return Vec3::new(1.5, 1.42, 1.28) * (0.55 + 0.75 * fold);
        }
        return paint * 0.45;
    }
    if t == far.x {
        // A door that stands open to a darker hall, and a picture.
        if in_box(p.z, p.y, (0.9, 0.0), (1.75, 2.05)) {
            return Vec3::new(0.05, 0.043, 0.038);
        }
        if in_box(p.z, p.y, (0.84, 0.0), (1.81, 2.11)) {
            return Vec3::splat(0.68) * glow;
        }
        return paint * glow;
    }
    if way.z > 0.0 {
        // Behind who looks: a sofa, a lamp that is on, a shelf.
        if in_box(p.x, p.y, (-1.1, 0.0), (1.1, 0.80)) {
            return Vec3::new(0.055, 0.085, 0.080) * glow * (1.0 + 0.4 * smooth(0.42, 0.50, p.y));
        }
        if (p - Vec3::new(1.65, 1.38, MOST.z)).length() < 0.19 {
            return Vec3::new(9.5, 6.4, 3.4);
        }
        if (p.x - 1.65).abs() < 0.012 && p.y < 1.4 {
            return Vec3::new(0.05, 0.04, 0.03);
        }
        if in_box(p.x, p.y, (-2.0, 0.9), (-1.35, 2.0)) {
            let shelf = (p.y * 3.6).fract();
            let book = skin::chance((p.x * 34.0) as i32, (p.y * 3.6) as i32, 8);
            let ink = Vec3::new(0.10 + 0.25 * book, 0.09 + 0.12 * (1.0 - book), 0.06 + 0.1 * (book * 7.0).fract());
            return if shelf < 0.09 || shelf > 0.70 + 0.2 * book { Vec3::splat(0.03) } else { ink * glow };
        }
    }
    paint * glow
}

/// The floor and the wall, made as the sets are.
fn corner() -> Set {
    let oak = Wood {
        light: Vec3::new(0.36, 0.215, 0.110),
        dark: Vec3::new(0.150, 0.075, 0.034),
        rings: 150.0,
        pores: 0.45,
        drawn: 0.50,
        seed: 77,
    };
    let wall = Canvas::paint(Vec2::splat(0.5), |uv| {
        let roll = skin::layers(uv, (150, 150), 2, 60);
        let cloud = skin::layers(uv, (3, 3), 4, 66);
        Texel {
            colour: Vec3::splat(0.97 + 0.03 * cloud),
            rough: 0.6 + 0.2 * cloud,
            high: 0.000_10 * roll,
            ..Texel::default()
        }
    });
    let leaf = [1.0 / skin::LEAF.x, 1.0 / skin::LEAF.y];
    let skins = vec![
        Skin {
            often: leaf,
            matched: 1.0,
            coat: 0.55,
            coat_rough: 0.22,
            relief: 1.0,
            worn: 0.2,
            ..Skin::new(1, [1.0; 3], [0.35, 0.8])
        },
        Skin { often: [2.0; 2], ..Skin::new(2, [0.52, 0.475, 0.41], [0.75, 0.95]) },
        Skin { coat: 0.3, coat_rough: 0.25, ..Skin::new(3, [0.72, 0.69, 0.63], [0.35, 0.6]) },
    ];
    let mut form = Form::new(1.0);
    let wide = 0.118;
    for row in 0..36 {
        let z = LEAST.z + wide * (row as f32 + 0.5);
        let mut x = LEAST.x - 2.0 - 1.3 * skin::chance(row, 1, 5);
        let mut k = 0;
        while x < MOST.x + 1.5 {
            let long = 1.0 + 1.1 * skin::chance(row, k, 6);
            let shift = Vec3::new(skin::chance(row, k, 7), 0.0, skin::chance(row, k, 8)) * 9.0;
            let start = form.threes.len();
            let middle = at(x + long / 2.0, -0.0101, z) * Affine3A::from_rotation_x(-PI / 2.0);
            form.skin(0, Lay::Grain(0));
            form.at(middle, |form| form.slab_cut(Vec3::new(long - 0.0010, wide - 0.0010, 0.02), 0.001, 0.0016, 0.25));
            for three in &mut form.threes[start..] {
                for corner in &mut three.corners {
                    corner.uv += Vec2::new(shift.x, shift.z);
                }
            }
            x += long;
            k += 1;
        }
    }
    form.skin(1, Lay::Grain(0));
    let size = MOST - LEAST;
    form.sheet(40, 18, |u, v| LEAST + Vec3::new(u * (size.x + 4.0) - 2.0, v * size.y, 0.0));
    form.skin(2, Lay::Grain(0));
    form.at(at(0.2, 0.055, LEAST.z + 0.008), |form| {
        form.slab_cut(Vec3::new(size.x + 4.0, 0.11, 0.016), 0.001, 0.004, 0.2)
    });
    let canvases = [skin::plain(1), skin::wood(oak), wall, skin::plain(3)];
    crate::sets::from_forms(Tube::default(), skins, &canvases, &[form.clone(), form], 160)
}

pub struct Card {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// How a picture is taken.
struct Shot<'a> {
    name: &'a str,
    eye: Vec3,
    to: Vec3,
    /// How much is seen from top to bottom, in degrees.
    open: f32,
    size: (u32, u32),
}

fn looking(shot: &Shot<'_>) -> (Mat4, Vec3) {
    let (near, far) = (0.05, 60.0);
    let tall = 1.0 / (shot.open.to_radians() / 2.0).tan();
    let wide = tall * shot.size.1 as f32 / shot.size.0 as f32;
    let deep = far / (far - near);
    let see = Mat4::from_cols(
        Vec4::X * wide,
        Vec4::Y * tall,
        Vec4::new(0.0, 0.0, -deep, -1.0),
        Vec4::new(0.0, 0.0, -deep * near, 0.0),
    );
    (see * glam::camera::rh::view::look_at_mat4(shot.eye, shot.to, Vec3::Y), shot.eye)
}

impl Card {
    pub fn new() -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .expect("a graphics card");
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = pollster::block_on(
            adapter.request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() }),
        )
        .expect("a device");
        Self { device, queue }
    }

    fn texture(
        &self,
        size: (u32, u32),
        format: wgpu::TextureFormat,
        samples: u32,
        usage: wgpu::TextureUsages,
    ) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    }

    /// Hands in what was drawn, and writes it to a picture half as large each way.
    fn save(&self, mut encoder: wgpu::CommandEncoder, out: &wgpu::Texture, folder: &Path, name: &str) {
        let size = (out.width(), out.height());
        let row = (size.0 * 4).next_multiple_of(256);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * size.1),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
        encoder.copy_texture_to_buffer(
            out.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
            out.size(),
        );
        self.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |done| done.expect("the picture back"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the card to finish");
        let bytes = buffer.get_mapped_range(..).expect("the picture back").to_vec();
        let mut picture = image::RgbImage::new(size.0 / 2, size.1 / 2);
        for (x, y, to) in picture.enumerate_pixels_mut() {
            for c in 0..3 {
                let one = |dx: u32, dy: u32| {
                    (f32::from(bytes[((y * 2 + dy) * row + (x * 2 + dx) * 4 + c) as usize]) / 255.0).powf(2.2)
                };
                let light = (one(0, 0) + one(1, 0) + one(0, 1) + one(1, 1)) / 4.0;
                to.0[c as usize] = (light.powf(1.0 / 2.2) * 255.0).round() as u8;
            }
        }
        picture.save(folder.join(format!("{}.png", name))).expect("a picture on the disk");
    }

    /// Has something drawn, again and again until it says that it had all it needs, and once more.
    pub fn shoot(
        &self,
        folder: &Path,
        name: &str,
        size: (u32, u32),
        mut draw: impl FnMut(&mut wgpu::CommandEncoder, &wgpu::TextureView) -> bool,
    ) {
        use wgpu::TextureUsages as To;
        let out = self.texture(size, COLOUR, 1, To::RENDER_ATTACHMENT | To::COPY_SRC);
        let view = out.create_view(&Default::default());
        let mut ready = false;
        loop {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            let now = draw(&mut encoder, &view);
            if ready && now {
                return self.save(encoder, &out, folder, name);
            }
            self.queue.submit([encoder.finish()]);
            ready = now;
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    fn take(&self, sets: &mut Sets, shot: &Shot<'_>, light: &Light, standing: &[Standing], folder: &Path) {
        use wgpu::TextureUsages as To;
        // Twice as large, as a headset's own lenses see more than one picture of it.
        let size = (shot.size.0 * 2, shot.size.1 * 2);
        let (many, deep) =
            (self.texture(size, COLOUR, 4, To::RENDER_ATTACHMENT), self.texture(size, DEPTH, 4, To::RENDER_ATTACHMENT));
        let out = self.texture(size, COLOUR, 1, To::RENDER_ATTACHMENT | To::COPY_SRC);
        let views = [&many, &deep, &out].map(|t| t.create_view(&Default::default()));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let eye = looking(shot);
        sets.prepare(&self.device, &self.queue, &mut encoder, &[eye, eye], light, standing);
        let cost = {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &views[0],
                    depth_slice: None,
                    resolve_target: Some(&views[2]),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &views[1],
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            sets.draw(&mut pass, 0)
        };
        self.save(encoder, &out, folder, shot.name);
        println!("{}: {} triangles and {} draws with the room's corner", shot.name, cost.triangles, cost.draws);
    }

    pub fn picture(&self, canvas: &Canvas) -> wgpu::TextureView {
        let side = skin::SIDE as u32;
        self.device
            .create_texture_with_data(
                &self.queue,
                &wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    // As the app's own picture for the glass is: the set's shader reads it as sent to a screen.
                    format: COLOUR.remove_srgb_suffix(),
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &canvas.finish()[0][0],
            )
            .create_view(&Default::default())
    }
}

/// A film that is nobody's: a sun over a bay with hills and a small boat, and its own title.
pub fn film() -> Canvas {
    let mut canvas = Canvas::paint(Vec2::ONE, |uv| {
        let (x, y) = (uv.x * 4.0 / 3.0, uv.y);
        let mut c = Vec3::new(0.10, 0.20, 0.45).lerp(Vec3::new(0.95, 0.60, 0.32), smooth(0.0, 0.62, y));
        let cloud = skin::layers(Vec2::new(x * 0.7, y * 2.6), (4, 4), 5, 9);
        c = c.lerp(Vec3::new(1.0, 0.80, 0.62), smooth(0.05, 0.5, cloud) * 0.55 * smooth(0.6, 0.3, y));
        let sun = Vec2::new(x - 0.94, y - 0.46).length();
        c = c.lerp(Vec3::new(1.0, 0.93, 0.75), smooth(0.085, 0.080, sun) + 0.45 * (-sun * 5.5).exp());
        for (high, often, shift, ink) in
            [(0.54, 5.0, 0.3, Vec3::new(0.40, 0.27, 0.33)), (0.60, 3.4, 2.0, Vec3::new(0.15, 0.12, 0.20))]
        {
            let rough = 0.018 * skin::layers(Vec2::new(x, high), (9, 9), 4, 3);
            let ridge = high - 0.07 * (x * often + shift).sin() - 0.03 * (x * often * 2.7).sin() + rough;
            c = c.lerp(ink, smooth(ridge - 0.002, ridge + 0.002, y));
        }
        if y > 0.68 {
            let wave = skin::hills(Vec2::new(x * 26.0, 1.6 / (y - 0.63)), (999, 9999), 12);
            c = Vec3::new(0.45, 0.30, 0.28).lerp(Vec3::new(0.035, 0.07, 0.15), smooth(0.68, 1.0, y))
                * (1.0 + 0.25 * wave);
            c += Vec3::new(0.8, 0.5, 0.25) * smooth(0.0, 0.6, wave) * (-((x - 0.94) / 0.10).powi(2)).exp();
        }
        Texel { colour: c, ..Texel::default() }
    });
    let pale = |t: &mut Texel, cover: f32| t.colour = t.colour.lerp(Vec3::new(1.0, 0.97, 0.90), cover);
    let place = |x: f32, y: f32, high: f32| {
        Affine2::from_scale_angle_translation(
            Vec2::new(high * 0.75, -high) * skin::SIDE as f32,
            0.0,
            Vec2::new(x, y) * skin::SIDE as f32,
        )
    };
    for (text, y, high, pen) in [("THE", 0.17, 0.045, 5.0), ("REMOTE ISLAND", 0.31, 0.085, 8.0)] {
        let (lines, wide) = crate::sets::letters::word(text, 0.42);
        canvas.lines(&lines, place(0.5 - wide * high * 0.75 / 2.0, y, high), pen, pale);
    }
    canvas
}

/// Pictures of the sets in the corner.
pub fn look(folder: &Path, only: &str, level: usize) {
    let card = Card::new();
    let mut sets = Sets::new(&card.device, &card.queue, (COLOUR, DEPTH, 4), None);
    let floor = sets.put(&card.device, &card.queue, &corner(), false);
    let probe_at = Vec3::new(0.0, 0.75, 0.45);
    let probe = Probe::new(512, probe_at, (LEAST, MOST), |way| seen(probe_at, way));
    sets.surround(&card.device, &card.queue, &probe);
    let film = film();
    let picture = card.picture(&film);
    let shine = film.texels.iter().map(|t| t.colour).sum::<Vec3>() / film.texels.len() as f32;
    let light = Light {
        lamp: LAMP,
        colour: Vec3::new(1.0, 0.97, 0.92) * 24.0,
        size: 0.75,
        dark: 0.0,
        over: Vec3::new(0.0, 0.62, 0.0),
        reach: 1.05,
        around: 1.0,
        whole: 1.0,
        time: 0.0,
    };
    let size = (1200, 1200);
    for era in Era::ALL {
        let name = era.file();
        if Era::ALL.iter().any(|other| *other != era && only.contains(other.file())) {
            continue;
        }
        let start = std::time::Instant::now();
        let read = Set::load(era).expect("a set in the program");
        println!("{name}: read and painted in {:?}", start.elapsed());
        let less = sets.put(&card.device, &card.queue, &read, true);
        let set = sets.put(&card.device, &card.queue, &read, false);
        println!("{name}: {} bytes on the card, {} on a headset's own", sets.bytes(set), sets.bytes(less));
        let stand = |turn: f32, on: bool, channel: Option<((u32, Option<u32>), f32)>| {
            let plain = Standing {
                set: floor,
                place: Mat4::IDENTITY,
                remote: false,
                level: 0,
                moved: Vec::new(),
                picture: None,
                shine: Vec3::ZERO,
                on: 0.0,
                film: 1.0,
                snow: 0.0,
                bars: 0.0,
                open: 1.0,
                dot: 0.0,
                grey: 0.0,
                levels: Vec2::ZERO,
                channel: None,
                dip: None,
                shade: 0.0,
            };
            let tv = Standing {
                set,
                place: Mat4::from_rotation_y(turn),
                picture: on.then(|| picture.clone()),
                shine: if era.tube_is_grey() { Vec3::splat(shine.element_sum() / 3.0) } else { shine },
                on: if on { 1.0 } else { 0.0 },
                channel,
                shade: 1.0,
                ..plain.clone()
            };
            vec![plain, tv]
        };
        let h = era.high();
        let shots: Vec<(Shot<'_>, Vec<Standing>)> = vec![
            (
                Shot {
                    name: "front",
                    eye: Vec3::new(0.0, h * 0.86, 2.35),
                    to: Vec3::new(0.0, h * 0.60, 0.0),
                    open: 32.0,
                    size,
                },
                stand(0.0, true, None),
            ),
            (
                Shot {
                    name: "front-off",
                    eye: Vec3::new(0.35, h * 0.95, 2.3),
                    to: Vec3::new(0.0, h * 0.62, 0.0),
                    open: 32.0,
                    size,
                },
                stand(0.0, false, None),
            ),
            (
                Shot {
                    name: "three-quarter",
                    eye: Vec3::new(1.35, h * 1.15, 1.75),
                    to: Vec3::new(0.0, h * 0.55, 0.0),
                    open: 33.0,
                    size,
                },
                stand(0.0, true, None),
            ),
            (
                Shot {
                    name: "back",
                    eye: Vec3::new(0.75, h * 1.02, 2.15),
                    to: Vec3::new(0.05, h * 0.55, 0.0),
                    open: 33.0,
                    size,
                },
                stand(PI, false, None),
            ),
            (
                Shot {
                    name: "channel",
                    eye: Vec3::new(0.35, h * 0.86, 1.05),
                    to: Vec3::new(0.05, h * 0.70, 0.2),
                    open: 34.0,
                    size,
                },
                stand(0.0, true, Some(((7, None), 1.0))),
            ),
            (
                Shot {
                    name: "near",
                    eye: Vec3::new(0.42, h * 0.60, 0.80),
                    to: Vec3::new(0.10, h * 0.40, 0.2),
                    open: 34.0,
                    size,
                },
                stand(0.0, false, None),
            ),
            (
                Shot {
                    name: "under",
                    eye: Vec3::new(0.85, 0.12, 0.85),
                    to: Vec3::new(0.0, h * 0.24, 0.0),
                    open: 42.0,
                    size,
                },
                stand(0.0, false, None),
            ),
            (
                Shot {
                    name: "back-near",
                    eye: Vec3::new(0.35, h * 0.75, 0.85),
                    to: Vec3::new(-0.02, h * 0.62, 0.2),
                    open: 38.0,
                    size,
                },
                stand(PI, false, None),
            ),
        ];
        for (shot, mut standing) in shots {
            let title = format!("{name}-{}", shot.name);
            if !title.contains(only) {
                continue;
            }
            standing[1].level = level;
            card.take(&mut sets, &Shot { name: &title, ..shot }, &light, &standing, folder);
        }
        let title = format!("{name}-remote");
        if title.contains(only) {
            let mut standing = stand(0.0, false, None);
            standing[1].remote = true;
            standing[1].shade = 0.0;
            standing[1].place = Mat4::from_translation(Vec3::new(0.0, 0.62, 0.35))
                * Mat4::from_rotation_y(-0.35)
                * Mat4::from_rotation_x(-0.75)
                * Mat4::from_rotation_z(0.25);
            let shot = Shot {
                name: &title,
                eye: Vec3::new(0.02, 0.74, 0.72),
                to: Vec3::new(0.0, 0.62, 0.35),
                open: 24.0,
                size,
            };
            card.take(
                &mut sets,
                &shot,
                &Light { over: Vec3::new(0.0, 0.62, 0.35), reach: 0.2, ..light },
                &standing,
                folder,
            );
        }
    }
}
