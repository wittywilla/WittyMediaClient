//! Draws the game consoles and what games come on to pictures, with no headset, no window and no sound:
//! `cargo run --release -p witty-xr --example consoles -- <folder> [<only those whose name has this>]`.

#[path = "stage/mod.rs"]
#[allow(dead_code)]
mod stage;

use std::f32::consts::TAU;
use std::path::Path;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use witty_xr::consoles::play::{Play, Where};
use witty_xr::consoles::{Art, Label, Medium, Model, TOP, media};
use witty_xr::sets;
use witty_xr::sets::draw::{Light, Sets, Standing};
use witty_xr::sets::form::{Form, Lay, at};
use witty_xr::sets::probe::Probe;
use witty_xr::sets::skin;
use witty_xr::sets::{Set, Skin, Tube, from_forms};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SIZE: (u32, u32) = (2000, 1400);

/// Titles of our own, one of them too long for any label.
const TITLES: [&str; 6] = [
    "Comet Courier",
    "The Lighthouse Keeper's Very Long Weekend",
    "Moss & Marbles",
    "Tin Robot Picnic",
    "Submarine Bakery",
    "Gravity Gardener",
];

/// A plain floor and wall.
fn corner() -> Set {
    let skins = vec![
        Skin { often: [2.0; 2], ..Skin::new(0, [0.20, 0.17, 0.14], [0.6, 0.9]) },
        Skin { often: [2.0; 2], ..Skin::new(0, [0.36, 0.37, 0.38], [0.75, 0.95]) },
    ];
    let mut form = Form::new(1.0);
    form.skin(0, Lay::Grain(1));
    form.at(at(0.0, -0.0102, 0.6), |form| form.slab_cut(Vec3::new(4.0, 0.02, 2.4), 0.001, 0.001, 0.12));
    form.skin(1, Lay::Grain(0));
    form.sheet(40, 20, |u, v| Vec3::new(u * 4.0 - 2.0, v * 2.0, -0.45));
    from_forms(Tube::default(), skins, &[skin::plain(1)], &[form.clone(), form], 64)
}

/// What is mirrored: a soft room with a window to one side and a lamp to the other.
fn around(way: Vec3) -> Vec3 {
    let up = way.y * 0.5 + 0.5;
    let walls = Vec3::new(0.16, 0.14, 0.12).lerp(Vec3::new(0.55, 0.54, 0.52), up);
    let spot = |to: Vec3, wide: f32| ((way.dot(to.normalize()) - (1.0 - wide)) / wide).clamp(0.0, 1.0);
    walls
        + Vec3::new(3.0, 3.2, 3.6) * spot(Vec3::new(-0.7, 0.45, 0.6), 0.12)
        + Vec3::new(4.0, 2.6, 1.4) * spot(Vec3::new(0.85, 0.35, 0.2), 0.04)
}

struct View {
    eye: Vec3,
    to: Vec3,
    open: f32,
}

