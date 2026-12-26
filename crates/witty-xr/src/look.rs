//! Draws what the eyes would see to pictures, with no headset: `--look <folder> [files…]`. The app, the room and the hands are
//! the real ones; only the head and the hands are made up. Nothing is heard.
//!
//! With `WITTY_DATA` naming a folder that is signed in to a server, `WITTY_SHOW` may list `wittymedia:` links, parted by
//! spaces, to look at its pages: `wittymedia://route/%2F` is home, `wittymedia://item/<id>` a title's page and
//! `wittymedia://play/<id>` the player, which is left again unless the link is written `stay:wittymedia://play/<id>`.
//! Between links, `press:<name>` presses what a screen reader calls that (with `_` for a space) and `wait:<seconds>`
//! lets time go by and `trigger` pulls the right hand's trigger; each draws a picture. Every picture of the app's panel says how high its smallest words are.

use std::path::{Path, PathBuf};
use std::time::Duration;

use glam::{Quat, Vec3};
use witty_client::host;
use witty_shell::hosted::Hosted;
use witty_shell::{App as _, Event};

use crate::board::Kit;
use crate::cinema::EYE;
use crate::hands::{Hand, Input};
use crate::menu::Tab;
use crate::prefs::{Place, Prefs};
use crate::render::{DEPTH, Painter, TARGET, Targets, eyes_at};
use crate::rooms::Kind;
use crate::sheet::Plain;
use crate::space::{Fov, Pose};
use crate::stage::{Can, Stage};

/// One eye's picture: what is seen of a headset at once.
const SIZE: (u32, u32) = (1600, 1200);
const HIGH: f32 = 1.45;
const DT: f32 = 1.0 / 72.0;

struct Looking {
    device: wgpu::Device,
    queue: wgpu::Queue,
    painter: Painter,
    stage: Stage,
    folder: PathBuf,
    input: Input,
    head: Pose,
}

mod budget;

pub use budget::{Row, measure, table};

fn hand(left: bool, at: Vec3, to: Vec3) -> Hand {
    let along = (to - at).normalize();
    let turn = Quat::from_rotation_y((-along.x).atan2(-along.z)) * Quat::from_rotation_x(along.y.asin());
    let _ = left;
    Hand {
        aim: Some(Pose::new(at, turn)),
        grip: Some(Pose::new(at - along * 0.05, turn)),
        select: 0.0,
        squeeze: 0.0,
        stick: glam::Vec2::ZERO,
        stick_in: false,
        first: false,
        second: false,
        menu: false,
        joints: None,
        mouse: false,
    }
}

impl Looking {
    fn frame(&mut self) -> Result<(), String> {
        let out = self.stage.step(&self.input, Some(self.head), DT);
        drop(out);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut kit = Kit { device: &self.device, queue: &self.queue, encoder: &mut encoder, sheets: &mut Plain };
        let drawn = self.stage.draw(&mut kit, DT);
        self.queue.submit([encoder.finish()]);
        self.stage.sent();
        let _ = self.device.poll(wgpu::PollType::Poll);
        drawn
    }

    /// Lets this much time go by.
    fn wait(&mut self, seconds: f32) -> Result<(), String> {
        for _ in 0..(seconds / DT) as usize {
            self.frame()?;
            std::thread::sleep(Duration::from_secs_f32(DT));
        }
        Ok(())
    }

