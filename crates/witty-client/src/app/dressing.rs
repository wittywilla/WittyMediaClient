//! What stands behind and over the app's screens and belongs to none of them: the light and the picture behind the
//! sign-in pages.

use super::*;

/// The brand's picture, for a window wide enough to show it: a dark scene with the mark large on the right.
const BACKDROP: &[u8] = include_bytes!("../../assets/backdrop.jpg");
const BACKDROP_URL: &str = "local:backdrop";

impl Client {
    /// Puts what belongs behind a scene that is about to be shown there.
    pub(super) fn stand_behind(&mut self, scene: &mut Scene, viewport: &Viewport) {
        let signing_in = self.api.is_none()
            && matches!(
                self.screen,
                Screen::Connect { .. }
                    | Screen::Who { .. }
                    | Screen::Secret(_)
                    | Screen::Pair(_)
                    | Screen::Code { .. }
                    | Screen::Servers(_)
                    | Screen::Status(_)
                    | Screen::Trust(_)
                    | Screen::Enter(_)
                    | Screen::Scan(_)
            );
        if signing_in {
            self.light(scene, viewport);
        }
    }

    fn light(&mut self, scene: &mut Scene, viewport: &Viewport) {
        // Somebody who asked for more contrast reads on a plain ground.
        if viewport.comfort.high_contrast {
            return;
        }
        let mut behind = Scene::new("behind", viewport.size, &self.theme);
        // A television's connect screens have a picture of their own, which would only cover this one.
        if screens::codes::is_wide(viewport) && !viewport.tv {
            if !self.artwork.pictures.contains(BACKDROP_URL) {
                if let Some(picture) = decode(BACKDROP, 1920, 1080) {
                    self.artwork.arrived(BACKDROP_URL.to_owned(), picture);
                }
            }
            screens::codes::backdrop(&mut behind, viewport, &self.theme, BACKDROP_URL);
        }
        screens::codes::glow(&mut behind, viewport, &self.theme);
        scene.nodes.splice(0..0, behind.nodes);
    }
}
