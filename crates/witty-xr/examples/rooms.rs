//! Draws the rooms and what can be in them to pictures, with no headset and no window:
//! `cargo run -p witty-xr --example rooms -- [--light] <folder> [<only those whose name has this>]`.
//!
//! With `--bake` it writes the rooms' files instead, which is due after every change to a room.

use std::f32::consts::{PI, TAU};
use std::path::Path;

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use wgpu::util::DeviceExt;
use witty_xr::render::{Behind, Glow, Guest, Hand, Held, Painter, TARGET, Targets, World, eyes_at};
use witty_xr::rooms::{EYES, Kind, plan};
use witty_xr::space::{Eye, Fov, Pose, Shape, Surface, WHOLE, Which};

const SIZE: (u32, u32) = (1280, 1080);

struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The rooms that were drawn before.
    met: std::cell::RefCell<Vec<Kind>>,
}

impl Card {
    fn new() -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("a graphics card, or software that acts as one");
        println!("{:?}", adapter.get_info().name);
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = pollster::block_on(
            adapter.request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() }),
        )
        .expect("a device");
        Self { device, queue, met: Default::default() }
    }

    /// A picture of our own, as a function of where it is (0 to 1).
    fn texture(&self, size: (u32, u32), draw: impl Fn(f32, f32) -> [f32; 4]) -> wgpu::TextureView {
        let mut bytes = Vec::with_capacity((size.0 * size.1 * 4) as usize);
        for y in 0..size.1 {
            for x in 0..size.0 {
                let colour = draw((x as f32 + 0.5) / size.0 as f32, (y as f32 + 0.5) / size.1 as f32);
                bytes.extend(colour.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
            }
        }
        let texture = self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some("test picture"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &bytes,
        );
        texture.create_view(&Default::default())
    }

    /// Both eyes' pictures.
    fn draw(&self, painter: &mut Painter, eyes: &[Eye; 2], world: &World<'_>, flat: bool) -> [Vec<u8>; 2] {
        let textures = [(); 2].map(|()| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("eye"),
                size: wgpu::Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TARGET,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        });
        let views = [0, 1].map(|k: usize| textures[k].create_view(&Default::default()));
        let row = SIZE.0 * 4;
        let buffers = [(); 2].map(|()| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("back"),
                size: u64::from(row * SIZE.1),
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        // Until its room is built there is only black. The frame that finds it built is the one before it is shown.
        let start = std::time::Instant::now();
        let mut again = match world.behind {
            Behind::Room(kind) => !self.met.borrow().contains(&kind),
            _ => false,
        };
        loop {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            let targets = Targets { eyes: [&views[0], &views[1]], size: SIZE, flat };
            painter.draw(&self.device, &self.queue, &mut encoder, &targets, eyes, world);
            for (texture, buffer) in textures.iter().zip(&buffers) {
                let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
                encoder.copy_texture_to_buffer(
                    texture.as_image_copy(),
                    wgpu::TexelCopyBufferInfo { buffer, layout },
                    texture.size(),
                );
            }
            self.queue.submit([encoder.finish()]);
            if painter.is_ready() {
                if !again {
                    break;
                }
                again = false;
                if let Behind::Room(kind) = world.behind {
                    self.met.borrow_mut().push(kind);
                    println!("{kind:?} was there after {:?}", start.elapsed());
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        buffers.map(|buffer| {
            buffer.map_async(wgpu::MapMode::Read, .., |done| done.expect("the picture back"));
            self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the card to finish");
            buffer.get_mapped_range(..).expect("the picture back").to_vec()
        })
    }
}

fn save(folder: &Path, name: &str, pixels: &[u8]) {
    let path = folder.join(format!("{name}.png"));
    image::save_buffer(&path, pixels, SIZE.0, SIZE.1, image::ExtendedColorType::Rgba8).expect("a picture on the disk");
}

fn step(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t)
}

/// A film that is nobody's: a sun over a bay, with hills.
fn bay(u: f32, v: f32) -> [f32; 4] {
    let (x, y) = (u * 16.0 / 9.0, v);
    let mut c = mix(Vec3::new(0.20, 0.36, 0.62), Vec3::new(0.98, 0.70, 0.42), step(0.0, 0.62, y));
    let sun = Vec2::new(x - 1.16, y - 0.44).length();
    c = mix(c, Vec3::new(1.0, 0.95, 0.80), step(0.092, 0.088, sun) + 0.5 * (-sun * 5.0).exp());
    for (high, often, shift, ink) in
        [(0.56, 5.0, 0.3, Vec3::new(0.55, 0.42, 0.50)), (0.62, 3.4, 2.0, Vec3::new(0.30, 0.27, 0.40))]
    {
        let ridge = high - 0.07 * (x * often + shift).sin() - 0.03 * (x * often * 2.7).sin();
        c = mix(c, ink, step(ridge - 0.002, ridge + 0.002, y));
    }
    if y > 0.70 {
        let shine = 0.5 + 0.5 * ((y - 0.70) * 260.0 / (y - 0.55)).sin();
        c = mix(Vec3::new(0.62, 0.46, 0.44), Vec3::new(0.10, 0.17, 0.30), step(0.70, 1.0, y));
        c += Vec3::new(0.5, 0.36, 0.2) * shine * (-((x - 1.16) / 0.16).powi(2)).exp() * 0.7;
    }
    [c.x, c.y, c.z, 1.0]
}

/// A page such as the app's: a dark panel with rows of plain cards, and fine lines for how sharp it stays.
fn page(u: f32, v: f32) -> [f32; 4] {
    let (x, y) = (u * 1600.0, v * 1000.0);
    let mut c = Vec3::new(0.075, 0.085, 0.115);
    let card = |x0: f32, y0: f32, w: f32, h: f32| {
        let q = (Vec2::new(x - x0 - w / 2.0, y - y0 - h / 2.0).abs() - Vec2::new(w, h) / 2.0 + 16.0).max(Vec2::ZERO);
        step(16.5, 15.5, q.length())
    };
    for k in 0..6 {
        let x0 = 60.0 + 252.0 * k as f32;
        let ink = [
            Vec3::new(0.55, 0.28, 0.22),
            Vec3::new(0.20, 0.42, 0.50),
            Vec3::new(0.62, 0.52, 0.30),
            Vec3::new(0.30, 0.45, 0.30),
            Vec3::new(0.42, 0.30, 0.52),
            Vec3::new(0.25, 0.33, 0.55),
        ][k];
        c = mix(c, ink * (1.15 - 0.5 * (y - 230.0) / 330.0), card(x0, 230.0, 228.0, 330.0));
        c = mix(c, Vec3::splat(0.80), card(x0, 585.0, 150.0, 16.0));
        c = mix(c, Vec3::splat(0.42), card(x0, 615.0, 96.0, 12.0));
    }
    c = mix(c, Vec3::splat(0.95), card(60.0, 80.0, 420.0, 40.0));
    if (740.0..900.0).contains(&y) {
        // Lines from two pixels apart to eight.
        let wide = 2.0 + 2.0 * (x / 400.0).floor();
        c = Vec3::splat(if (x / wide).fract() < 0.5 { 0.85 } else { 0.10 });
    }
    [c.x, c.y, c.z, 1.0]
}

fn grid_on_sphere(u: f32, v: f32, eye: usize) -> [f32; 4] {
    let (lon, lat) = (u * 24.0, v * 12.0);
    let line = |x: f32| step(0.03, 0.015, (x - x.round()).abs());
    let mut c = mix(Vec3::new(0.15, 0.25, 0.45), Vec3::new(0.40, 0.28, 0.20), v);
    c += Vec3::splat(0.08) * if (lon.floor() + lat.floor()) as i32 % 2 == 0 { 1.0 } else { 0.0 };
    c = mix(c, Vec3::splat(0.85), line(lon).max(line(lat)));
    // Which eye it is for: red to the left, green to the right, ahead.
    let ahead = Vec2::new((u - 0.5) * 2.0, v - 0.5).length();
    let ink = [Vec3::new(0.85, 0.2, 0.2), Vec3::new(0.2, 0.8, 0.3)][eye];
    c = mix(c, ink, step(0.042, 0.040, ahead));
    [c.x, c.y, c.z, 1.0]
}

/// The light of a picture's six parts.
fn glow_of(draw: impl Fn(f32, f32) -> [f32; 4]) -> Glow {
    let mut glow = Glow { strength: 1.0, ..Glow::default() };
    for (row, thirds) in glow.parts.iter_mut().enumerate() {
        for (third, part) in thirds.iter_mut().enumerate() {
            for k in 0..256 {
                let (x, y) = ((k % 16) as f32 / 16.0, (k / 16) as f32 / 16.0);
                let c = draw((third as f32 + x) / 3.0, (row as f32 + y) / 2.0);
                *part += Vec3::new(c[0], c[1], c[2]).powf(2.2) / 256.0;
            }
        }
    }
    glow
}

fn panel(which: Which, view: &wgpu::TextureView, size: (u32, u32), at: Vec3, wide: f32, radius: f32) -> Surface {
    let tall = wide * size.1 as f32 / size.0 as f32;
    Surface {
        which,
        pose: Pose::new(at, Quat::IDENTITY),
        shape: Shape::Panel { size: Vec2::new(wide, tall), radius },
        view: view.clone(),
        size,
        parts: [WHOLE; 2],
        opaque: true,
        corner: 0.0,
        seen: 1.0,
    }
}

/// A hand's joints, its fingers bent by so much each (0 is straight), as a headset would give them.
fn joints(wrist: Pose, left: bool, bent: [f32; 5]) -> Box<[(Vec3, f32); 26]> {
    let mut out = [(Vec3::ZERO, 0.0); 26];
    let side = if left { -1.0 } else { 1.0 };
    out[1] = (Vec3::ZERO, 0.024);
    out[0] = (Vec3::new(0.0, 0.0, -0.05), 0.02);
    /// Its first joint, where it starts, how far it turns out, how long its bones are, and how thick.
    type Finger = (usize, Vec3, f32, &'static [f32], [f32; 4]);
    let fingers: [Finger; 5] = [
        (2, Vec3::new(-0.022, -0.012, -0.022), 0.75, &[0.046, 0.034, 0.026], [0.0175, 0.0145, 0.012, 0.0095]),
        (6, Vec3::new(-0.018, 0.0, -0.030), 0.10, &[0.064, 0.040, 0.024, 0.019], [0.016, 0.0125, 0.010, 0.0088]),
        (11, Vec3::new(-0.002, 0.002, -0.030), 0.0, &[0.067, 0.045, 0.028, 0.020], [0.016, 0.0125, 0.010, 0.009]),
        (16, Vec3::new(0.011, 0.0, -0.029), -0.10, &[0.062, 0.041, 0.027, 0.019], [0.0155, 0.012, 0.0097, 0.0086]),
        (21, Vec3::new(0.021, -0.003, -0.026), -0.24, &[0.058, 0.032, 0.020, 0.017], [0.015, 0.0105, 0.0086, 0.0078]),
    ];
    for (finger, (first, base, spread, long, thick)) in fingers.into_iter().enumerate() {
        let mut turn = Quat::from_rotation_y(spread);
        let (mut at, mut k) = (base, first);
        out[k] = (at, thick[0]);
        for (n, long) in long.iter().enumerate() {
            if n > 0 {
                turn *= Quat::from_rotation_x(-bent[finger] * if n == 1 { 0.9 } else { 1.1 });
            }
            at += turn * Vec3::NEG_Z * *long;
            k += 1;
            out[k] = (at, thick.get(n + 1).copied().unwrap_or(0.0075));
        }
    }
    for joint in &mut out {
        joint.0 = wrist.point(joint.0 * Vec3::new(side, 1.0, 1.0));
    }
    Box::new(out)
}

/// Prints what the crate says.
struct Words;

impl log::Log for Words {
    fn enabled(&self, about: &log::Metadata<'_>) -> bool {
        about.target().starts_with("witty_xr")
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            println!("{}", record.args());
        }
    }

    fn flush(&self) {}
}

/// Writes the rooms' files, which are part of the program.
fn bake(folder: Option<String>) {
    if log::set_logger(&Words).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    let folder = folder.unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/rooms").into());
    for kind in Kind::ALL {
        let start = std::time::Instant::now();
        let (file, [whole, light]) = witty_xr::rooms::pack(kind);
        let name = format!("{kind:?}").to_lowercase();
        std::fs::write(Path::new(&folder).join(format!("{name}.room")), &file).expect("a file on the disk");
        println!("{name}: {} bytes, {whole} and {light} triangles, in {:?}", file.len(), start.elapsed());
    }
}

fn main() {
    let mut words = std::env::args().skip(1).peekable();
    if words.next_if(|word| word == "--bake").is_some() {
        return bake(words.next());
    }
    let light = words.next_if(|word| word == "--light").is_some();
    let folder = words.next().unwrap_or_else(|| "vr-look".into());
    let only = words.next().unwrap_or_default();
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).expect("the folder");
    let card = Card::new();
    let mut painter = Painter::new(&card.device, &card.queue);
    painter.set_light(light);
    let film = card.texture((1920, 1080), bay);
    let app = card.texture((1600, 1000), page);
    let label = card.texture((256, 64), |u, v| {
        // A soft dark label with a plain bar where the name would be written.
        let q = (Vec2::new((u - 0.5) * 256.0, (v - 0.5) * 64.0).abs() - Vec2::new(128.0, 32.0) + 30.0).max(Vec2::ZERO);
        let plate = step(30.5, 29.0, q.length()) * 0.75;
        let bar = step(9.0, 8.0, ((v - 0.5) * 64.0).abs()) * step(82.0, 81.0, ((u - 0.5) * 256.0).abs());
        let c = 0.06 * plate * (1.0 - bar) + 0.95 * bar;
        [c, c, c, plate.max(bar)]
    });
    let glow = glow_of(bay);
    let view = Fov::even(1.55, SIZE.0 as f32 / SIZE.1 as f32);
    let look =
        |at: Vec3, about: f32, up: f32| eyes_at(Pose::new(at, Quat::from_euler(EulerRot::YXZ, about, up, 0.0)), view);
    let wanted = |name: &str| name.contains(&only);
    let empty = |behind| World {
        behind,
        room: Mat4::IDENTITY,
        lamps: 0.35,
        real: 1.0,
        glow: Glow::default(),
        surfaces: &[],
        layered: &[],
        hands: &[],
        guests: &[],
        around: None,
        ahead: 0.0,
        vignette: 0.0,
        seen: 1.0,
    };
    let screen_in = |kind: Kind| {
        let plan = plan(kind);
        let wide = (2.0 * plan.screen_near * 31.0_f32.to_radians().tan()).min(plan.widest);
        let (size, far) = plan.fit(Vec2::new(wide, wide * 9.0 / 16.0), plan.screen_near);
        panel(Which::Film, &film, (1920, 1080), Vec3::new(0.0, plan.screen_high, -far), size.x, 14.0)
    };

    let party = |seats: Vec<Pose>| -> Vec<Guest> {
        let colours = [
            Vec3::new(1.0, 0.35, 0.12),
            Vec3::new(0.15, 0.55, 1.0),
            Vec3::new(0.25, 0.9, 0.40),
            Vec3::new(0.75, 0.3, 1.0),
        ];
        let guest = |(k, (seat, colour))| Guest { seat, colour, name: Some((label.clone(), (256, 64))), away: k == 3 };
        seats.into_iter().zip(colours).enumerate().map(guest).collect()
    };

    for kind in Kind::ALL {
        let short = format!("{kind:?}").to_lowercase();
        let eyes = Vec3::Y * EYES;
        let views = [
            ("ahead", eyes, 0.0, 0.10),
            ("left", eyes, 1.35, 0.0),
            ("right", eyes, -1.35, 0.0),
            ("behind", eyes, PI, -0.10),
            ("up", eyes, 0.0, 1.0),
            ("down", eyes, 0.35, -0.75),
            ("last", plan(kind).rows[4].at + eyes, 0.0, -0.06),
            // Standing, and a step to a side: the lighter form must have no holes there either.
            ("stood", Vec3::new(-0.45, 1.70, 0.30), 0.6, -0.75),
            ("round", Vec3::new(0.50, 1.70, -0.30), 2.6, -0.70),
        ];
        for (light, lamps, plays) in [("film", 0.0, true), ("lamps", 1.0, false), ("usual", 0.35, true)] {
            for (view, at, about, up) in views {
                let name = format!("{short}-{light}-{view}");
                if !wanted(&name) || (light == "usual" && view != "ahead") {
                    continue;
                }
                let surfaces = if plays { vec![screen_in(kind)] } else { Vec::new() };
                let glow = if plays { glow } else { Glow::default() };
                let world = World { lamps, glow, surfaces: &surfaces, ..empty(Behind::Room(kind)) };
                let [left, _] = card.draw(&mut painter, &look(at, about, up), &world, true);
                save(folder, &name, &left);
                if view == "ahead" {
                    println!("{name}: {:?}", painter.cost());
                }
            }
        }
        let name = format!("{short}-guests");
        if wanted(&name) {
            let guests = party(plan(kind).seats[..4].to_vec());
            let surfaces = [screen_in(kind)];
            let world = World { lamps: 0.2, glow, surfaces: &surfaces, guests: &guests, ..empty(Behind::Room(kind)) };
            let eyes = look(eyes + Vec3::new(0.0, 0.25, 1.05), 0.0, -0.30);
            save(folder, &name, &card.draw(&mut painter, &eyes, &world, true)[0]);
        }
    }

    // The app's panel with a ray on it, and controllers.
    let eyes = look(Vec3::Y * EYES, 0.0, -0.12);
    let app =
        Surface { corner: 0.045, ..panel(Which::App, &app, (1600, 1000), Vec3::new(0.0, 1.15, -1.75), 1.95, 2.0) };
    let towards = |from: Vec3, to: Vec3| Pose::new(from, Quat::from_rotation_arc(Vec3::NEG_Z, (to - from).normalize()));
    let pointing = |left: bool, to: Vec3, held: Held, pressed: f32| {
        let from = Vec3::new(if left { -0.20 } else { 0.20 }, 0.93, -0.36);
        let far = Some(from.distance(to));
        Hand { held, ray: Some(towards(from, to)), far, pressed, leads: !left }
    };
    let (one, two) = (app.pose.point(app.shape.point(0.30, 0.42)), app.pose.point(app.shape.point(0.74, 0.55)));
    let grip = |left: bool, about: f32| {
        let at = Vec3::new(if left { -0.20 } else { 0.20 }, 0.92, -0.33);
        Held::Controller { grip: Pose::new(at, Quat::from_euler(EulerRot::YXZ, about, 0.75, 0.0)), left }
    };
    let held = [pointing(true, one, grip(true, -0.15), 0.0), pointing(false, two, grip(false, 0.15), 1.0)];
    let page_glow = Glow { strength: 0.35, ..glow_of(page) };
    let on_panel =
        |hands: &[Hand], name: &str, flat: bool, layered: &[Which], painter: &mut Painter, behind: Behind| {
            if wanted(name) {
                let surfaces = [app.clone()];
                let world = World { surfaces: &surfaces, hands, layered, glow: page_glow, ..empty(behind) };
                let [left, right] = card.draw(painter, &eyes, &world, flat);
                save(folder, name, &left);
                save(folder, &format!("{name}-right"), &right);
            }
        };
    let theatre = Behind::Room(Kind::Theatre);
    on_panel(&held, "panel-controllers", true, &[], &mut painter, theatre);
    // Pulled down among the seats, which must not cover it, in both of its ways.
    let low = Surface { pose: Pose::new(Vec3::new(0.15, 0.62, -1.55), Quat::from_rotation_x(-0.35)), ..app.clone() };
    for (name, flat, layered) in [("low-panel", true, &[][..]), ("low-panel-hole", false, &[Which::App][..])] {
        if wanted(name) {
            let surfaces = [low.clone(), screen_in(Kind::Theatre)];
            let world = World { surfaces: &surfaces, hands: &held, layered, lamps: 0.6, glow, ..empty(theatre) };
            save(folder, name, &card.draw(&mut painter, &eyes, &world, flat)[0]);
        }
    }
    on_panel(&held, "panel-hole", false, &[Which::App], &mut painter, theatre);

    let wrist = |left: bool, up: f32| {
        let at = Vec3::new(if left { -0.17 } else { 0.17 }, 0.90, -0.30);
        Pose::new(
            at,
            Quat::from_euler(EulerRot::YXZ, if left { -0.25 } else { 0.25 }, up, if left { -0.5 } else { 0.5 }),
        )
    };
    let relaxed = Held::Hand { joints: joints(wrist(true, 0.55), true, [0.25, 0.25, 0.35, 0.42, 0.5]) };
    let points = Held::Hand { joints: joints(wrist(false, 0.45), false, [0.45, 0.08, 1.35, 1.45, 1.5]) };
    let hands = [pointing(true, one, relaxed.clone(), 0.0), pointing(false, two, points.clone(), 0.6)];
    on_panel(&hands, "panel-hands", true, &[], &mut painter, Behind::Room(Kind::Living));
    let mouse = [Hand { held: Held::Nothing, ..pointing(false, two, Held::Nothing, 0.0) }];
    on_panel(&mouse, "panel-mouse", true, &[], &mut painter, Behind::Dark);

    // Close to what is held, from above.
    let near = eyes_at(Pose::new(Vec3::new(0.0, 1.13, -0.13), Quat::from_rotation_x(-0.75)), Fov::even(1.15, 1.185));
    let far_off = |held: Held| Hand { held, ray: None, far: None, pressed: 0.0, leads: true };
    for (name, both) in [
        ("near-controllers", [far_off(grip(true, -0.15)), far_off(grip(false, 0.15))]),
        ("near-hands", [far_off(relaxed.clone()), far_off(points.clone())]),
    ] {
        for (end, behind) in [("", Behind::Room(Kind::Living)), ("-dark", Behind::Dark)] {
            let name = format!("{name}{end}");
            if wanted(&name) {
                let world = World { hands: &both, ..empty(behind) };
                save(folder, &name, &card.draw(&mut painter, &near, &world, true)[0]);
            }
        }
    }

    // A 360° film whose upper half is for the left eye.
    if wanted("sphere") {
        let film = card.texture((3072, 3072), |u, v| {
            if v < 0.5 { grid_on_sphere(u, v * 2.0, 0) } else { grid_on_sphere(u, v * 2.0 - 1.0, 1) }
        });
        let surfaces = [Surface {
            pose: Pose::new(Vec3::Y * EYES, Quat::IDENTITY),
            shape: Shape::FULL,
            parts: [[0.0, 0.0, 1.0, 0.5], [0.0, 0.5, 1.0, 0.5]],
            ..panel(Which::Film, &film, (3072, 3072), Vec3::ZERO, 1.0, f32::INFINITY)
        }];
        let world = World { surfaces: &surfaces, ..empty(Behind::Dark) };
        let [left, right] = card.draw(&mut painter, &look(Vec3::Y * EYES, 0.0, 0.0), &world, true);
        save(folder, "sphere-left", &left);
        save(folder, "sphere-right", &right);
        let [back, _] = card.draw(&mut painter, &look(Vec3::Y * EYES, PI, 0.6), &world, true);
        save(folder, "sphere-seam", &back);
    }

    // The real room, as squares behind what was left see-through.
    if wanted("real") {
        let guests = party([-1.0, 1.1].map(|x: f32| Pose::new(Vec3::new(x, 0.0, -1.3), Quat::IDENTITY)).to_vec());
        let surfaces = [Surface { shape: Shape::Panel { size: Vec2::new(1.2, 0.75), radius: 2.0 }, ..app.clone() }];
        let world = World { surfaces: &surfaces, hands: &hands, guests: &guests, ..empty(Behind::Real) };
        let [mut left, _] = card.draw(&mut painter, &look(Vec3::Y * EYES, 0.0, -0.35), &world, false);
        for (k, pixel) in left.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (k as u32 % SIZE.0, k as u32 / SIZE.0);
            let square = if (x / 40 + y / 40) % 2 == 0 { 0.45_f32 } else { 0.25 };
            let kept = 1.0 - f32::from(pixel[3]) / 255.0;
            for c in &mut pixel[..3] {
                let light = (f32::from(*c) / 255.0).powf(2.2) + square * kept;
                *c = (light.min(1.0).powf(1.0 / 2.2) * 255.0) as u8;
            }
            pixel[3] = 255;
        }
        save(folder, "real", &left);
    }

    // Music's light around the person, in cells of 3 degrees, and the view closing in.
    let around = card.texture((120, 60), |u, v| {
        let wave = |k: f32, shift: f32| 0.5 + 0.5 * (u * TAU * k + shift + (v * 5.0).sin()).sin();
        [0.16 * wave(2.0, 0.0), 0.10 * wave(3.0, 2.0), 0.24 * wave(2.0, 3.5), 1.0]
    });
    for (name, behind) in
        [("around-dark", Behind::Dark), ("around-theatre", theatre), ("around-night", Behind::Room(Kind::Night))]
    {
        if wanted(name) {
            let world = World { around: Some(&around), lamps: 0.0, ..empty(behind) };
            save(folder, name, &card.draw(&mut painter, &look(Vec3::Y * EYES, 0.3, 0.1), &world, true)[0]);
        }
    }
    for vignette in [0.3, 0.6, 1.0] {
        let name = format!("vignette-{vignette}");
        if wanted(&name) {
            let world = World { vignette, lamps: 1.0, ..empty(Behind::Room(Kind::Living)) };
            save(folder, &name, &card.draw(&mut painter, &look(Vec3::Y * EYES, 0.0, 0.0), &world, true)[0]);
        }
    }
}
