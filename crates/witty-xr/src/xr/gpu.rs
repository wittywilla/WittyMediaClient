//! The graphics device OpenXR asks for, given to wgpu, and its images as wgpu textures.

use std::ffi::CStr;
use std::mem::ManuallyDrop;
use std::time::Duration;

use ash::vk::{self, Handle};
use openxr as xr;
use wgpu_hal::vulkan as hal;

use super::words;
use crate::sheet::PAINT;

/// `VK_FORMAT_R8G8B8A8_SRGB`, which every runtime with Vulkan has.
const SRGB: u32 = vk::Format::R8G8B8A8_SRGB.as_raw() as u32;

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
    /// What the session is made with.
    pub binding: xr::vulkan::SessionCreateInfo,
    // The device goes before what it was made from.
    _adapter: wgpu::Adapter,
    _instance: wgpu::Instance,
}

impl Gpu {
    pub fn new(instance: &xr::Instance, system: xr::SystemId) -> Result<Self, String> {
        let needs = instance
            .graphics_requirements::<xr::Vulkan>(system)
            .map_err(|error| words("The headset's graphics", error))?;
        // As wgpu makes its own. It picks its functions by what the *card* can do, and a driver only gives those of the
        // version the instance asked for: with less than this the first frame ends the app.
        let version = vk::API_VERSION_1_3;
        if needs.min_api_version_supported > xr::Version::new(1, 3, u32::MAX) {
            return Err("The headset software needs a newer Vulkan than this app draws with.".into());
        }
        let flags = wgpu::InstanceFlags::from_build_config().with_env();
        // SAFETY: the calls follow XR_KHR_vulkan_enable2: OpenXR makes the instance and the device from what wgpu says it
        // needs, and wgpu gets both with exactly those extensions and features. What each made outlives what is made from
        // it: wgpu's objects are the owners (no drop callback), and they are dropped in this struct's order, after the
        // session (see `session.rs`).
        unsafe {
            let entry = ash::Entry::load().map_err(|error| {
                format!("This computer has no Vulkan driver, which a headset needs. Install the graphics card's own driver. ({error})")
            })?;
            let extensions = hal::Instance::desired_extensions(&entry, version, flags).map_err(|e| e.to_string())?;
            let names: Vec<_> = extensions.iter().map(|name| name.as_ptr()).collect();
            let app = vk::ApplicationInfo::default().application_name(c"WittyMediaClient").api_version(version);
            let create = vk::InstanceCreateInfo::default().application_info(&app).enabled_extension_names(&names);
            #[expect(clippy::missing_transmute_annotations, reason = "the same C function in two crates' types")]
            let load = std::mem::transmute(entry.static_fn().get_instance_proc_addr);
            let raw = instance
                .create_vulkan_instance(system, load, (&raw const create).cast())
                .map_err(|error| words("The headset's graphics didn't start", error))?
                .map_err(|code| format!("Vulkan didn't start: {:?}", vk::Result::from_raw(code)))?;
            let vk_instance = ash::Instance::load(entry.static_fn(), vk::Instance::from_raw(raw as usize as u64));
            let physical = instance
                .vulkan_graphics_device(system, raw)
                .map_err(|error| words("The graphics card the headset is on", error))?;
            let vk_physical = vk::PhysicalDevice::from_raw(physical as usize as u64);

            let hal_instance = hal::Instance::from_raw(
                entry.clone(),
                vk_instance.clone(),
                version,
                android_version(),
                None,
                extensions,
                flags,
                wgpu::MemoryBudgetThresholds::default(),
                false,
                None,
            )
            .map_err(|error| error.to_string())?;
            let exposed =
                hal_instance.expose_adapter(vk_physical).ok_or("The graphics card is too old to draw with.")?;
            let info = exposed.info.clone();
            let features = wgpu::Features::empty();
            let limits =
                wgpu::Limits::downlevel_webgl2_defaults().using_resolution(exposed.capabilities.limits.clone());
            let device_extensions: Vec<&'static CStr> = exposed.adapter.required_device_extensions(features);
            let mut device_features = exposed.adapter.physical_device_features(&device_extensions, features);
            let family = vk_instance
                .get_physical_device_queue_family_properties(vk_physical)
                .iter()
                .position(|family| family.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .ok_or("The graphics card can't draw.")? as u32;
            let families = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
            let names: Vec<_> = device_extensions.iter().map(|name| name.as_ptr()).collect();
            let create = vk::DeviceCreateInfo::default().queue_create_infos(&families).enabled_extension_names(&names);
            let create = device_features.add_to_device_create(create);
            let raw_device = instance
                .create_vulkan_device(system, load, physical, (&raw const create).cast())
                .map_err(|error| words("The headset's graphics didn't start", error))?
                .map_err(|code| format!("The graphics card didn't start: {:?}", vk::Result::from_raw(code)))?;
            let vk_device = ash::Device::load(vk_instance.fp_v1_0(), vk::Device::from_raw(raw_device as usize as u64));
            let memory = wgpu::MemoryHints::MemoryUsage;
            let open = exposed
                .adapter
                .device_from_raw(vk_device, None, &device_extensions, features, &limits, &memory, family, 0)
                .map_err(|error| error.to_string())?;
            let wgpu_instance = wgpu::Instance::from_hal::<wgpu_hal::api::Vulkan>(hal_instance);
            let adapter = wgpu_instance.create_adapter_from_hal(exposed);
            let (device, queue) = adapter
                .create_device_from_hal(
                    open,
                    &wgpu::DeviceDescriptor {
                        label: Some("headset"),
                        required_features: features,
                        required_limits: limits,
                        memory_hints: memory,
                        ..Default::default()
                    },
                )
                .map_err(|error| error.to_string())?;
            let binding = xr::vulkan::SessionCreateInfo {
                instance: raw,
                physical_device: physical,
                device: raw_device,
                queue_family_index: family,
                queue_index: 0,
            };
            Ok(Self { device, queue, info, binding, _adapter: adapter, _instance: wgpu_instance })
        }
    }
}

/// Android's API level, which wgpu asks for some drivers' faults. 0 elsewhere.
fn android_version() -> u32 {
    #[cfg(target_os = "android")]
    {
        // The system's C library has it from API 29 and the app needs 32; the `libc` crate doesn't declare it.
        unsafe extern "C" {
            fn android_get_device_api_level() -> std::ffi::c_int;
        }
        // SAFETY: it reads one number of the system's.
        unsafe { android_get_device_api_level() }.max(0) as u32
    }
    #[cfg(not(target_os = "android"))]
    0
}

/// The images of one OpenXR swapchain, as wgpu has them.
pub struct Chain {
    // The textures only borrow the images: they go first.
    images: ManuallyDrop<Vec<wgpu::Texture>>,
    views: ManuallyDrop<Vec<wgpu::TextureView>>,
    pub swapchain: xr::Swapchain<xr::Vulkan>,
    device: wgpu::Device,
    pub size: (u32, u32),
    held: bool,
}

impl Chain {
    /// `layers` is 2 for both eyes. `painted` gives views that are painted on as a screen is ([`PAINT`]), and otherwise the
    /// hardware turns light into that.
    pub fn new(
        session: &xr::Session<xr::Vulkan>,
        device: &wgpu::Device,
        size: (u32, u32),
        layers: u32,
        painted: bool,
    ) -> Result<Self, String> {
        let formats = session.enumerate_swapchain_formats().map_err(|error| words("The headset's pictures", error))?;
        if !formats.contains(&SRGB) {
            return Err("The headset software takes no pictures this app can make.".into());
        }
        let mut usage = xr::SwapchainUsageFlags::COLOR_ATTACHMENT | xr::SwapchainUsageFlags::SAMPLED;
        if painted {
            usage |= xr::SwapchainUsageFlags::MUTABLE_FORMAT;
        }
        let swapchain = session
            .create_swapchain(&xr::SwapchainCreateInfo {
                create_flags: xr::SwapchainCreateFlags::EMPTY,
                usage_flags: usage,
                format: SRGB,
                sample_count: 1,
                width: size.0,
                height: size.1,
                face_count: 1,
                array_size: layers,
                mip_count: 1,
            })
            .map_err(|error| words("A picture for the headset", error))?;
        let raw = swapchain.enumerate_images().map_err(|error| words("The headset's pictures", error))?;
        let extent = wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: layers };
        let others: &[wgpu::TextureFormat] = if painted { &[PAINT] } else { &[] };
        let images: Vec<wgpu::Texture> = raw
            .into_iter()
            .map(|image| {
                let hal_desc = wgpu_hal::TextureDescriptor {
                    label: Some("headset's picture"),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUses::COLOR_TARGET | wgpu::TextureUses::RESOURCE,
                    memory_flags: wgpu_hal::MemoryFlags::empty(),
                    view_formats: others.to_vec(),
                };
                let desc = wgpu::TextureDescriptor {
                    label: Some("headset's picture"),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: others,
                };
                // SAFETY: the image is the swapchain's, made as described on this same device. The callback keeps wgpu from
                // destroying it, and the textures go before the swapchain does (`Drop`).
                unsafe {
                    let hal_device =
                        device.as_hal::<wgpu_hal::api::Vulkan>().ok_or("The graphics device went away.")?;
                    let texture = hal_device.texture_from_raw(
                        vk::Image::from_raw(image),
                        &hal_desc,
                        Some(Box::new(|| {})),
                        hal::TextureMemory::External,
                    );
                    drop(hal_device);
                    Ok(device.create_texture_from_hal::<wgpu_hal::api::Vulkan>(
                        texture,
                        &desc,
                        wgpu::TextureUses::UNINITIALIZED,
                    ))
                }
            })
            .collect::<Result<_, String>>()?;
        // One view an image and layer, layers together.
        let views = images
            .iter()
            .flat_map(|image| {
                (0..layers).map(|layer| {
                    image.create_view(&wgpu::TextureViewDescriptor {
                        format: painted.then_some(PAINT),
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_array_layer: layer,
                        array_layer_count: Some(1),
                        ..Default::default()
                    })
                })
            })
            .collect();
        Ok(Self {
            images: ManuallyDrop::new(images),
            views: ManuallyDrop::new(views),
            swapchain,
            device: device.clone(),
            size,
            held: false,
        })
    }