    /// What the left eye sees, or both beside each other.
    fn take(&mut self, name: &str, both: bool) -> Result<(), String> {
        let extent = wgpu::Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 };
        let make = |format, usage| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("look"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let pictures = [make(TARGET, usage), make(TARGET, usage)];
        let _ = DEPTH;
        let views = pictures.each_ref().map(|picture| picture.create_view(&Default::default()));
        let fov = Fov::even(HIGH, SIZE.0 as f32 / SIZE.1 as f32);
        let eyes = eyes_at(self.stage.base().inverse().then(&self.head), fov);
        self.stage.hand_over(&mut self.painter, &self.device, &self.queue);
        let seen = self.stage.seen();
        let row = (SIZE.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffers = [0, 1].map(|_| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(row * SIZE.1),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        // Twice, as a room that is made on another thread may not be there the first time.
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let targets = Targets { eyes: [&views[0], &views[1]], size: SIZE, flat: true };
        self.painter.draw(&self.device, &self.queue, &mut encoder, &targets, &eyes, &seen.world());
        for (picture, buffer) in pictures.iter().zip(&buffers) {
            encoder.copy_texture_to_buffer(
                picture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
                },
                extent,
            );
        }
        self.queue.submit([encoder.finish()]);
        let count = if both { 2 } else { 1 };
        let mut out = image::RgbaImage::new(SIZE.0 * count, SIZE.1);
        for (eye, buffer) in buffers.iter().take(count as usize).enumerate() {
            buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|error| error.to_string())?;
            let bytes = buffer.slice(..).get_mapped_range().map_err(|error| error.to_string())?;
            for (y, line) in bytes.chunks(row as usize).enumerate() {
                for (x, pixel) in line[..SIZE.0 as usize * 4].chunks(4).enumerate() {
                    let pixel = image::Rgba([pixel[0], pixel[1], pixel[2], 255]);
                    out.put_pixel(x as u32 + eye as u32 * SIZE.0, y as u32, pixel);
                }
            }
        }
        if let Some(scene) = self.stage.hosted.scene() {
            let degrees = self.stage.prefs.panel / self.stage.hosted.viewport().size.0;
            let sizes = scene.nodes.iter().filter_map(|node| match &node.paint {
                witty_scene::Paint::Text { style, text } if text.chars().count() > 2 => Some(style.size),
                _ => None,
            });
            if let Some(size) = sizes.min_by(f32::total_cmp) {
                println!("{name}: the app's smallest words are {:.2} degrees high", size * 1.3 * degrees);
            }
        }
        let path = self.folder.join(format!("{name}.png"));
        out.save(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        println!("{}", path.display());
        Ok(())
    }

    /// Draws the room until it is there: rooms are made away from the frame.
    fn settle(&mut self) -> Result<(), String> {
        self.wait(1.2)?;
        self.take_nothing();
        for _ in 0..200 {
            if self.painter.is_ready() {
                break;
            }
            self.take_nothing();
            std::thread::sleep(Duration::from_millis(50));
        }
        self.wait(0.2)
    }

    /// Until the set that was asked for stands there, lit.
    fn stand(&mut self) -> Result<(), String> {
        self.stage.tv_stand_in(640, 480, demo_frame().2, "7");
        for _ in 0..600 {
            self.take_nothing();
            self.wait(0.1)?;
            if self.stage.tv_ready() {
                break;
            }
        }
        self.wait(3.0)
    }

    fn take_nothing(&mut self) {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 16, height: 16, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        self.stage.hand_over(&mut self.painter, &self.device, &self.queue);
        let seen = self.stage.seen();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let targets = Targets { eyes: [&view, &view], size: (16, 16), flat: true };
        let eyes = eyes_at(self.head, Fov::even(HIGH, 1.0));
        self.painter.draw(&self.device, &self.queue, &mut encoder, &targets, &eyes, &seen.world());
        self.queue.submit([encoder.finish()]);
    }

    /// Looks at what a link opens: a page once it has arrived; a playing title with its controls and without; a song
    /// with its visualizer too, after the calm choice at the app's question about flashing.
    fn show(&mut self, name: &str, link: &str) -> Result<(), String> {
        let (link, stay) = link.strip_prefix("stay:").map_or((link, false), |link| (link, true));
        if !self.stage.hosted.app_mut().open_link(link) {
            return Err(format!("{link} isn't a link the app opens."));
        }
        self.stage.hosted.redraw();
        self.wait(4.0)?;
        self.settle()?;
        self.take(name, false)?;
        if !link.starts_with("wittymedia://play/") {
            return Ok(());
        }
        if self.stage.hosted.app_mut().show_visualizer() {
            self.wait(3.0)?;
            self.take(&format!("{name}-flashing-question"), false)?;
            self.stage.accept_calm();
            self.wait(5.0)?;
            self.take(&format!("{name}-visualizer"), true)?;
        } else {
            self.wait(8.0)?;
            self.take(&format!("{name}-playing"), true)?;
            // Over a film with nothing on it, a press of the trigger brings the controls.
            self.trigger(1.0)?;
            self.trigger(0.0)?;
            self.wait(0.5)?;
            self.take(&format!("{name}-controls"), false)?;
        }
        if stay {
            return Ok(());
        }
        // Out of the player, so that the next link starts from a page.
        self.stage.back();
        self.wait(1.0)
    }

    fn trigger(&mut self, down: f32) -> Result<(), String> {
        if let Some(hand) = &mut self.input.hands[1] {
            hand.select = down;
        }
        self.wait(0.1)
    }

    /// Presses what is called these words on the app's panel, or else the first thing whose name starts with them.
    fn press(&mut self, words: &str) -> bool {
        let found = self.stage.hosted.scene().and_then(|scene| {
            let named = |node: &&witty_scene::Node, whole: bool| {
                let label = node.access.as_ref().map(|access| access.label.as_str());
                node.action.is_some()
                    && label.is_some_and(|label| if whole { label == words } else { label.starts_with(words) })
            };
            // One called just that comes before one that only begins so.
            let whole = scene.nodes.iter().find(|node| named(node, true));
            whole.or_else(|| scene.nodes.iter().find(|node| named(node, false))).and_then(|node| node.action.clone())
        });
        let Some(action) = found else {
            println!("Nothing on the panel is called {words:?}.");
            return false;
        };
        self.stage.hosted.app_mut().act(action, &mut witty_shell::Ask::default());
        self.stage.hosted.refresh();
        true
    }

    fn prefs(&mut self, change: impl FnOnce(&mut Prefs)) {
        change(&mut self.stage.prefs);
    }
}

/// Our own drawing of an evening by the water, for the set's glass: there is no server here to send a channel.
fn demo_frame() -> (u32, u32, Vec<u8>) {
    const WIDE: u32 = 640;
    const HIGH: u32 = 480;
    let mut rgba = Vec::with_capacity((WIDE * HIGH * 4) as usize);
    for row in 0..HIGH {
        for column in 0..WIDE {
            let (x, y) = (column as f32 / WIDE as f32, row as f32 / HIGH as f32);
            let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0));
            let mut colour = mix([52.0, 96.0, 168.0], [250.0, 176.0, 104.0], y / 0.62);
            if ((x - 0.70) * 1.333).hypot(y - 0.34) < 0.105 {
                colour = [255.0, 236.0, 172.0];
            }
            if y > 0.52 - 0.10 * (x * 6.0 + 0.4).sin() - 0.03 * (x * 17.0).sin() {
                colour = [96.0, 70.0, 112.0];
            }
            if y > 0.60 - 0.07 * (x * 4.0 + 2.6).sin() - 0.015 * (x * 29.0).sin() {
                colour = [44.0, 84.0, 62.0];
            }
            if y > 0.68 {
                colour = mix([222.0, 146.0, 96.0], [22.0, 54.0, 96.0], (y - 0.68) / 0.30);
                if (y * 150.0 + (x * 23.0).sin() * 4.0).sin() > 0.82 && (x - 0.70).abs() < 0.06 + (y - 0.68) * 0.3 {
                    colour = [255.0, 214.0, 140.0];
                }
            }
            // A sailing boat.
            if (0.45..0.74).contains(&y) && x < 0.32 && x > 0.32 - (y - 0.45) * 0.45
                || (0.52..0.74).contains(&y) && x > 0.34 && x < 0.34 + (y - 0.52) * 0.40
            {
                colour = [250.0, 246.0, 232.0];
            }
            if (0.76..0.80).contains(&y) && (x - 0.31).abs() < 0.11 - (y - 0.76) {
                colour = [150.0, 48.0, 40.0];
            }
            rgba.extend([colour[0] as u8, colour[1] as u8, colour[2] as u8, 255]);
        }
    }
    (WIDE, HIGH, rgba)
}

