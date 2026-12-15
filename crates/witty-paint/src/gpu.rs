use std::collections::HashMap;

use vello_common::paint::ImageId;
use vello_hybrid::{RenderSize, RenderTargetConfig, Renderer, Resources, TextureBindings};
use wgpu::{CommandEncoder, Device, Queue, TextureFormat, TextureView};
use witty_scene::{NodeId, Paint, Scene};

use crate::{Pictures, Text, canvas, paint, pixels};

/// Pictures uploaded in one frame. More would make a frame late; the rest follow in the next ones.
const UPLOADS_A_FRAME: usize = 4;

/// Draws scenes with the GPU, onto any wgpu texture.
pub struct Gpu {
    renderer: Renderer,
    resources: Resources,
    context: Option<vello_hybrid::Scene>,
    uploaded: HashMap<String, ImageId>,
}

impl Gpu {
    pub fn new(device: &Device, format: TextureFormat, width: u32, height: u32) -> Self {
        let (renderer, resources) = Renderer::new(device, &RenderTargetConfig { format, width, height });
        Self { renderer, resources, context: None, uploaded: HashMap::new() }
    }

    /// Draws a scene. Returns whether it has to be drawn again, because pictures are still on their way to the GPU.
    #[expect(clippy::too_many_arguments, reason = "each is owned by a different part of the app")]
    pub fn render(
        &mut self,
        scene: &Scene,
        scale: f32,
        focused: Option<NodeId>,
        text: &mut Text,
        pictures: &Pictures,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        view: &TextureView,
    ) -> Result<bool, String> {
        let more = self.upload(scene, pictures, device, queue, encoder);
        let (width, height) = pixels(scene.size, scale);
        let context = match &mut self.context {
            Some(context) if (context.width(), context.height()) == (width, height) => {
                context.reset();
                context
            }
            other => other.insert(vello_hybrid::Scene::new(width, height)),
        };
        let mut canvas = canvas::Hybrid { context, resources: &mut self.resources, uploaded: &self.uploaded };
        paint(&mut canvas, scene, scale, focused, text, pictures);

        let size = RenderSize { width: width.into(), height: height.into() };
        let context = self.context.as_ref().expect("made above");
        self.renderer
            .render(context, &mut self.resources, device, queue, encoder, &size, view, &TextureBindings::new())
            .map_err(|error| format!("The screen couldn't be drawn: {error}"))?;
        Ok(more)
    }

    /// Sends pictures that are on the screen to the GPU, and drops those the app no longer keeps.
    fn upload(
        &mut self,
        scene: &Scene,
        pictures: &Pictures,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
    ) -> bool {
        let gone: Vec<String> = self.uploaded.keys().filter(|url| !pictures.contains(url)).cloned().collect();
        for url in gone {
            if let Some(id) = self.uploaded.remove(&url) {
                self.renderer.destroy_image(&mut self.resources, encoder, id);
            }
        }
        let mut sent = 0;
        for node in &scene.nodes {
            let Paint::Image { url, .. } = &node.paint else { continue };
            let Some(picture) = pictures.ready.get(url).filter(|_| !self.uploaded.contains_key(url)) else { continue };
            let (rect, clip) = scene.on_screen(node);
            if rect.intersect(&clip).is_empty() {
                continue;
            }
            if sent == UPLOADS_A_FRAME {
                return true;
            }
            let id = self.renderer.upload_image(&mut self.resources, device, queue, encoder, picture);
            self.uploaded.insert(url.clone(), id);
            sent += 1;
        }
        false
    }
}
