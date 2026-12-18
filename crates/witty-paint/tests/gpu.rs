//! The GPU has to draw what [`render`] draws. Set `WITTY_SNAPSHOTS` to a folder to look at both.

use std::sync::OnceLock;

use vello_cpu::peniko::color::PremulRgba8;
use wgpu::{
    BufferDescriptor, BufferUsages, Extent3d, TexelCopyBufferInfo, TexelCopyBufferLayout, TextureDescriptor,
    TextureDimension, TextureFormat, TextureUsages,
};
use witty_page::{Space, parse, still};
use witty_paint::{Gpu, Hdr, Marks, Pictures, Pixels, Pixmap, Planes, Primaries, Text, Transfer, Video, render};
use witty_scene::{Paint, Rect, Scene, Theme as Colours};
use witty_screens::scene::Theme;

// 1280 pixels of 4 bytes is a multiple of 256, which copying from a texture needs.
const SIZE: (f32, f32) = (1280.0, 800.0);
/// Out of 255, on average. The two renderers smooth edges a little differently.
const CLOSE: f64 = 1.0;

fn marks(scene: &Scene) -> Marks {
    Marks { focused: scene.default_focus, ..Marks::default() }
}

/// A diagonal of two colours for each picture on the page, so one that is turned, stretched or missing shows.
fn pictures(scene: &Scene) -> Pictures {
    let mut pictures = Pictures::default();
    for (at, node) in scene.nodes.iter().enumerate() {
        let Paint::Image { url, .. } = &node.paint else { continue };
        let (width, height) = (200, 120);
        let mut pixels = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let shade = if x * height > y * width { 230 } else { 60 };
                pixels.extend_from_slice(&[shade, (at * 37 % 256) as u8, 120, 255]);
            }
        }
        pictures.insert(url.as_str(), Pictures::from_rgba(width, height, &pixels).unwrap());
    }
    pictures
}

fn with_gpu(scene: &Scene, text: &mut Text, pictures: &mut Pictures, video: Option<Video<'_>>) -> Option<Pixmap> {
    // One device for the whole run: some drivers (software Vulkan) hang when a process makes several.
    static DEVICE: OnceLock<Option<(wgpu::Device, wgpu::Queue)>> = OnceLock::new();
    let (device, queue) = DEVICE
        .get_or_init(|| {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
            let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
            let wants = wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            };
            Some(pollster::block_on(adapter.request_device(&wants)).unwrap())
        })
        .as_ref()?;
    let (width, height) = (SIZE.0 as u32, SIZE.1 as u32);
    let size = Extent3d { width, height, depth_or_array_layers: 1 };
    let format = TextureFormat::Rgba8Unorm;
    let target = device.create_texture(&TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut gpu = Gpu::new(device, format, width, height);
    // A few pictures go up in each frame, so it takes a few frames.
    for frame in 0.. {
        assert!(frame < 50, "the pictures never all arrive");
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let more =
            gpu.render(scene, 1.0, marks(scene), text, pictures, device, queue, &mut encoder, &view, video).unwrap();
        queue.submit([encoder.finish()]);
        if !more {
            break;
        }
    }
    let copy = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(width * height * 4),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let rows = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None };
    encoder.copy_texture_to_buffer(target.as_image_copy(), TexelCopyBufferInfo { buffer: &copy, layout: rows }, size);
    queue.submit([encoder.finish()]);
    copy.slice(..).map_async(wgpu::MapMode::Read, |done| done.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = copy.slice(..).get_mapped_range().to_vec();
    let pixels = bytes.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| PremulRgba8 { r, g, b, a }).collect();
    Some(Pixmap::from_parts(pixels, width as u16, height as u16))
}

#[test]
fn the_gpu_draws_what_memory_draws() {
    let page = parse(&witty_mock_server::page("home", "desktop", "").unwrap()).unwrap();
    let mut text = Text::default();
    let space = Space { size: SIZE, ..Space::default() };
    let scene = still(page, space, &Theme::sample(), &mut text);
    let memory = render(&scene, 1.0, marks(&scene), &mut text, &pictures(&scene), None);
    let Some(gpu) = with_gpu(&scene, &mut text, &mut pictures(&scene), None) else {
        assert!(std::env::var_os("WITTY_NEEDS_GPU").is_none(), "no GPU here");
        eprintln!("No GPU here, so there's nothing to compare");
        return;
    };
    let apart: u64 = memory
        .data_as_u8_slice()
        .iter()
        .zip(gpu.data_as_u8_slice())
        .map(|(one, other)| u64::from(one.abs_diff(*other)))
        .sum();
    let apart = apart as f64 / memory.data_as_u8_slice().len() as f64;
    if let Some(folder) = std::env::var_os("WITTY_SNAPSHOTS") {
        let folder = std::path::Path::new(&folder);
        std::fs::write(folder.join("gpu.png"), gpu.into_png().unwrap()).unwrap();
        std::fs::write(folder.join("memory.png"), memory.into_png().unwrap()).unwrap();
    }
    assert!(apart < CLOSE, "they are {apart:.2} apart");
}