/// A title page of our own, with a button that plays.
const DEMO_PAGE: &str = r#"{"version": 9, "page": {"id": "detail", "kind": "detail", "title": "Harbor at Dusk"},
"root": {"type": "Page", "id": "page", "children": [{"type": "DetailHeader", "id": "header", "props": {
"title": "Harbor at Dusk", "kind": "movie", "tagline": "A boat, a sunset and the tide.",
"overview": "A small sailing boat crosses the bay as the sun goes down behind the hills.",
"facts": [{"id": "year", "value": "2026"}, {"id": "runtime", "value": "1 hr 20 min"}],
"actions": [{"id": "play", "label": "Play", "icon": "play", "primary": true,
"action": {"type": "play", "item": "1", "params": {"resume": false}}}]}}]}}"#;

/// Each set where it first comes to stand, seen from the seat and then looked at with its remote in the hand; one with
/// static, one in calm mode after the same choice, and one in the night room.
fn television(look: &mut Looking) -> Result<(), String> {
    use crate::tv::Reception;
    let hands = look.input.hands.clone();
    look.stage.open_menu(Tab::Tv);
    look.settle()?;
    look.take("11-tv-menu", false)?;
    look.stage.back();
    // The window beside an empty set, and with something cast: the set says how, the window has the button.
    for (name, cast) in [("empty", None), ("cast", Some("Harbor at Dusk"))] {
        // Turned a little to the window, with no hands in the way of either.
        look.head = Pose::new(EYE, Quat::from_rotation_y(0.28));
        look.input.hands = Default::default();
        look.prefs(|prefs| {
            (prefs.room, prefs.calm) = (Kind::Living, true);
            (prefs.tv.stands, prefs.tv.era, prefs.tv.reception) = (true, crate::sets::Era::Seventies, Reception::Clean);
        });
        look.settle()?;
        look.stage.show_demo_page(DEMO_PAGE, cast);
        if cast.is_some() {
            let (wide, high, frame) = demo_frame();
            look.stage.tv_stand_in(wide, high, frame, "7");
        }
        look.settle()?;
        look.take_nothing();
        look.wait(5.0)?;
        look.take(&format!("11-tv-window-{name}"), false)?;
    }
    let mut views: Vec<(String, crate::sets::Era, Kind, bool, Reception)> = crate::sets::Era::ALL
        .into_iter()
        .map(|era| (era.file().to_owned(), era, Kind::Living, true, Reception::Static))
        .collect();
    let early = crate::sets::Era::Seventies;
    views.push(("static".into(), early, Kind::Living, false, Reception::Static));
    views.push(("calm".into(), early, Kind::Living, true, Reception::Static));
    views.push(("night".into(), early, Kind::Night, true, Reception::Clean));
    for (name, era, room, calm, reception) in views {
        look.head = Pose::new(EYE, Quat::IDENTITY);
        look.input.hands = hands.clone();
        look.prefs(|prefs| {
            (prefs.room, prefs.calm) = (room, calm);
            (prefs.tv.stands, prefs.tv.era, prefs.tv.reception) = (true, era, reception);
        });
        let (wide, high, frame) = demo_frame();
        look.stage.tv_stand_in(wide, high, frame.clone(), "7");
        look.settle()?;
        look.take_nothing();
        look.wait(5.0)?;
        look.stage.tv_stand_in(wide, high, frame, "7");
        look.wait(0.8)?;
        look.take(&format!("11-tv-{name}-seat"), false)?;
        look.stage.hide_panel(true);
        let spot = look.stage.prefs.tv.spot(crate::render::Behind::Room(room));
        let at = crate::cinema::room(&look.stage.prefs).point(Vec3::new(spot.x, 0.0, spot.z));
        let to = Vec3::new(at.x, at.y + 0.62, at.z) - EYE;
        let turn = Quat::from_rotation_y((-to.x).atan2(-to.z)) * Quat::from_rotation_x((to.y / to.length()).asin());
        look.head = Pose::new(EYE, turn);
        // The remote where it is looked at: low, to the left, before the set.
        let point = |v: Vec3| look.head.point(v);
        let left = hand(true, point(Vec3::new(-0.15, -0.17, -0.40)), point(Vec3::new(-0.45, -0.05, -1.4)));
        look.input.hands = [Some(left), None];
        look.wait(0.6)?;
        look.stage.tv_stand_in(wide, high, demo_frame().2, "7");
        look.wait(0.8)?;
        look.take(&format!("11-tv-{name}"), false)?;
        look.stage.hide_panel(false);
    }
    look.input.hands = hands;
    look.head = Pose::new(EYE, Quat::IDENTITY);
    look.prefs(|prefs| (prefs.tv.stands, prefs.calm, prefs.room) = (false, true, Kind::Living));
    look.wait(0.5)
}

