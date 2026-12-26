//! Draws the television sets to pictures, with no headset, no window and no sound:
//! `cargo run --release -p witty-xr --example tv -- <folder> [<only those whose name has this>] [<level>]`.
//!
//! With `--bake [<only those with this in their name>]` it writes the sets' files instead, which is due after every change to
//! the shape of one.

#[path = "stage/mod.rs"]
mod stage;

use std::path::Path;

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use witty_xr::render::{Behind, Glow, Painter, Targets, World, eyes_at};
use witty_xr::rooms::{self, Kind};
use witty_xr::sets::draw::{Light, Standing};
use witty_xr::sets::probe::Probe;
use witty_xr::sets::{self, Era, Set};
use witty_xr::space::{Fov, Pose};

const SIZE: (u32, u32) = (2800, 2000);

fn bake(only: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("sets");
    for era in Era::ALL.into_iter().filter(|era| era.file().contains(only)) {
        let start = std::time::Instant::now();
        let set = sets::build(era, 220);
        let file = set.pack();
        let levels: Vec<u32> = set.levels.iter().map(|l| (l.clear.1 - l.solid.0) / 3).collect();
        let (points, bytes) = (set.vertices.len(), file.len());
        println!("{}: {points} points, triangles {levels:?}, {bytes} bytes, {:?}", era.name(), start.elapsed());
        std::fs::write(folder.join(format!("{}.set", era.file())), file).expect("a file on the disk");
    }
}

/// How a set is shown in the living room: which, where, how far turned, and from where it is looked at, to where.
struct View {
    name: &'static str,
    era: Era,
    at: Vec3,
    turn: f32,
    eye: Vec3,
    to: Vec3,
    level: usize,
}

/// The sets in the app's own living room, drawn by the app's own painter.
fn living(folder: &Path, only: &str) {
    let corner = Vec3::new(2.10, 0.0, -2.95);
    let view =
        |name, era, eye, level| View { name, era, at: corner, turn: -0.42, eye, to: corner + Vec3::Y * 0.62, level };
    let views = [
        view("living-fifties", Era::Fifties, Vec3::new(0.85, 1.35, -0.75), 0),
        view("living-fifties-far", Era::Fifties, Vec3::new(-0.60, 1.45, 0.55), 1),
        view("living-seventies", Era::Seventies, Vec3::new(0.85, 1.35, -0.75), 0),
        view("living-eighties", Era::Eighties, Vec3::new(0.85, 1.35, -0.75), 0),
        view("living-nineties", Era::Nineties, Vec3::new(0.85, 1.35, -0.75), 0),
        view("living-today", Era::Today, Vec3::new(0.55, 1.35, -0.30), 0),
    ];
    if !views.iter().any(|view| view.name.contains(only)) {
        return;
    }
    let card = stage::Card::new();
    let film = stage::film();
    let picture = card.picture(&film);
    let shine = film.texels.iter().map(|t| t.colour).sum::<Vec3>() / film.texels.len() as f32;
    let room = rooms::load(Kind::Living, false);
    let lamps = 1.0;
    let mut painter = Painter::new(&card.device, &card.queue);
    for view in views.iter().filter(|view| view.name.contains(only)) {
        let start = std::time::Instant::now();
        let probe = Probe::in_room(&room, view.at + Vec3::new(-0.15, 0.80, 0.45), lamps);
        println!("{}: what is around took {:?}", view.name, start.elapsed());
        let set = Set::load(view.era).expect("a set in the program");
        let sets = painter.sets(&card.device, &card.queue);
        sets.surround(&card.device, &card.queue, &probe);
        let set = sets.put(&card.device, &card.queue, &set, false);
        let light = Light {
            // The floor lamp beside the sofa.
            lamp: Vec3::new(2.15, 1.53, 0.62),
            colour: Vec3::new(1.0, 0.60, 0.29) * 3.2,
            size: 0.30,
            dark: 0.60,
            over: view.at + Vec3::Y * 0.6,
            reach: 1.05,
            around: 1.0,
            whole: 1.0,
            time: 0.0,
        };
        let standing = Standing {
            set,
            place: Mat4::from_translation(view.at) * Mat4::from_rotation_y(view.turn),
            remote: false,
            level: view.level,
            moved: Vec::new(),
            picture: Some(picture.clone()),
            shine: if view.era.tube_is_grey() { Vec3::splat(shine.element_sum() / 3.0) } else { shine } * 0.5,
            on: 0.5,
            film: 1.0,
            snow: 0.0,
            bars: 0.0,
            open: 1.0,
            dot: 0.0,
            grey: 0.0,
            levels: Vec2::ZERO,
            channel: None,
            dip: None,
            shade: 1.0,
        };
        painter.stand(Some((light, vec![standing])));
        let way = (view.to - view.eye).normalize();
        let turn = Quat::from_euler(EulerRot::YXZ, (-way.x).atan2(-way.z), way.y.asin(), 0.0);
        let eyes = eyes_at(
            Pose::new(view.eye, turn),
            Fov::even(if view.level == 0 { 0.62 } else { 0.95 }, SIZE.0 as f32 / SIZE.1 as f32),
        );
        let world = World {
            behind: Behind::Room(Kind::Living),
            room: Mat4::IDENTITY,
            lamps,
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
        card.shoot(folder, view.name, SIZE, |encoder, target| {
            painter.draw(
                &card.device,
                &card.queue,
                encoder,
                &Targets { eyes: [target; 2], size: SIZE, flat: true },
                &eyes,
                &world,
            );
            painter.is_ready()
        });
        println!("{}: {:?} with the room", view.name, painter.cost());
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let word = |k: usize| words.get(k).map_or("", String::as_str);
    if word(0) == "--bake" {
        return bake(word(1));
    }
    let folder = Path::new(if words.is_empty() { "tv-look" } else { word(0) });
    std::fs::create_dir_all(folder).expect("the folder");
    if !word(1).starts_with("living") {
        stage::look(folder, word(1), word(2).parse().unwrap_or(0));
    }
    living(folder, word(1));
}