/// A frame from a film goes where the scene has its video, the same with the GPU as without, and again when it changes.
#[test]
fn the_film_is_drawn_where_the_scene_says() {
    let (width, height) = (640, 400);
    let frame = |shift: usize| -> Vec<u8> {
        (0..width * height)
            .flat_map(|at| [((at % width + shift) % 256) as u8, (at / width % 256) as u8, 90, 255])
            .collect()
    };
    let mut scene = Scene::new("Film", SIZE, &Colours::default());
    scene.push("video", Rect::new(100.0, 100.0, 640.0, 400.0), None, Paint::Video);
    let mut text = Text::default();
    let one = frame(0);
    let video = Video {
        width: width as u32,
        height: height as u32,
        pixels: Pixels::Rgba(&one),
        hdr: None,
        full_range: false,
        serial: 1,
    };
    let memory = render(&scene, 1.0, Marks::default(), &mut text, &Pictures::default(), Some(video));
    let at = |x: usize, y: usize| memory.data()[y * usize::from(memory.width()) + x];
    // Inside, the picture's own colours. Outside, nothing.
    assert_eq!((at(100 + 10, 100 + 20).r, at(100 + 10, 100 + 20).g, at(100 + 10, 100 + 20).b), (10, 20, 90));
    assert_eq!(at(50, 50).a, 0);
    let without = render(&scene, 1.0, Marks::default(), &mut text, &Pictures::default(), None);
    assert_eq!(without.data()[(100 + 20) * 1280 + 110].a, 0);

    let Some(gpu) = with_gpu(&scene, &mut text, &mut Pictures::default(), Some(video)) else {
        assert!(std::env::var_os("WITTY_NEEDS_GPU").is_none(), "no GPU here");
        eprintln!("No GPU here, so there's nothing to compare");
        return;
    };
    let apart: u64 = memory
        .data_as_u8_slice()
        .iter()
        .zip(gpu.data_as_u8_slice())
        .map(|(one, other)| u64::from(one.abs_diff(*other)))
        .sum();
    let apart = apart as f64 / memory.data_as_u8_slice().len() as f64;
    assert!(apart < CLOSE, "they are {apart:.2} apart");
}

/// Planes and HDR go through the GPU's shader, and in memory through the CPU's conversion. They have to agree.
#[test]
fn planes_and_hdr_look_the_same_on_the_gpu_and_in_memory() {
    let (width, height) = (64_usize, 48_usize);
    let mut scene = Scene::new("Film", SIZE, &Colours::default());
    scene.push("video", Rect::new(100.0, 100.0, width as f32, height as f32), None, Paint::Video);
    let mut text = Text::default();

    // Made-up frames: a ramp of brightness across, and chroma that changes down the picture.
    let luma8: Vec<u8> = (0..width * height).map(|at| (16 + (at % width) * 219 / width) as u8).collect();
    let chroma8: Vec<u8> = (0..width * height / 4)
        .flat_map(|at| [(64 + (at / (width / 2)) * 4) as u8, (200 - at % (width / 2)) as u8])
        .collect();
    let ten = |codes: Vec<u16>| -> Vec<u8> { codes.into_iter().flat_map(|code| (code << 6).to_le_bytes()).collect() };
    let luma10 = ten((0..width * height).map(|at| (64 + (at % width) * 876 / width) as u16).collect());
    let chroma10 = ten((0..width * height / 4)
        .flat_map(|at| [(256 + (at / (width / 2)) * 16) as u16, (800 - (at % (width / 2)) * 4) as u16])
        .collect());
    let hlg = Some(Hdr { transfer: Transfer::Hlg, primaries: Primaries::Bt2020, peak_nits: Some(800.0) });
    let pq = Some(Hdr { transfer: Transfer::Pq, primaries: Primaries::Bt2020, peak_nits: None });
    let nv12 = Planes { y: &luma8, y_stride: width, uv: &chroma8, uv_stride: width };
    let p010 = Planes { y: &luma10, y_stride: width * 2, uv: &chroma10, uv_stride: width * 2 };
    let rgba: Vec<u8> =
        (0..width * height).flat_map(|at| [(at % width * 4) as u8, 90, (at / width * 5) as u8, 255]).collect();
    let cases = [
        ("nv12 sdr", Pixels::Nv12(nv12), None, false),
        ("nv12 full range", Pixels::Nv12(nv12), None, true),
        ("nv12 pq", Pixels::Nv12(nv12), pq, false),
        ("p010 pq", Pixels::P010(p010), pq, false),
        ("p010 hlg", Pixels::P010(p010), hlg, false),
        ("rgba pq", Pixels::Rgba(&rgba), pq, false),
    ];
    for (name, pixels, hdr, full_range) in cases {
        let video = Video { width: width as u32, height: height as u32, pixels, hdr, full_range, serial: 1 };
        let memory = render(&scene, 1.0, Marks::default(), &mut text, &Pictures::default(), Some(video));
        // Not a flat colour, or the comparison says nothing.
        let at = |x: usize, y: usize| memory.data()[(100 + y) * usize::from(memory.width()) + 100 + x];
        assert_ne!((at(2, 2).r, at(2, 2).b), (at(60, 44).r, at(60, 44).b), "{name}");
        let Some(gpu) = with_gpu(&scene, &mut text, &mut Pictures::default(), Some(video)) else {
            assert!(std::env::var_os("WITTY_NEEDS_GPU").is_none(), "no GPU here");
            eprintln!("No GPU here, so there's nothing to compare");
            return;
        };
        let apart: u64 = memory
            .data_as_u8_slice()
            .iter()
            .zip(gpu.data_as_u8_slice())
            .map(|(one, other)| u64::from(one.abs_diff(*other)))
            .sum();
        // Out of just the film's pixels, not the whole window, and a code or two for the GPU's rounding.
        let apart = apart as f64 / (width * height * 4) as f64;
        assert!(apart < 1.5, "{name}: they are {apart:.2} apart");
    }
}