const DEMO_HOME: &str = r#"{"continue": [{"item": {"id": "1", "title": "Harbor Run", "console": "gba"}, "lastPlayed": 100,
"save": {"slot": 0}}, {"item": {"id": "2", "title": "Paper Knight", "console": "nes"}, "lastPlayed": 90},
{"item": {"id": "3", "title": "Comet Post", "console": "ps1"}, "lastPlayed": 80}],
"recent": [{"id": "4", "title": "Night Gardener", "console": "gb"}, {"id": "5", "title": "Tin Robot", "console": "snes"},
{"id": "6", "title": "Moth Racer", "console": "gba"}, {"id": "7", "title": "Star Tide", "console": "ps1"}],
"favourites": [], "shelves": []}"#;
const DEMO_CONSOLES: &str = r#"[{"id": "gba", "short": "GBA", "name": "Wide handheld", "ready": true, "totalGames": 12, "media": "pocket"},
{"id": "nes", "short": "NES", "name": "Eight bit", "ready": true, "totalGames": 30, "media": "cart"},
{"id": "ps1", "short": "PS1", "name": "First disc", "ready": true, "totalGames": 8, "media": "disc"},
{"id": "n64", "short": "N64", "name": "Sixty-four", "ready": false, "totalGames": 4, "media": "cart"}]"#;

/// The set's knobs and remote keys at work, and WittyPlay's world on the window, each from the seat.
fn controls_and_world(look: &mut Looking) -> Result<(), String> {
    use crate::sets::Era;
    use crate::tv::{Deed, Knob, Reception};
    look.settle()?;
    look.stage.show_demo_world(DEMO_HOME, DEMO_CONSOLES);
    look.input.hands[0] = None;
    look.wait(2.0)?;
    look.settle()?;
    look.take("world-home", false)?;
    let room = Kind::Living;
    let see = |look: &mut Looking, name: &str, era: Era, deeds: &[Deed], behind: bool| -> Result<(), String> {
        look.prefs(|prefs| {
            (prefs.room, prefs.calm) = (room, true);
            (prefs.tv.stands, prefs.tv.era, prefs.tv.reception) = (true, era, Reception::Clean);
        });
        look.stage.hide_panel(true);
        look.input.hands = Default::default();
        look.head = Pose::new(EYE, Quat::IDENTITY);
        look.stage.tv_stand_in(640, 480, demo_frame().2, "7");
        look.settle()?;
        // It is made away from the frame, and is there once the painter has it.
        for _ in 0..300 {
            look.take_nothing();
            look.wait(0.2)?;
            if look.stage.tv_ready() {
                break;
            }
        }
        look.wait(3.0)?;
        for deed in deeds {
            look.stage.tv_work(*deed);
        }
        let spot = look.stage.prefs.tv.spot(crate::render::Behind::Room(room));
        let set = crate::cinema::room(&look.stage.prefs).then(&spot.pose(0.0));
        let size = look.stage.prefs.tv.scale();
        // From the seat; for the knobs on the back, from a step behind it, as who walks round the set sees it.
        let eye = if behind { set.point(Vec3::new(0.25, 0.0, -0.9) * size).with_y(EYE.y) } else { EYE };
        let to = set.point(Vec3::new(0.0, 0.55, 0.0) * size) - eye;
        let turn = Quat::from_rotation_y((-to.x).atan2(-to.z)) * Quat::from_rotation_x((to.y / to.length()).asin());
        look.head = Pose::new(eye, turn);
        let low = |v: Vec3| look.head.point(v);
        let knob = if behind { Vec3::new(0.081, 0.348, -0.205) } else { Vec3::new(-0.027, 0.2903, 0.196) };
        let at = low(Vec3::new(0.2, -0.3, -0.35));
        let pointing = hand(false, at, set.point(knob * size));
        let left = hand(true, low(Vec3::new(-0.13, -0.16, -0.38)), low(Vec3::new(-0.4, -0.05, -1.4)));
        look.input.hands = [Some(left), (era == Era::Fifties).then_some(pointing)];
        look.wait(0.8)?;
        look.stage.tv_stand_in(640, 480, demo_frame().2, "7");
        look.wait(0.4)?;
        look.take(name, false)?;
        look.stage.hide_panel(false);
        // Stood anew for the next, so that its knobs are at rest.
        look.prefs(|prefs| prefs.tv.stands = false);
        look.wait(0.3)
    };
    let knob = |knob, by| Deed::Knob(knob, by);
    see(look, "set-1950s-front", Era::Fifties, &[knob(Knob::Contrast, 2)], false)?;
    see(look, "set-1950s-focus", Era::Fifties, &[knob(Knob::Focus, 3)], false)?;
    see(look, "set-1950s-back", Era::Fifties, &[knob(Knob::VerticalHold, 2)], true)?;
    see(look, "set-1950s-height", Era::Fifties, &[knob(Knob::Height, -3)], false)?;
    see(look, "set-1970s-tint", Era::Seventies, &[knob(Knob::Tint, -4)], false)?;
    see(look, "remote-1990s", Era::Nineties, &[], false)?;
    Ok(())
}

