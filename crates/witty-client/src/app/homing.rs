//! What Home, browsing and search add to the app's screens: the television's backdrop while connecting.

use witty_paint::Pictures;
use witty_scene::{Fill, Node, NodeId, Paint, Rect, Rgba, Scene, When};
use witty_shell::Viewport;

use super::{Client, Screen};

/// The picture behind a television's connect screens.
static BACKDROP: &[u8] = include_bytes!("../../assets/connect_backdrop.jpg");
const BACKDROP_NAME: &str = "local:connect-backdrop";

impl Client {
    /// Puts the backdrop behind a connect screen on a television, under a veil of the page's colour so that the words
    /// stand out. It takes the place of the theme's own picture.
    pub(super) fn backdrop(&mut self, scene: &mut Scene, viewport: &Viewport) {
        let connecting = matches!(
            self.screen,
            Screen::Connect { .. }
                | Screen::Pair(_)
                | Screen::Code { .. }
                | Screen::Who { .. }
                | Screen::Secret(_)
                | Screen::Servers(_)
                | Screen::Status(_)
                | Screen::Trust(_)
                | Screen::Enter(_)
        );
        if !viewport.tv || !connecting || viewport.comfort.high_contrast || scene.background.0[3] < 255 {
            return;
        }
        self.artwork.showing(BACKDROP_NAME);
        if !self.artwork.pictures.contains(BACKDROP_NAME) {
            let Some(picture) = image::load_from_memory(BACKDROP).ok().map(image::DynamicImage::into_rgba8) else {
                return;
            };
            let Some(picture) = Pictures::from_rgba(picture.width(), picture.height(), &picture) else { return };
            self.artwork.arrived(BACKDROP_NAME.to_owned(), picture);
        }
        let [r, g, b, _] = scene.background.0;
        // A light theme needs more of its own colour over the picture than a dark one.
        let veil = if u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b) > 1275 { 209 } else { 128 };
        let whole = Rect::new(0.0, 0.0, scene.size.0, scene.size.1);
        scene
            .nodes
            .retain(|node| !matches!(&node.paint, Paint::Image { url, .. } if url.starts_with(crate::finish::BEHIND)));
        let picture =
            Paint::Image { url: BACKDROP_NAME.into(), fill: true, radius: 0.0, placeholder: scene.background };
        let over = Paint::Box { fill: Fill::Solid(Rgba([r, g, b, veil])), radius: 0.0, border: None };
        for (at, paint) in [picture, over].into_iter().enumerate() {
            let node = Node {
                id: NodeId::of(BACKDROP_NAME),
                rect: whole,
                scroller: None,
                paint,
                look: Default::default(),
                when: When::Always,
                focus: None,
                action: None,
                access: None,
            };
            scene.nodes.insert(at, node);
        }
    }
}
