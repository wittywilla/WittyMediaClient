//! The engine for what is only heard: `witty-sound`, behind the same trait as the one that shows pictures.

use witty_sound::Sound;

use super::{Chapter, Engine, Snapshot, Status};

pub struct Heard(pub Sound);

impl Engine for Heard {
    fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        self.0.open(url.into(), start).map(drop)
    }

    fn stop(&mut self) {
        self.0.stop();
    }

    fn status(&self) -> Status {
        self.0.status()
    }

    fn snapshot(&self) -> Snapshot {
        self.0.snapshot()
    }

    fn play(&mut self) {
        self.0.play();
    }

    fn pause(&mut self) {
        self.0.pause();
    }

    fn seek(&mut self, seconds: f64) {
        self.0.seek(seconds);
    }

    fn mute(&mut self, muted: bool) {
        self.0.mute(muted);
    }

    fn speed(&self) -> f64 {
        self.0.settings().speed
    }

    fn set_speed(&mut self, speed: f64) {
        self.0.change(|settings| settings.speed = speed);
    }

    fn volume(&self) -> f64 {
        self.0.volume()
    }

    fn set_volume(&mut self, volume: f64) {
        self.0.set_volume(volume);
    }

    fn chapters(&self) -> Vec<Chapter> {
        self.0.snapshot().chapters
    }

    fn wake_with(&mut self, wake: Box<dyn Fn() + Send + Sync>) {
        self.0.wake_with(wake);
    }
}
