//! What a frame costs on a Meta Quest 2, the slowest headset this runs on, measured from the real rooms and things:
//! `witty-media-vr --budget`. Everything is made as for Android (the lighter rooms and sets), drawn at the Quest 2's own
//! picture size, and counted: triangles and draw calls of a whole frame (both eyes and the shadows), and the memory of
//! every texture and buffer the graphics card was given.

use super::{DEMO_PAGE, Looking, demo_frame, demo_game, demo_games, new_looking};
use crate::cinema::EYE;
use crate::consoles::Model;
use crate::render::{Painter, Targets, eyes_at};
use crate::rooms::Kind;
use crate::sets::Era;
use crate::space::{Fov, Pose};
use crate::tv::Reception;
use glam::Quat;

/// The eye's picture a Quest 2 asks for.
pub const EYE_SIZE: (u32, u32) = (1440, 1584);
/// Meta's ranges for a Quest 2: 750 000 to 1 000 000 triangles and 80 to 200 draw calls in a busy frame. We hold the
/// lower numbers.
pub const TRIANGLES: u32 = 750_000;
pub const DRAWS: u32 = 200;
/// Ours, as Meta gives none: everything the app itself puts on the card, in bytes.
pub const MEMORY: u64 = 256 << 20;

/// One place with what stands in it.
#[derive(Clone, Debug)]
pub struct Row {
    pub name: String,
    /// Of the worst way the head was turned.
    pub triangles: u32,
    pub draws: u32,
    /// Bytes on the card: textures and meshes, without the eyes' own samples, which a phone's chip keeps to itself.
    pub memory: u64,
    /// The app's panel in pixels.
    pub panel: (u32, u32),
    /// Which things hold the memory, the largest first: their names and bytes.
    pub holds: Vec<(String, u64)>,
}

impl Looking {
    fn draw_eyes(&mut self, views: &[wgpu::TextureView; 2], yaw: f32) -> (u32, u32) {
        self.stage.hand_over(&mut self.painter, &self.device, &self.queue);
        let seen = self.stage.seen();
        let head = Pose::new(EYE, Quat::from_rotation_y(yaw));
        let eyes =
            eyes_at(self.stage.base().inverse().then(&head), Fov::even(1.7, EYE_SIZE.0 as f32 / EYE_SIZE.1 as f32));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let targets = Targets { eyes: [&views[0], &views[1]], size: EYE_SIZE, flat: true };
        self.painter.draw(&self.device, &self.queue, &mut encoder, &targets, &eyes, &seen.world());
        self.queue.submit([encoder.finish()]);
        let (eye, shadow) = (self.painter.cost(), self.painter.shadow_cost());
        (eye.triangles * 2 + shadow.triangles, eye.draws * 2 + shadow.draws)
    }

    fn measure(&mut self, name: String) -> Result<Row, String> {
        self.settle()?;
        let extent = wgpu::Extent3d { width: EYE_SIZE.0, height: EYE_SIZE.1, depth_or_array_layers: 1 };
        let views = [0, 1].map(|_| {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("budget's eye"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::render::TARGET,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        });
        let (mut triangles, mut draws) = (0, 0);
        for quarter in 0..8 {
            let (more, calls) = self.draw_eyes(&views, quarter as f32 * std::f32::consts::FRAC_PI_4);
            (triangles, draws) = (triangles.max(more), draws.max(calls));
        }
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|error| error.to_string())?;
        let report = self.device.generate_allocator_report().ok_or("This graphics card can't say what it holds.")?;
        let mut holds: Vec<(String, u64)> = Vec::new();
        for one in &report.allocations {
            if ["samples", "depth", "budget's eye", "look"].contains(&one.name.as_str()) {
                continue;
            }
            match holds.iter_mut().find(|held| held.0 == one.name) {
                Some(held) => held.1 += one.size,
                None => holds.push((one.name.clone(), one.size)),
            }
        }
        holds.sort_by_key(|held| std::cmp::Reverse(held.1));
        let memory = holds.iter().map(|held| held.1).sum();
        let viewport = self.stage.hosted.viewport();
        let panel =
            ((viewport.size.0 * viewport.scale).round() as u32, (viewport.size.1 * viewport.scale).round() as u32);
        Ok(Row { name, triangles, draws, memory, panel, holds })
    }
}

