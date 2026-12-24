//! What a surface's picture is drawn on: a texture of ours, or one of the images a runtime shows by itself.

use std::fmt;

use crate::space::{Shape, Which};

/// What the app paints with: colours as a screen is sent them.
pub const PAINT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Where sheets come from: a headset gives its own, and `--look` only textures.
pub trait Sheets {
    /// One for this surface. The runtime shows it itself where it can show this shape.
    fn make(&mut self, device: &wgpu::Device, which: Which, size: (u32, u32), shape: &Shape) -> Result<Sheet, String>;
    /// Whether it would show this shape itself.
    fn layers(&self, shape: &Shape) -> bool;
}

pub struct Sheet {
    pub size: (u32, u32),
    /// Something was drawn on it.
    pub drawn: bool,
    /// The runtime shows it.
    pub layered: bool,
    pub kind: Kind,
}

pub enum Kind {
    Own(wgpu::TextureView),
    #[cfg(any(windows, target_os = "linux", target_os = "android"))]
    Chain(crate::xr::Chain),
}

impl fmt::Debug for Sheet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sheet").field("size", &self.size).field("layered", &self.layered).finish()
    }
}

impl Sheet {
    /// A texture of ours.
    pub fn own(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("surface"),
            size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PAINT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self { size, drawn: false, layered: false, kind: Kind::Own(texture.create_view(&Default::default())) }
    }

    /// The picture to draw on now. [`Sheet::sent`] has to follow, once what draws on it was handed in.
    pub fn begin(&mut self) -> Result<wgpu::TextureView, String> {
        match &mut self.kind {
            Kind::Own(view) => Ok(view.clone()),
            #[cfg(any(windows, target_os = "linux", target_os = "android"))]
            Kind::Chain(chain) => chain.begin(),
        }
    }

    /// What draws on it was handed in. Does nothing when nothing was begun.
    pub fn sent(&mut self) {
        #[cfg(any(windows, target_os = "linux", target_os = "android"))]
        if let Kind::Chain(chain) = &mut self.kind {
            chain.sent();
        }
    }

    /// The texture the room is drawn from. For one the runtime shows, only a stand-in for its place: it is never sampled.
    pub fn view(&self) -> &wgpu::TextureView {
        match &self.kind {
            Kind::Own(view) => view,
            #[cfg(any(windows, target_os = "linux", target_os = "android"))]
            Kind::Chain(chain) => chain.any(),
        }
    }
}

/// Only textures of ours: for `--look`, and where a runtime shows nothing by itself.
pub struct Plain;

impl Sheets for Plain {
    fn make(&mut self, device: &wgpu::Device, _: Which, size: (u32, u32), _: &Shape) -> Result<Sheet, String> {
        Ok(Sheet::own(device, size))
    }

    fn layers(&self, _: &Shape) -> bool {
        false
    }
}
