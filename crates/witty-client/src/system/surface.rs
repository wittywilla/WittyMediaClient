//! The Mac, iPhone, iPad and Apple TV: a picture VideoToolbox decoded, drawn from where it is in the graphics card's
//! memory. Each of its planes is given to the painter as a Metal texture; when that can't be done the painter copies
//! the planes, as it does for a picture the processor decoded.

use std::cell::RefCell;
use std::ptr::{NonNull, null_mut};
use std::sync::Arc;

use objc2::runtime::ProtocolObject;
use objc2_core_foundation::CFRetained;
use objc2_core_video::{CVMetalTexture, CVMetalTextureCache, CVMetalTextureGetTexture, CVPixelBuffer};
use objc2_metal::{MTLDevice, MTLPixelFormat, MTLTextureType};
use wgpu::hal::api::Metal;
use wgpu::{Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureUses};
use witty_paint::{Held, Planes};
use witty_player::{Pixels, VideoFrame};

/// The system's own store of textures over its pictures, for the graphics card the window draws with.
enum Store {
    Untried,
    Ready {
        device: usize,
        cache: CFRetained<CVMetalTextureCache>,
    },
    /// It didn't work once, so it isn't tried on every picture.
    Broken,
}

thread_local! {
    static STORE: RefCell<Store> = const { RefCell::new(Store::Untried) };
}

/// A decoded picture that is in the graphics card's memory.
pub struct Surface {
    frame: Arc<VideoFrame>,
    buffer: CFRetained<CVPixelBuffer>,
}

impl std::fmt::Debug for Surface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a picture of {} by {} on the graphics card", self.frame.width, self.frame.height)
    }
}

impl Surface {
    /// `None` for a picture the processor decoded.
    pub fn of(frame: &Arc<VideoFrame>) -> Option<Self> {
        let (Pixels::Nv12(planes) | Pixels::P010(planes)) = &frame.pixels else { return None };
        Some(Self { buffer: planes.pixel_buffer()?, frame: frame.clone() })
    }

    /// The system's own picture, for its small window.
    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    pub fn buffer(&self) -> &CFRetained<CVPixelBuffer> {
        &self.buffer
    }

    fn made(&self, device: &wgpu::Device) -> Result<[wgpu::Texture; 2], Fault> {
        // SAFETY: the device is only asked which one it is, and to make textures.
        let hal = unsafe { device.as_hal::<Metal>() }.ok_or(Fault("the window isn't drawn with Metal"))?;
        let metal: &ProtocolObject<dyn MTLDevice> = hal.raw_device();
        STORE.with_borrow_mut(|store| {
            let this = std::ptr::from_ref(metal).cast::<()>().addr();
            if !matches!(store, Store::Ready { device, .. } if *device == this) {
                let mut cache = null_mut();
                // SAFETY: a live device, and a place for the store, which is given with a hold of ours.
                let rc = unsafe { CVMetalTextureCache::create(None, None, metal, None, NonNull::from(&mut cache)) };
                let cache = NonNull::new(cache).filter(|_| rc == 0).ok_or(Fault("there is no store of textures"))?;
                // SAFETY: as above.
                *store = Store::Ready { device: this, cache: unsafe { CFRetained::from_raw(cache) } };
            }
            let Store::Ready { cache, .. } = store else { return Err(Fault("there is no store of textures")) };
            // Lets go of the textures of pictures that are gone.
            cache.flush(0);
            let (w, h) = (self.frame.width, self.frame.height);
            let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
            // A sample of ten bits is read as its two bytes, as the painter reads its own copy: textures of 16 bits
            // are something not every device has.
            let [luma, chroma] = if self.ten_bit() {
                [
                    (MTLPixelFormat::RG8Unorm, TextureFormat::Rg8Unorm),
                    (MTLPixelFormat::RGBA8Unorm, TextureFormat::Rgba8Unorm),
                ]
            } else {
                [(MTLPixelFormat::R8Unorm, TextureFormat::R8Unorm), (MTLPixelFormat::RG8Unorm, TextureFormat::Rg8Unorm)]
            };
            Ok([self.plane(device, cache, 0, luma, (w, h))?, self.plane(device, cache, 1, chroma, (cw, ch))?])
        })
    }

