//! The moving picture behind a title ("canvas"): a short silent loop the server makes from the film, drawn where the
//! title page has its backdrop, under the same fade. Not where the device asks for less motion, and only on the
//! server's own network, as it is a video.

use std::sync::mpsc::{Receiver, Sender, channel};

use witty_page::Page;
use witty_scene::{Paint, Scene};
use witty_screens::{Node, PropsExt};

use super::*;
use crate::engine::{Aspect, Engine, Fit, Picture};

/// The most a moving picture may be, to be fetched.
const MOST: u64 = 40 * 1024 * 1024;
/// The most dots of one: 1080p, and 720p on a television.
const DOTS: u64 = 1920 * 1080;
const DOTS_TV: u64 = 1280 * 720;

pub(super) struct TitleArt {
    /// The title and its backdrop, of the page on screen.
    of: Option<(String, String)>,
    /// The title the device was last asked about its battery and connection for.
    looked: Option<String>,
    /// The file, once it came; `None` when the title has none.
    clip: Option<tempfile::TempPath>,
    asked: bool,
    engine: Option<Box<dyn Engine>>,
    pub playing: bool,
    came: (Sender<(String, Option<tempfile::TempPath>)>, Receiver<(String, Option<tempfile::TempPath>)>),
}

impl Default for TitleArt {
    fn default() -> Self {
        Self { of: None, looked: None, clip: None, asked: false, engine: None, playing: false, came: channel() }
    }
}

impl TitleArt {
    fn stop(&mut self) {
        if std::mem::take(&mut self.playing)
            && let Some(engine) = &mut self.engine
        {
            engine.stop();
        }
    }

    pub(super) fn frame(&mut self) -> Option<witty_paint::Video<'_>> {
        self.engine.as_mut().filter(|_| self.playing)?.frame()
    }
}

/// The header of a title's page: its number, and the address of its backdrop, or of its cover where what is only heard
/// has none.
fn header(node: &Node) -> Option<(String, String)> {
    if node.component == "DetailHeader" {
        let images = node.props.get("images")?;
        let heard = matches!(node.props.text("kind"), "album" | "track" | "audiobook" | "podcast");
        let picture = images.get("backdrop").or_else(|| images.get("poster").filter(|_| heard))?;
        let backdrop = picture.get("url")?.as_str()?;
        let item = node.props.text("itemId");
        return (!item.is_empty()).then(|| (item.to_owned(), backdrop.to_owned()));
    }
    node.children.iter().find_map(header)
}

/// A picture's address without its size.
fn bare_address(url: &str) -> &str {
    url.split('?').next().unwrap_or(url)
}

impl Client {
    fn title_art_allowed(&self) -> bool {
        matches!(self.screen, Screen::Page)
            && !self.viewport.as_ref().is_some_and(|viewport| viewport.comfort.reduce_motion)
            && !self.hear_art_still()
            && self.api.as_ref().is_some_and(|api| address::at_home(api.server()))
            // The scene has one place for a film's picture: a film in the corner or beside the page has it.
            && !self.film.as_ref().is_some_and(|film| film.view.corner)
            && !self.disc_in_corner()
            && !self.party_beside()
            && !self.live_seen()
    }

    /// Puts the moving picture where the title page on screen has its backdrop.
    pub(super) fn draw_title_art(&mut self, scene: &mut Scene) {
        let on_screen = self.top_page().map(Page::document).and_then(|document| header(&document.root));
        let title = on_screen.as_ref().map(|(item, _)| item.clone());
        if title != self.title_art.looked {
            self.title_art.looked = title;
            if self.title_art.looked.is_some() {
                self.hear_conditions();
            }
        }
        let of = on_screen.filter(|_| self.title_art_allowed());
        if of != self.title_art.of {
            self.title_art.stop();
            (self.title_art.of, self.title_art.clip, self.title_art.asked) = (of, None, false);
        }
        let Some((item, backdrop)) = self.title_art.of.clone() else { return };
        if !std::mem::replace(&mut self.title_art.asked, true)
            && let Some(api) = self.api.clone()
        {
            let (sender, waker) = (self.title_art.came.0.clone(), self.waker.clone());
            let dots = if self.tv { DOTS_TV } else { DOTS };
            std::thread::spawn(move || {
                let clip = api
                    .canvas(&item, MOST, dots)
                    .and_then(|bytes| bytes.map(|bytes| crate::app::listening::on_disk(&bytes)).transpose());
                let clip = clip.unwrap_or_else(|why| {
                    log::info!("No moving picture: {why}");
                    None
                });
                _ = sender.send((item, clip));
                waker.wake();
            });
        }
        self.title_art_start();
        if !self.title_art.playing {
            return;
        }
        let backdrop = bare_address(&backdrop);
        let place = scene
            .nodes
            .iter_mut()
            .find(|node| matches!(&node.paint, Paint::Image { url, .. } if bare_address(url).ends_with(backdrop)));
        if let Some(node) = place {
            node.paint = Paint::Video;
        }
    }

    fn title_art_start(&mut self) {
        if self.title_art.playing {
            return;
        }
        let Some(url) = self.title_art.clip.as_ref().and_then(|path| url::Url::from_file_path(path).ok()) else {
            return;
        };
        if self.title_art.engine.is_none() {
            let waker = self.waker.clone();
            self.title_art.engine = self.maker.as_ref().and_then(|make| make().ok()).map(|mut engine| {
                engine.wake_with(Box::new(move || waker.wake()));
                engine
            });
        }
        let Some(engine) = &mut self.title_art.engine else { return };
        engine.mute(true);
        if let Err(why) = engine.open(url.as_str(), 0.0) {
            log::warn!("The moving picture couldn't be shown: {why}");
            self.title_art.clip = None;
            return;
        }
        engine.mute(true);
        engine.set_picture(Picture { fit: Fit::Fill, zoom: 100, aspect: Aspect::Auto });
        self.title_art.playing = true;
    }

    /// Takes what came, goes round again at its end, and draws its new pictures.
    pub(super) fn title_art_wake(&mut self, ask: &mut Ask) {
        while let Ok((item, clip)) = self.title_art.came.1.try_recv() {
            if self.title_art.of.as_ref().is_some_and(|(of, _)| *of == item) {
                self.title_art.clip = clip;
                ask.refresh();
            }
        }
        if !self.title_art.playing {
            return;
        }
        if !self.title_art_allowed() {
            self.title_art.stop();
            return ask.refresh();
        }
        let Some(engine) = &mut self.title_art.engine else { return };
        match engine.status().state {
            State::Ended => {
                engine.seek(0.0);
                engine.play();
            }
            State::Failed => {
                self.title_art.stop();
                self.title_art.clip = None;
                return ask.refresh();
            }
            _ => {}
        }
        if engine.waiting() {
            ask.redraw();
        }
    }
}
