//! What a disc is heard with besides its picture: the song under a gallery of stills, the sounds of a menu's buttons,
//! and the drive in the insert animation. Each has a player of its own, made when it's first heard and let go when the
//! disc is left.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use witty_player::State;
use witty_shell::Waker;

use crate::engine::Engine;

/// Makes a player, for what is heard beside the main one.
pub type Maker = Box<dyn Fn() -> Result<Box<dyn Engine>, String>>;

/// The folder the sounds of a disc are kept in while it's open.
const FOLDER: &str = "disc-sounds";
/// The insert animation's.
const DRIVE: i64 = -1;

#[derive(Default)]
pub struct Sounds {
    music: Option<Box<dyn Engine>>,
    effect: Option<Box<dyn Engine>>,
    /// The sounds that came, by number. `None` while one is being fetched, or when it can't be had.
    files: HashMap<i64, Option<PathBuf>>,
    folder: Option<PathBuf>,
}

fn made(maker: Option<&Maker>, muted: bool) -> Option<Box<dyn Engine>> {
    let mut player = maker?().map_err(|error| log::warn!("A disc's sound isn't heard: {error}")).ok()?;
    player.mute(muted);
    Some(player)
}

impl Sounds {
    /// Another song, or none.
    pub fn music(&mut self, url: Option<&str>, maker: Option<&Maker>, muted: bool, waker: &Waker) {
        if let Some(mut old) = self.music.take() {
            old.stop();
        }
        let Some(url) = url else { return };
        let Some(mut player) = made(maker, muted) else { return };
        // It says when it ends, so nobody has to look.
        let waker = waker.clone();
        player.wake_with(Box::new(move || waker.wake()));
        match player.open(url, 0.0) {
            Ok(()) => self.music = Some(player),
            Err(error) => log::warn!("The disc's song doesn't play: {error}"),
        }
    }

    /// A song the disc repeats goes on from its start when it's over.
    pub fn starts_over(&mut self, repeats: bool) {
        if let Some(player) = self.music.as_mut().filter(|player| repeats && player.status().state == State::Ended) {
            player.seek(0.0);
            player.play();
        }
    }

    pub fn hold(&mut self, held: bool) {
        if let Some(player) = &mut self.music {
            if held { player.pause() } else { player.play() }
        }
    }

    pub fn mute(&mut self, muted: bool) {
        for player in [&mut self.music, &mut self.effect].into_iter().flatten() {
            player.mute(muted);
        }
    }

    pub fn step(&mut self, by: f64) {
        if let Some(player) = &mut self.music {
            player.step(by);
        }
    }

    /// Plays one of the disc's sounds. `true` when it has to be fetched first: [`Sounds::arrived`] then plays it.
    pub fn play(&mut self, id: i64, maker: Option<&Maker>, muted: bool) -> bool {
        match self.files.get(&id) {
            None => {
                self.files.insert(id, None);
                true
            }
            Some(None) => false,
            Some(Some(path)) => {
                let path = path.clone();
                self.hear(&path, maker, muted);
                false
            }
        }
    }

    pub fn arrived(&mut self, id: i64, bytes: &[u8], folder: Option<&Path>, maker: Option<&Maker>, muted: bool) {
        let Some(folder) = folder.map(|folder| folder.join(FOLDER)) else { return };
        let path = folder.join(format!("{id}.wav"));
        if let Err(error) = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, bytes)) {
            log::warn!("A disc's sound can't be kept: {error}");
            return;
        }
        self.folder = Some(folder);
        self.files.insert(id, Some(path.clone()));
        self.hear(&path, maker, muted);
    }

    pub fn drive(&mut self, folder: Option<&Path>, maker: Option<&Maker>, muted: bool) {
        self.arrived(DRIVE, &super::sound::drive(), folder, maker, muted);
    }

    fn hear(&mut self, path: &Path, maker: Option<&Maker>, muted: bool) {
        let Ok(url) = url::Url::from_file_path(path) else { return };
        if self.effect.is_none() {
            self.effect = made(maker, muted);
        }
        if let Some(player) = &mut self.effect
            && let Err(error) = player.open(url.as_str(), 0.0)
        {
            log::warn!("A disc's sound doesn't play: {error}");
        }
    }

    /// The insert animation was skipped, so its sounds are too.
    pub fn hush(&mut self) {
        if let Some(player) = &mut self.effect {
            player.stop();
        }
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        for player in [&mut self.music, &mut self.effect].into_iter().flatten() {
            player.stop();
        }
        if let Some(folder) = &self.folder {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}