/// Each set with its remote: close by in the hand, on the set where it was put down, and on what the room has.
fn remotes(look: &mut Looking) -> Result<(), String> {
    use crate::sets::Era;
    use crate::tv::Reception;
    look.stage.hide_panel(true);
    for era in Era::ALL {
        look.prefs(|prefs| {
            (prefs.room, prefs.calm) = (Kind::Living, true);
            (prefs.tv.stands, prefs.tv.era, prefs.tv.reception) = (true, era, Reception::Clean);
            (prefs.tv.remote, prefs.tv.rest) = (true, None);
        });
        look.input.hands = Default::default();
        look.head = Pose::new(EYE, Quat::IDENTITY);
        look.stand()?;
        let name = era.file();
        let spot = look.stage.prefs.tv.spot(crate::render::Behind::Room(Kind::Living));
        let set = crate::cinema::room(&look.stage.prefs).then(&spot.pose(0.0));
        let gaze = |eye: Vec3, to: Vec3| {
            let to = to - eye;
            let turn = Quat::from_rotation_y((-to.x).atan2(-to.z)) * Quat::from_rotation_x((to.y / to.length()).asin());
            Pose::new(eye, turn)
        };
        // In the hand, looked at as who looks for a key.
        let at = EYE + Vec3::new(-0.10, -0.30, -0.28);
        look.input.hands = [Some(hand(true, at, at + Vec3::new(0.25, -0.05, -1.0))), None];
        look.wait(0.5)?;
        if let Some(pose) = look.stage.tv_remote() {
            look.head = gaze(pose.at + Vec3::new(0.02, 0.17, 0.12), pose.at);
            look.wait(0.3)?;
            look.take(&format!("13-{name}-hand"), false)?;
        }
        // Put down where it lies when nobody chose a place, and pointed at.
        look.prefs(|prefs| (prefs.tv.remote, prefs.tv.rest) = (false, None));
        look.wait(1.0)?;
        if let Some(pose) = look.stage.tv_remote() {
            let from = EYE + Vec3::new(0.2, -0.3, -0.35);
            look.input.hands = [None, Some(hand(false, from, pose.at))];
            look.head = gaze(EYE.lerp(pose.at, 0.35) + Vec3::Y * 0.15, pose.at);
            look.wait(0.5)?;
            look.take(&format!("13-{name}-lies"), false)?;
        }
        // The set from close by, where its controls are read.
        look.input.hands = Default::default();
        let size = look.stage.prefs.tv.scale();
        look.head = gaze(set.point(Vec3::new(0.15, 0.80, 1.0) * size), set.point(Vec3::new(0.02, 0.62, 0.1) * size));
        look.stage.tv_stand_in(640, 480, demo_frame().2, "7");
        look.wait(0.8)?;
        look.take(&format!("13-{name}-near"), false)?;
        look.prefs(|prefs| prefs.tv.stands = false);
        look.wait(0.3)?;
    }
    // The highest console beside the set, from the seat: the picture stays in sight.
    look.stage.console_demo(demo_games());
    look.prefs(|prefs| {
        (prefs.tv.stands, prefs.tv.era) = (true, Era::Seventies);
        prefs.console = Some(crate::consoles::Model::Cabinet.file().to_owned());
    });
    look.head = Pose::new(EYE, Quat::from_rotation_y(-0.30) * Quat::from_rotation_x(-0.15));
    look.stand()?;
    for _ in 0..300 {
        if look.stage.console_place().is_some() {
            break;
        }
        look.wait(0.1)?;
    }
    look.wait(1.0)?;
    look.take("13-cabinet-seat", false)?;
    look.stage.hide_panel(false);
    Ok(())
}

/// Made-up games, some of each thing a game comes on.
fn demo_games() -> Vec<witty_client::ShelfGame> {
    let titles = ["Star Tide", "Moth Racer", "Harbor Run", "Paper Knight", "Night Gardener", "Comet Post", "Tin Robot"];
    let forms = ["cartridge", "cartridge-wide", "floppy", "disc", "card", "marquee"];
    let mut games = Vec::new();
    for form in forms {
        for (at, title) in titles.iter().enumerate() {
            let id = format!("{form}{at}");
            games.push(witty_client::ShelfGame { id, title: (*title).into(), form: form.into(), ..Default::default() });
        }
    }
    games
}