/// Each room alone, then with the television, a console with games beside it and the window with something cast.
/// `density`: pixels to a degree for the app's panel and the film.
pub fn measure(density: f32) -> Result<Vec<Row>, String> {
    let folder = std::env::temp_dir().join(format!("witty-budget-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let mut rows = Vec::new();
    for (name, room) in [("theatre", Kind::Theatre), ("living room", Kind::Living), ("night", Kind::Night)] {
        // No set stands in the theatre: it has its own screen.
        for full in [false, true].into_iter().take(if room == Kind::Theatre { 1 } else { 2 }) {
            // Anew each time, so that nothing of the last place is still on the card.
            let mut look = new_looking(&folder, density)?;
            look.painter = Painter::new(&look.device, &look.queue);
            look.painter.set_light(true);
            look.stage.back();
            look.prefs(|prefs| (prefs.room, prefs.calm) = (room, true));
            if full {
                look.stage.console_demo(demo_games());
                look.prefs(|prefs| {
                    (prefs.tv.stands, prefs.tv.era, prefs.tv.reception) = (true, Era::Seventies, Reception::Clean);
                    prefs.console = Some(Model::Today.file().to_owned());
                });
                look.stage.show_demo_page(DEMO_PAGE, Some("Harbor at Dusk"));
                let (wide, high, frame) = demo_frame();
                look.stage.tv_stand_in(wide, high, frame, "7");
                look.settle()?;
                for _ in 0..600 {
                    if look.stage.console_place().is_some() {
                        break;
                    }
                    look.wait(0.1)?;
                }
                look.stage.console_put(0);
                look.wait(3.5)?;
                let (wide, high, frame) = demo_game();
                look.stage.tv_stand_in(wide, high, frame, "");
                look.wait(0.5)?;
            }
            let with = if full { " + TV, console, window" } else { "" };
            rows.push(look.measure(format!("{name}{with}"))?);
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
    Ok(rows)
}

/// The rows as a table, for a person.
pub fn table(rows: &[Row]) -> String {
    let mut out = String::from("place | triangles a frame | draw calls a frame | card memory, MB | panel, px\n");
    for row in rows {
        let (w, h) = row.panel;
        out += &format!(
            "{} | {} | {} | {:.0} | {w}x{h}\n",
            row.name,
            row.triangles,
            row.draws,
            row.memory as f64 / f64::from(1 << 20)
        );
    }
    if let Some(most) = rows.iter().max_by_key(|row| row.memory) {
        out += &format!("\nheld most, in {}:\n", most.name);
        for (name, bytes) in most.holds.iter().take(10) {
            out += &format!("  {name}: {:.1} MB\n", *bytes as f64 / f64::from(1 << 20));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Skipped where there is no graphics card to ask.
    #[test]
    fn every_room_stays_within_what_a_quest_2_draws() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        if pollster::block_on(instance.request_adapter(&Default::default())).is_err() {
            eprintln!("No graphics card here: the headset's budget was not measured.");
            return;
        }
        let rows = measure(crate::stage::QUEST_DENSITY).expect("the rooms are drawn");
        println!("{}", table(&rows));
        for row in rows {
            assert!(row.triangles <= TRIANGLES, "{}: {} triangles", row.name, row.triangles);
            assert!(row.draws <= DRAWS, "{}: {} draw calls", row.name, row.draws);
            assert!(row.memory <= MEMORY, "{}: {} MB", row.name, row.memory >> 20);
        }
    }
}
