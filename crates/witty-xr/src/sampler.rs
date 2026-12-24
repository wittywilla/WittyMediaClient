//! Reads a picture on the graphics card as a few averages of its light, a frame or two later, without ever waiting for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use glam::Vec3;

use crate::space::Part;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Buffers on their way at once.
const AWAY: usize = 3;

const FREE: u8 = 0;
const SENT: u8 = 1;
const HERE: u8 = 2;
const LOST: u8 = 3;

struct Slot {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
    /// Which question this answers: they come back in order.
    turn: u64,
    /// The copy is in an encoder that hasn't been handed in yet.
    written: bool,
}

pub struct Sampler {
    size: (u32, u32),
    wrap: bool,
    row: u32,
    pipeline: wgpu::RenderPipeline,
    smooth: wgpu::Sampler,
    ask: wgpu::Buffer,
    target: wgpu::Texture,
    slots: Vec<Slot>,
    turn: u64,
}

impl Sampler {
    /// `wrap` lays the picture around a whole turn.
    pub fn new(device: &wgpu::Device, size: (u32, u32), wrap: bool) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("sampler.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("averages"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("average"),
                compilation_options: Default::default(),
                targets: &[Some(FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let ask = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("averages"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("averages"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let row = (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let slots = (0..AWAY)
            .map(|_| Slot {
                buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("averages read"),
                    size: u64::from(row * size.1),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                state: Arc::new(AtomicU8::new(FREE)),
                turn: 0,
                written: false,
            })
            .collect();
        Self { size, wrap, row, pipeline, smooth, ask, target, slots, turn: 0 }
    }

    /// Asks for the averages of a part of a picture. Does nothing while all the buffers are on their way.
    pub fn ask(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        picture: &wgpu::TextureView,
        part: Part,
    ) {
        let (size, row) = (self.size, self.row);
        let Some(slot) = self
            .slots
            .iter_mut()
            .find(|slot| !slot.written && matches!(slot.state.load(Ordering::Acquire), FREE | LOST))
        else {
            return;
        };
        let [x, y, w, h] = part;
        let ask = [x, y, w, h, size.0 as f32, size.1 as f32, if self.wrap { 1.0 } else { 0.0 }, 0.0_f32];
        queue.write_buffer(&self.ask, 0, bytemuck::cast_slice(&ask));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.ask.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(picture) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.smooth) },
            ],
        });
        let view = self.target.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("averages"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &slot.buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        );
        self.turn += 1;
        (slot.turn, slot.written) = (self.turn, true);
    }

    /// Once the encoder was handed in: asks for what was written to be brought back.
    pub fn sent(&mut self) {
        for slot in self.slots.iter_mut().filter(|slot| slot.written) {
            slot.written = false;
            slot.state.store(SENT, Ordering::Release);
            let state = slot.state.clone();
            slot.buffer.slice(..).map_async(wgpu::MapMode::Read, move |done| {
                state.store(if done.is_ok() { HERE } else { LOST }, Ordering::Release);
            });
        }
    }

    /// The newest averages that came back, row by row, in linear light. The device has to be polled for any to come.
    pub fn take(&mut self) -> Option<Vec<Vec3>> {
        let here = |slot: &Slot| slot.state.load(Ordering::Acquire) == HERE;
        let newest = self.slots.iter().filter(|slot| here(slot)).map(|slot| slot.turn).max()?;
        let mut out = None;
        for slot in self.slots.iter().filter(|slot| here(slot)) {
            if slot.turn == newest
                && let Ok(bytes) = slot.buffer.slice(..).get_mapped_range()
            {
                let light = |byte: u8| (f32::from(byte) / 255.0).powi(2);
                let width = self.size.0 as usize * 4;
                out = Some(
                    bytes
                        .chunks(self.row as usize)
                        .flat_map(|row| row[..width].chunks(4))
                        .map(|p| Vec3::new(light(p[0]), light(p[1]), light(p[2])))
                        .collect(),
                );
            }
            slot.buffer.unmap();
            slot.state.store(FREE, Ordering::Release);
        }
        out
    }
}