/// Our own drawing of a game of ledges and coins, for the set's glass.
fn demo_game() -> (u32, u32, Vec<u8>) {
    const WIDE: u32 = 320;
    const HIGH: u32 = 240;
    let mut rgba = Vec::with_capacity((WIDE * HIGH * 4) as usize);
    for row in 0..HIGH {
        for column in 0..WIDE {
            let (x, y) = (column as i32, row as i32);
            let within = |left: i32, top: i32, wide: i32, high: i32| {
                (left..left + wide).contains(&x) && (top..top + high).contains(&y)
            };
            let mut colour = [24, 30, 66];
            if (x * 7 + y * 13) % 211 == 0 && y < 150 {
                colour = [200, 210, 255];
            }
            if [(20, 180, 90), (140, 140, 70), (230, 100, 80)].iter().any(|&(l, t, w)| within(l, t, w, 12)) || y >= 214
            {
                colour = if (x / 8 + y / 6) % 2 == 0 { [86, 168, 96] } else { [62, 132, 78] };
            }
            for (cx, cy) in [(50, 160), (75, 160), (165, 120), (260, 80), (285, 80)] {
                if (x - cx).pow(2) + (y - cy).pow(2) <= 36 {
                    colour = [250, 204, 70];
                }
            }
            if within(104, 190, 18, 24) {
                colour = if y < 198 { [244, 214, 176] } else { [222, 84, 72] };
            }
            rgba.extend([colour[0], colour[1], colour[2], 255]);
        }
    }
    (WIDE, HIGH, rgba)
}

/// Each console beside the set: the room from the seat, then the table close by with a game put in.
fn console_pictures(look: &mut Looking) -> Result<(), String> {
    use crate::consoles::Model;
    let hands = look.input.hands.clone();
    look.input.hands = Default::default();
    look.stage.console_demo(demo_games());
    let rooms = [("living", Kind::Living), ("night", Kind::Night)];
    for (at, model) in Model::ALL.into_iter().enumerate() {
        for (room_name, room) in rooms {
            // Both rooms for two of them, the living room for the rest.
            if room == Kind::Night && at != 0 && model != Model::Today {
                continue;
            }
            look.head = Pose::new(EYE, Quat::IDENTITY);
            look.prefs(|prefs| {
                (prefs.room, prefs.calm) = (room, true);
                (prefs.tv.stands, prefs.tv.era) = (true, crate::sets::Era::Seventies);
                prefs.console = Some(model.file().to_owned());
            });
            look.settle()?;
            for _ in 0..600 {
                if look.stage.console_place().is_some() {
                    break;
                }
                look.wait(0.1)?;
            }
            let name = format!("{room_name}-{}", model.file());
            // Between the window and the set, a little down to the table.
            look.head = Pose::new(EYE, Quat::from_rotation_y(-0.30) * Quat::from_rotation_x(-0.20));
            look.wait(1.0)?;
            look.take(&format!("12-{name}-seat"), false)?;
            look.stage.console_put(0);
            look.wait(3.5)?;
            let (wide, high, frame) = demo_game();
            look.stage.tv_stand_in(wide, high, frame.clone(), "");
            look.wait(1.5)?;
            look.take(&format!("12-{name}-playing"), false)?;
            let Some(table) = look.stage.console_place() else { continue };
            look.stage.hide_panel(true);
            // From a step before the table, looking down at it.
            let eye = table + Vec3::new((EYE.x - table.x) * 0.45, 1.15 - table.y, (EYE.z - table.z) * 0.45);
            let to = table + Vec3::Y * 0.55 - eye;
            let turn = Quat::from_rotation_y((-to.x).atan2(-to.z)) * Quat::from_rotation_x((to.y / to.length()).asin());
            look.head = Pose::new(eye, turn);
            look.wait(0.6)?;
            look.take(&format!("12-{name}-close"), false)?;
            look.stage.hide_panel(false);
        }
    }
    look.head = Pose::new(EYE, Quat::IDENTITY);
    look.prefs(|prefs| prefs.room = Kind::Living);
    look.wait(1.0)?;
    look.stage.open_menu(Tab::Games);
    look.settle()?;
    look.take("12-games-menu", false)?;
    look.stage.back();
    look.prefs(|prefs| (prefs.tv.stands, prefs.console) = (false, None));
    look.input.hands = hands;
    look.wait(0.5)
}

/// The app and its room with no headset, with `folder/kept` for what it keeps.
fn new_looking(folder: &Path, density: f32) -> Result<Looking, String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).map_err(|e| e.to_string())?;
    println!("Drawn on {}", adapter.get_info().name);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .map_err(|error| error.to_string())?;
    // Kept apart from the app's own folder, and gone before each look; or a folder that is given, to be signed in to a
    // made-up server.
    let kept = match std::env::var_os("WITTY_DATA") {
        Some(given) => given.into(),
        None => {
            let kept = folder.join("kept");
            let _ = std::fs::remove_dir_all(&kept);
            std::fs::create_dir_all(&kept).map_err(|error| error.to_string())?;
            kept
        }
    };
    let hosted = Hosted::new(Stage::viewport(), || {}, |waker| host::silent(&waker, Some(kept.clone())));
    let can = Can { real: true, rates: vec![72, 90, 120], language: "en".into(), film: 4096, eyes: false, density };
    let stage = Stage::new(hosted, Some(kept), can);
    let head = Pose::new(EYE, Quat::IDENTITY);
    let painter = Painter::new(&device, &queue);
    Ok(Looking { device, queue, painter, stage, folder: folder.to_owned(), input: Input::default(), head })
}

