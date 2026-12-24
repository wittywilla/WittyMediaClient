use super::{Targets, World};
use crate::space::Eye;

/// Draws a [`World`]. Pipelines and rooms are made when they are first needed.
pub struct Painter {}

impl Painter {
    pub fn new(_device: &wgpu::Device, _queue: &wgpu::Queue) -> Self {
        Self {}
    }

    pub fn is_ready(&self) -> bool {
        true
    }

    pub fn draw(
        &mut self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        _targets: &Targets<'_>,
        _eyes: &[Eye; 2],
        _world: &World<'_>,
    ) {
    }
}