    fn layers(&self) -> usize {
        self.views.len() / self.images.len().max(1)
    }

    /// The next image, once the compositor is done with it: a view for each layer.
    pub fn begin_all(&mut self) -> Result<Vec<wgpu::TextureView>, String> {
        let at = self.swapchain.acquire_image().map_err(|error| words("The next picture", error))? as usize;
        self.swapchain
            .wait_image(xr::Duration::from_nanos(Duration::from_millis(500).as_nanos() as i64))
            .map_err(|error| words("The next picture", error))?;
        self.held = true;
        let layers = self.layers();
        Ok(self.views[at * layers..(at + 1) * layers].to_vec())
    }

    pub fn begin(&mut self) -> Result<wgpu::TextureView, String> {
        self.begin_all().map(|mut views| views.remove(0))
    }

    /// What was drawn has been handed in.
    pub fn sent(&mut self) {
        if std::mem::take(&mut self.held)
            && let Err(error) = self.swapchain.release_image()
        {
            log::warn!("{}", words("A picture wasn't taken", error));
        }
    }

    pub fn any(&self) -> &wgpu::TextureView {
        &self.views[0]
    }
}

impl Drop for Chain {
    fn drop(&mut self) {
        self.sent();
        // The graphics card may still be drawing on them.
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        // SAFETY: neither is used after this, and both go before the swapchain whose images they are.
        unsafe {
            ManuallyDrop::drop(&mut self.views);
            ManuallyDrop::drop(&mut self.images);
        }
        let _ = self.device.poll(wgpu::PollType::Poll);
    }
}