pub fn run(folder: &Path, films: Vec<PathBuf>) -> Result<(), String> {
    let mut look = new_looking(folder, crate::stage::QUEST_DENSITY)?;
    let right = Vec3::new(0.22, 0.85, -0.35);
    look.input.hands = [
        Some(hand(true, Vec3::new(-0.25, 0.8, -0.3), Vec3::new(-0.5, 0.6, -1.6))),
        Some(hand(false, right, Vec3::new(0.2, 1.2, -1.9))),
    ];
    // Only the set's controls and WittyPlay's world, from the seat. `WITTY_PLAY` asks for them.
    if std::env::var_os("WITTY_PLAY").is_some() {
        look.stage.back();
        return controls_and_world(&mut look);
    }
    // Only the sets and their remotes. `WITTY_REMOTES` asks for them.
    if std::env::var_os("WITTY_REMOTES").is_some() {
        look.stage.back();
        return remotes(&mut look);
    }
    look.settle()?;
    look.take("01-first-steps", false)?;
    look.stage.back();
    for (name, room) in [("theatre", Kind::Theatre), ("living", Kind::Living), ("night", Kind::Night)] {
        look.prefs(|prefs| prefs.room = room);
        look.settle()?;
        look.take(&format!("02-{name}"), name == "living")?;
    }
    look.head = Pose::new(EYE, Quat::from_rotation_y(1.2));
    look.wait(0.1)?;
    look.take("03-night-aside", false)?;
    look.head = Pose::new(EYE, Quat::IDENTITY);
    look.prefs(|prefs| prefs.room = Kind::Living);
    for tab in Tab::ALL {
        look.stage.open_menu(tab);
        look.settle()?;
        look.take(&format!("04-menu-{}", tab.words().to_lowercase()), false)?;
    }
    look.stage.back();
    // The first field of the page for an address.
    look.stage.choose();
    look.settle()?;
    look.stage.type_first();
    look.settle()?;
    look.take("05-keyboard", false)?;
    look.stage.back();
    look.prefs(|prefs| prefs.place = Place::Real);
    look.settle()?;
    look.take("06-real-room", false)?;
    look.prefs(|prefs| prefs.place = Place::Room);
    // The television, in each of its times. `WITTY_TV` asks for it.
    if std::env::var_os("WITTY_TV").is_some() {
        television(&mut look)?;
    }
    // The consoles beside it. `WITTY_CONSOLES` asks for them.
    if std::env::var_os("WITTY_CONSOLES").is_some() {
        console_pictures(&mut look)?;
    }
    let links = std::env::var("WITTY_SHOW").unwrap_or_default();
    for (at, link) in links.split_whitespace().enumerate() {
        let name = format!("10-{at}");
        let waited = if let Some(words) = link.strip_prefix("press:") {
            if !look.press(&words.replace('_', " ")) {
                continue;
            }
            4.0
        } else if link == "trigger" {
            // Over a film with nothing on it, this brings the controls.
            look.trigger(1.0)?;
            look.trigger(0.0)?;
            0.5
        } else if let Some(seconds) = link.strip_prefix("wait:") {
            seconds.parse().map_err(|_| format!("{link} isn't a number of seconds."))?
        } else {
            look.show(&name, link)?;
            continue;
        };
        look.wait(waited)?;
        look.settle()?;
        look.take(&name, false)?;
    }
    let mut films =
        films.iter().map(|film| std::fs::canonicalize(film).map_err(|error| format!("{}: {error}", film.display())));
    let Some(film) = films.next().transpose()? else { return Ok(()) };
    look.stage.hosted.tell(Event::FilesOpened(vec![film]));
    for (name, room) in [("theatre", Kind::Theatre), ("living", Kind::Living), ("night", Kind::Night)] {
        look.prefs(|prefs| prefs.room = room);
        look.wait(1.5)?;
        look.settle()?;
        look.take(&format!("07-film-{name}"), true)?;
    }
    look.head = Pose::new(EYE, Quat::from_rotation_y(0.9) * Quat::from_rotation_x(0.2));
    look.wait(0.2)?;
    look.take("08-film-aside", false)?;
    look.head = Pose::new(EYE, Quat::IDENTITY);
    for (at, film) in films.enumerate() {
        let film = film?;
        let heard = film.extension().is_some_and(|kind| kind == "flac" || kind == "mp3" || kind == "opus");
        look.stage.hosted.tell(Event::FilesOpened(vec![film]));
        look.wait(3.0)?;
        look.take(&format!("09-{at}"), true)?;
        // A song is seen with its visualizer.
        if heard {
            let shown = look.stage.hosted.app_mut().show_visualizer();
            println!("visualizer: {shown}");
            look.wait(3.0)?;
            // The app asks about flashing first; look with the calm choice.
            look.stage.accept_calm();
            look.wait(1.0)?;
            look.take(&format!("09-{at}-visualizer-chosen"), false)?;
            look.wait(4.0)?;
            look.take(&format!("09-{at}-visualizer"), true)?;
            look.head = Pose::new(EYE, Quat::from_rotation_y(1.0) * Quat::from_rotation_x(0.2));
            look.wait(0.5)?;
            look.take(&format!("09-{at}-visualizer-aside"), false)?;
            look.head = Pose::new(EYE, Quat::IDENTITY);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Skipped where there is no graphics card to ask.
    #[test]
    fn a_button_pressed_again_is_pressed_again() {
        let folder = std::env::temp_dir().join(format!("witty-buttons-{}", std::process::id()));
        let Ok(mut look) = new_looking(&folder, crate::stage::QUEST_DENSITY) else {
            eprintln!("No graphics card here: the buttons were not tried.");
            return;
        };
        let mut one = hand(true, Vec3::new(-0.25, 0.8, -0.3), Vec3::new(-0.5, 0.6, -1.6));
        // The first card goes, then the menu button opens the menu, closes it, and opens it again.
        look.stage.back();
        for open in [true, false, true] {
            for down in [true, false] {
                one.menu = down;
                look.input.hands = [Some(one.clone()), None];
                look.stage.step(&look.input, Some(look.head), DT);
            }
            assert_eq!(look.stage.menu_is_open(), open);
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The set's buttons with nobody signed in and a field in focus, a key pressed by a finger alone, and the remote put down
    /// and taken again. Skipped where there is no graphics card.
    #[test]
    fn the_sets_buttons_never_type_and_its_remote_can_be_put_down() {
        use crate::sets::Era;
        use crate::tv::Deed;
        let folder = std::env::temp_dir().join(format!("witty-remote-{}", std::process::id()));
        let Ok(mut look) = new_looking(&folder, crate::stage::QUEST_DENSITY) else {
            eprintln!("No graphics card here: the remote was not tried.");
            return;
        };
        look.stage.back();
        look.prefs(|prefs| {
            prefs.room = Kind::Living;
            (prefs.tv.stands, prefs.tv.era) = (true, Era::Nineties);
        });
        look.stand().expect("a set that stands");
        look.stage.choose();
        look.wait(1.0).expect("the page for an address");
        for _ in 0..40 {
            if look.stage.hosted.field().is_none() {
                look.stage.hosted.key(
                    witty_shell::Key::Named(witty_shell::NamedKey::Tab),
                    None,
                    false,
                    Default::default(),
                );
            }
        }
        let typed = |look: &Looking| look.stage.hosted.field().map(|field| field.value.clone());
        assert_eq!(typed(&look).as_deref(), Some(""), "a field for an address has the focus");
        let step = |look: &mut Looking, seconds: f32| {
            for _ in 0..(seconds / DT) as usize {
                look.stage.step(&look.input, Some(look.head), DT);
            }
        };
        // The left hand points at the glass and presses everything it has.
        let glass = look.stage.tv_find(Deed::Power, false).expect("its power button") + Vec3::new(0.3, 0.35, 0.0);
        let left = hand(true, Vec3::new(-0.25, 0.9, -0.3), glass);
        look.input.hands = [Some(left.clone()), None];
        step(&mut look, 0.3);
        for button in 0..4 {
            for down in [true, false] {
                let mut one = left.clone();
                match button {
                    0 => one.menu = down,
                    1 => one.first = down,
                    2 => one.stick.x = if down { -1.0 } else { 0.0 },
                    _ => one.stick.y = if down { 1.0 } else { 0.0 },
                }
                look.input.hands[0] = Some(one);
                step(&mut look, 0.1);
            }
            if button == 0 {
                assert!(look.stage.menu_is_open(), "with no channel on, the menu button is the headset's");
                look.stage.back();
            }
        }
        for deed in [Deed::Digit('5'), Deed::Guide, Deed::Info, Deed::Recent, Deed::Options, Deed::Ok] {
            look.stage.tv_work(deed);
        }
        step(&mut look, 0.1);
        assert_eq!(typed(&look).as_deref(), Some(""), "nothing was typed");
        // A controller's front on the remote's power key, from above and off again: no trigger.
        assert!(look.stage.tv_is_on());
        let key = look.stage.tv_find(Deed::Power, true).expect("the remote's power key");
        let up = look.stage.tv_remote().expect("the remote").turn * Vec3::Z;
        for over in [0.030, 0.016, 0.004, 0.0, 0.016, 0.030] {
            let at = key + up * over;
            look.input.hands[1] = Some(hand(false, at, at + Vec3::NEG_Z));
            step(&mut look, 0.4);
        }
        assert!(!look.stage.tv_is_on(), "the key turned it off, once");
        // Low before the person and closed at nothing, the hand puts it down; pointed at, it comes back.
        let down = Vec3::new(-0.25, 0.8, -0.3);
        let mut low = hand(true, down, down + Vec3::new(-0.4, -0.4, 0.2));
        look.input.hands = [Some(low.clone()), None];
        step(&mut look, 0.4);
        low.squeeze = 1.0;
        look.input.hands[0] = Some(low.clone());
        step(&mut look, 1.5);
        assert!(!look.stage.prefs.tv.remote, "it was put down");
        let lies = look.stage.tv_remote().expect("it lies somewhere");
        assert!(lies.at.y < 0.8 && (lies.turn * Vec3::Z).y > 0.99, "{lies:?}");
        let from = Vec3::new(0.25, 0.9, -0.3);
        let mut right = hand(false, from, lies.at);
        for squeeze in [0.0, 1.0, 0.0] {
            right.select = squeeze;
            look.input.hands = [None, Some(right.clone())];
            step(&mut look, 0.5);
        }
        assert!(look.stage.prefs.tv.remote, "it was picked up");
        assert!(look.stage.tv_remote().expect("in the hand").at.distance(from) < 0.12);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