    fn plane(
        &self,
        device: &wgpu::Device,
        cache: &CVMetalTextureCache,
        plane: usize,
        (metal, format): (MTLPixelFormat, TextureFormat),
        (width, height): (u32, u32),
    ) -> Result<wgpu::Texture, Fault> {
        let mut out = null_mut();
        // SAFETY: a live picture with two planes of at least this size (the engine looked), and a place for the
        // texture, which is given with a hold of ours.
        let over = unsafe {
            let rc = CVMetalTextureCache::create_texture_from_image(
                None,
                cache,
                &self.buffer,
                None,
                metal,
                width as usize,
                height as usize,
                plane,
                NonNull::from(&mut out),
            );
            let out = NonNull::new(out).filter(|_| rc == 0).ok_or(Fault("a plane didn't become a texture"))?;
            CFRetained::<CVMetalTexture>::from_raw(out)
        };
        let raw = CVMetalTextureGetTexture(&over).ok_or(Fault("a plane's texture is empty"))?;
        // Until the graphics card is done with the texture, the decoder mustn't write its next picture there.
        let kept = Kept { _over: over, _buffer: self.buffer.clone() };
        let size = Extent3d { width, height, depth_or_array_layers: 1 };
        // SAFETY: the texture is this device's, of this format and size, with the decoded picture in it.
        Ok(unsafe {
            let texture = wgpu::hal::metal::Device::texture_from_raw(
                raw,
                format,
                MTLTextureType::Type2D,
                1,
                1,
                wgpu::hal::CopyExtent { width, height, depth: 1 },
                Some(Box::new(move || drop(kept))),
            );
            let is = TextureDescriptor {
                label: None,
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            };
            device.create_texture_from_hal::<Metal>(texture, &is, TextureUses::RESOURCE)
        })
    }
}