fn take(card: &stage::Card, sets: &mut Sets, view: &View, shown: &[Standing], folder: &Path, name: &str) {
    let format = stage::COLOUR;
    let texture = |format, samples, usage| {
        card.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let target = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let (many, deep) = (texture(format, 4, target), texture(DEPTH, 4, target));
    let [many, deep] = [&many, &deep].map(|t| t.create_view(&Default::default()));
    let (near, far) = (0.05, 30.0);
    let tall = 1.0 / (view.open.to_radians() / 2.0).tan();
    let deepness = far / (far - near);
    let see = Mat4::from_cols(
        Vec4::X * tall * SIZE.1 as f32 / SIZE.0 as f32,
        Vec4::Y * tall,
        Vec4::new(0.0, 0.0, -deepness, -1.0),
        Vec4::new(0.0, 0.0, -deepness * near, 0.0),
    );
    let eye = (see * glam::camera::rh::view::look_at_mat4(view.eye, view.to, Vec3::Y), view.eye);
    let light = Light {
        lamp: Vec3::new(-0.9, 2.1, 1.3),
        colour: Vec3::new(1.0, 0.95, 0.88) * 9.0,
        size: 0.45,
        dark: 0.0,
        over: Vec3::new(0.0, TOP, 0.0),
        reach: 0.75,
        around: 1.0,
        whole: 1.0,
        time: 0.0,
    };
    card.shoot(folder, name, SIZE, |encoder, out| {
        sets.prepare(&card.device, &card.queue, encoder, &[eye, eye], &light, shown);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &many,
                depth_slice: None,
                resolve_target: Some(out),
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &deep,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        sets.draw(&mut pass, 0);
        true
    });
}

fn standing(set: usize, place: Mat4) -> Standing {
    Standing {
        set,
        place,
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
        channel: None,
        shade: 0.0,
    }
}

fn carried(set: usize, pos: Vec3, turn: Quat) -> Standing {
    Standing { remote: true, ..standing(set, Mat4::from_rotation_translation(turn, pos)) }
}

/// A picture of a person's own, made up here: it stands for the art the server gives.
fn own_art() -> image::RgbaImage {
    image::RgbaImage::from_fn(300, 400, |x, y| {
        let p = Vec2::new(x as f32 / 300.0, y as f32 / 400.0);
        let ring = ((p - Vec2::new(0.5, 0.42)).length() * 14.0 + (p.x * TAU * 2.0).sin()) as i32;
        let c = match ring.rem_euclid(3) {
            0 => [235, 190, 60],
            1 => [40, 120, 130],
            _ => [200, 70, 50],
        };
        image::Rgba([c[0], c[1], c[2], 255])
    })
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let folder = Path::new(words.first().map_or("console-look", String::as_str));
    let only = words.get(1).map_or("", String::as_str);
    std::fs::create_dir_all(folder).expect("the folder");
    let card = stage::Card::new();
    let new_sets = || {
        let mut sets = Sets::new(&card.device, &card.queue, (stage::COLOUR, DEPTH, 4), None);
        sets.surround(
            &card.device,
            &card.queue,
            &Probe::new(512, Vec3::new(0.0, 0.8, 0.3), (Vec3::new(-2.0, 0.0, -0.45), Vec3::new(2.0, 2.4, 2.4)), around),
        );
        sets
    };
    let floor = corner();
    let label = |k: usize, console| Label { title: TITLES[k % TITLES.len()], console, art: Art::default() };

    // Each console on its table: at rest, with a game on its way in, and with it running; and nearer.
    for model in Model::ALL {
        let name = model.file();
        if !only.is_empty() && !name.contains(only) && only != "consoles" {
            continue;
        }
        let mut sets = new_sets();
        let floor = sets.put(&card.device, &card.queue, &floor, false);
        let start = std::time::Instant::now();
        let console = model.build(160);
        println!(
            "{name}: built in {:?}, triangles {}",
            start.elapsed(),
            (console.levels[0].clear.1 - console.levels[0].solid.0) / 3
        );
        let console = sets.put(&card.device, &card.queue, &console, false);
        let about = model.about();
        let kinds: Vec<Medium> = about.docks.iter().map(|d| d.medium).collect();
        let games = (0..5).map(|k| (k.to_string(), kinds[k % kinds.len()]));
        let play = Play::new(model, games);
        let dvd = model == Model::Today;
        let media_sets: Vec<usize> = play
            .games
            .iter()
            .enumerate()
            .map(|(k, game)| {
                let set = media::build(game.medium, dvd, &label(k, about.name), 96);
                sets.put(&card.device, &card.queue, &set, false)
            })
            .collect();
        let shown = |play: &Play| {
            let mut out = vec![
                standing(floor, Mat4::IDENTITY),
                Standing { moved: play.moved(), shade: 1.0, ..standing(console, Mat4::IDENTITY) },
            ];
            out.extend(play.games.iter().zip(&media_sets).map(|(g, set)| carried(*set, g.pos, g.turn)));
            out
        };
        let wide = View { eye: Vec3::new(0.28, 1.12, 1.18), to: Vec3::new(0.0, 0.46, 0.0), open: 36.0 };
        take(&card, &mut sets, &wide, &shown(&play), folder, &format!("{name}-rest"));

        // Held over the slot, the door open.
        let mut held = Play::new(model, (0..4).map(|k| (k.to_string(), kinds[k % kinds.len()])));
        let dock = about.docks[0];
        if dock.door {
            held.press(witty_xr::consoles::Control::Open);
            for _ in 0..90 {
                held.tick(1.0 / 60.0);
            }
        }
        let from = held.games[0].pos;
        let turn = held.games[0].turn;
        held.grab(0, from, turn);
        let out = match about.door {
            witty_xr::consoles::Door::Tray { out } if dock.door => out,
            _ => Vec3::ZERO,
        };
        held.carry(0, dock.at + out + dock.approach * 1.25, turn);
        if matches!(about.door, witty_xr::consoles::Door::Flap { .. }) {
            for _ in 0..90 {
                held.tick(1.0 / 60.0);
            }
        }
        let near = if model == Model::Cabinet {
            View { eye: Vec3::new(0.20, 1.18, 0.92), to: Vec3::new(-0.15, 0.75, 0.0), open: 36.0 }
        } else {
            View { eye: Vec3::new(0.12, 0.98, 0.66), to: Vec3::new(-0.15, 0.58, 0.0), open: 36.0 }
        };
        take(&card, &mut sets, &near, &shown(&held), folder, &format!("{name}-insert"));

        // In, shut and switched on.
        held.release(0);
        for _ in 0..90 {
            held.tick(1.0 / 60.0);
        }
        if dock.door {
            held.press(witty_xr::consoles::Control::Open);
        }
        held.press(witty_xr::consoles::Control::Power);
        for _ in 0..90 {
            held.tick(1.0 / 60.0);
        }
        assert!(held.games[0].at == Where::In && held.running().is_some(), "{name}: it should be running");
        take(&card, &mut sets, &near, &shown(&held), folder, &format!("{name}-on"));
    }

    // Every medium, front and back.
    if only.is_empty() || only.starts_with("media") {
        let art = own_art();
        for (name, turned, own) in
            [("media-front", 0.0_f32, false), ("media-back", 2.6, false), ("media-own-art", -0.35, true)]
        {
            if !name.contains(only) && only != "media" {
                continue;
            }
            let mut sets = new_sets();
            let mut shown = Vec::new();
            for (n, medium) in Medium::ALL.into_iter().enumerate() {
                let mut text = label(n, "Witty Orbit 77");
                if own {
                    text.art.front = Some(&art);
                }
                let set = media::build(medium, false, &text, 96);
                let set = sets.put(&card.device, &card.queue, &set, false);
                let (column, row) = (n % 5, n / 5);
                let pos = Vec3::new(column as f32 * 0.21 - 0.42 + row as f32 * 0.10, 0.92 - row as f32 * 0.23, 0.0);
                shown.push(carried(set, pos, Quat::from_rotation_y(turned + 0.12) * Quat::from_rotation_x(-0.06)));
            }
            let view = View { eye: Vec3::new(0.0, 0.83, 1.12), to: Vec3::new(0.0, 0.805, 0.0), open: 37.0 };
            take(&card, &mut sets, &view, &shown, folder, name);
            println!("{name}: a medium takes {} bytes on the card", sets.bytes(0));
        }
    }
}