struct Fault(&'static str);

/// What a texture is made over.
struct Kept {
    _over: CFRetained<CVMetalTexture>,
    _buffer: CFRetained<CVPixelBuffer>,
}
// SAFETY: they are only let go of, which Core Foundation allows from any thread.
unsafe impl Send for Kept {}
// SAFETY: as above; nothing reads them.
unsafe impl Sync for Kept {}

impl Held for Surface {
    fn ten_bit(&self) -> bool {
        matches!(self.frame.pixels, Pixels::P010(_))
    }

    fn textures(&self, device: &wgpu::Device) -> Option<[wgpu::Texture; 2]> {
        if STORE.with_borrow(|store| matches!(store, Store::Broken)) {
            return None;
        }
        self.made(device)
            .map_err(|Fault(why)| {
                log::info!("Pictures are copied to the graphics card: {why}");
                STORE.set(Store::Broken);
            })
            .ok()
    }

    fn planes(&self) -> Planes<'_> {
        match &self.frame.pixels {
            Pixels::Nv12(p) | Pixels::P010(p) => {
                Planes { y: &p.y, y_stride: p.y_stride, uv: &p.uv, uv_stride: p.uv_stride }
            }
            _ => Planes { y: &[], y_stride: 0, uv: &[], uv_stride: 0 },
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use witty_paint::{Gpu, Marks, Matrix, Pictures, Pixels as Drawn, Placement, Text, Video, Views};
    use witty_player::Transfer;
    use witty_scene::{Paint, Rect, Scene, Theme};
    use wmp_media::{MediaSource, NullSink, OpenOptions, Player, clips};

    use super::*;

    /// A picture of the film decoded on the chip; `None` where this Mac has no decoder for it.
    fn decoded(path: &Path) -> Option<Arc<VideoFrame>> {
        let player = Player::new(NullSink::new());
        player.set_volume(0.0);
        player.set_paused(true);
        player.open_with(MediaSource::File(path.into()), OpenOptions { hardware: true, ..OpenOptions::default() });
        let since = Instant::now();
        loop {
            if let Some(frame) = player.latest_frame() {
                return player.stats().hw_decode.then_some(frame);
            }
            assert!(since.elapsed() < Duration::from_secs(20), "no picture: {:?}", player.status());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        // As the window asks for it.
        let wants = wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        };
        pollster::block_on(adapter.request_device(&wants)).ok()
    }

    /// The film, drawn into a texture and read back.
    fn drawn(gpu: &mut Gpu, device: &wgpu::Device, queue: &wgpu::Queue, video: Video<'_>) -> Vec<u8> {
        let (width, height) = (video.width, video.height);
        let size = (width as f32, height as f32);
        let mut scene = Scene::new("Film", size, &Theme::default());
        scene.push("video", Rect::new(0.0, 0.0, size.0, size.1), None, Paint::Video);
        let extent = Extent3d { width, height, depth_or_array_layers: 1 };
        let target = device.create_texture(&TextureDescriptor {
            label: None,
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let copy = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(width * height * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let view = target.create_view(&Default::default());
        gpu.render(
            &scene,
            1.0,
            Marks::default(),
            &mut Text::default(),
            &mut Pictures::default(),
            device,
            queue,
            &mut encoder,
            &view,
            Some(video),
            &Views::default(),
            1.0,
        )
        .unwrap();
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None };
        let to = wgpu::TexelCopyBufferInfo { buffer: &copy, layout };
        encoder.copy_texture_to_buffer(target.as_image_copy(), to, extent);
        queue.submit([encoder.finish()]);
        copy.slice(..).map_async(wgpu::MapMode::Read, |done| done.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        copy.slice(..).get_mapped_range().unwrap().to_vec()
    }

    fn video<'a>(frame: &VideoFrame, pixels: Drawn<'a>, serial: u64) -> Video<'a> {
        Video {
            width: frame.width,
            height: frame.height,
            pixels,
            hdr: frame.hdr.map(|hdr| witty_paint::Hdr {
                transfer: match hdr.transfer {
                    Transfer::Pq => witty_paint::Transfer::Pq,
                    Transfer::Hlg => witty_paint::Transfer::Hlg,
                },
                primaries: witty_paint::Primaries::Bt2020,
                peak_nits: hdr.peak_nits,
            }),
            full_range: frame.full_range,
            matrix: if frame.hdr.is_some() { Matrix::Bt2020 } else { Matrix::Bt709 },
            serial,
            placement: Placement::default(),
            subtitles: &[],
        }
    }

    // Was: each picture VideoToolbox decoded was read back into memory and sent to the graphics card again.
    #[test]
    fn a_decoded_picture_is_drawn_from_where_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let Some((device, queue)) = device() else { return eprintln!("no GPU here") };
        for (size, deep, hdr) in [
            ((1920, 1080), false, None),
            ((1280, 720), true, None),
            ((1920, 1080), true, Some(Transfer::Pq)),
            ((1280, 720), true, Some(Transfer::Hlg)),
        ] {
            let path = folder.path().join(format!("{deep}-{hdr:?}.hevc"));
            if !clips::hevc(&path, size, 6, deep, hdr) {
                eprintln!("this Mac makes no such HEVC");
                continue;
            }
            let Some(frame) = decoded(&path) else {
                eprintln!("this Mac has no decoder for it");
                continue;
            };
            let surface = Surface::of(&frame).expect("a picture on the graphics card");
            assert_eq!(surface.ten_bit(), deep);
            assert!(surface.textures(&device).is_some(), "it became textures");
            let mut gpu = Gpu::new(&device, &queue, TextureFormat::Rgba8Unorm, frame.width, frame.height);
            let copied = video(&frame, Drawn::Held(&surface), 1).in_memory();
            let want = drawn(&mut gpu, &device, &queue, Video { serial: 1, ..copied });
            let got = drawn(&mut gpu, &device, &queue, video(&frame, Drawn::Held(&surface), 2));
            // A flat picture says nothing.
            let middle = frame.width as usize * (frame.height as usize / 2) * 4;
            assert_ne!(want[middle + 400..middle + 403], want[middle + 3200..middle + 3203]);
            assert!(want == got, "{size:?}, ten bits {deep}, {hdr:?}");
            eprintln!("the same {size:?}, ten bits {deep}, {hdr:?}");
        }
    }
}
