//! The loop: waits for the runtime's frame, reads the hands, tells the stage, draws what changed, and hands in the layers.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use openxr as xr;
use witty_client::Client;
use witty_shell::hosted::Hosted;

use super::input::Hands;
use super::{Chain, Gpu, fov, pose, posef, words};
use crate::board::Kit;
use crate::render::{Painter, Targets};
use crate::sheet::{Kind, Sheet, Sheets};
use crate::space::{Eye, Pose, Shape, Which};
use crate::stage::{Can, FINE_DENSITY, QUEST_DENSITY, Seen, Stage};

const VIEWS: xr::ViewConfigurationType = xr::ViewConfigurationType::PRIMARY_STEREO;

/// What the system starts the app with.
pub struct Start {
    #[cfg(target_os = "android")]
    pub android: witty_shell::AndroidApp,
    pub folder: Option<PathBuf>,
    pub language: String,
    /// The computer's mouse and keyboard.
    #[cfg(not(target_os = "android"))]
    pub desk: crate::desk::Desk,
}

/// What this runtime shows by itself.
#[derive(Clone, Copy, Debug, Default)]
struct Shows {
    cylinder: bool,
    equirect: bool,
}

impl Shows {
    fn shape(self, shape: &Shape) -> bool {
        match shape {
            Shape::Panel { radius, .. } => !radius.is_finite() || self.cylinder,
            Shape::Sphere { .. } => self.equirect,
        }
    }
}

struct Layers<'a> {
    session: &'a xr::Session<xr::Vulkan>,
    shows: Shows,
}

impl Sheets for Layers<'_> {
    fn make(&mut self, device: &wgpu::Device, _: Which, size: (u32, u32), shape: &Shape) -> Result<Sheet, String> {
        if !self.layers(shape) {
            return Ok(Sheet::own(device, size));
        }
        let chain = Chain::new(self.session, device, size, 1, true)?;
        Ok(Sheet { size, drawn: false, layered: true, kind: Kind::Chain(chain) })
    }

    fn layers(&self, shape: &Shape) -> bool {
        self.shows.shape(shape)
    }
}

/// Seeing the real room.
struct Real {
    _pass: xr::Passthrough,
    layer: xr::PassthroughLayerFB,
    runs: bool,
}

impl Real {
    fn new(session: &xr::Session<xr::Vulkan>) -> xr::Result<Self> {
        // Running from the start: `Passthrough::start` of openxr 0.23 calls the system's *pause*. Only the layer is paused
        // and resumed after this.
        let pass = session.create_passthrough(xr::PassthroughFlagsFB::IS_RUNNING_AT_CREATION)?;
        let layer = session.create_passthrough_layer(
            &pass,
            xr::PassthroughFlagsFB::EMPTY,
            xr::PassthroughLayerPurposeFB::RECONSTRUCTION,
        )?;
        Ok(Self { _pass: pass, layer, runs: false })
    }

    /// Shows the cameras' picture or not. Whether the headset turns its cameras off for a paused layer is up to it.
    fn run(&mut self, on: bool) {
        if self.runs != on {
            self.runs = on;
            let _ = if on { self.layer.resume() } else { self.layer.pause() };
        }
    }
}

fn entry(#[allow(unused)] start: &Start) -> Result<xr::Entry, String> {
    #[cfg(all(not(target_os = "android"), feature = "built-in-loader"))]
    return xr::Entry::linked(&()).map_err(|error| words("The headset software", error));
    #[cfg(all(not(target_os = "android"), not(feature = "built-in-loader")))]
    // SAFETY: the loader the system has, which is Khronos' own.
    return unsafe { xr::Entry::load(&()) }.map_err(|error| format!("OpenXR's loader isn't on this computer: {error}"));
    #[cfg(target_os = "android")]
    // SAFETY: the activity and the VM are the system's own, and live as long as the app does; the loader is the one in
    // this app's package.
    unsafe {
        let platform = xr::AndroidPlatformInfo::new(start.android.vm_as_ptr(), start.android.activity_as_ptr());
        xr::Entry::load(&platform).map_err(|error| format!("The headset software didn't load: {error}"))
    }
}

fn instance(start: &Start) -> Result<(xr::Instance, xr::ExtensionSet), String> {
    let entry = entry(start)?;
    let have = entry.enumerate_extensions().map_err(|error| words("The headset software", error))?;
    if !have.khr_vulkan_enable2 {
        return Err("The headset software doesn't work with Vulkan, which this app draws with.".into());
    }
    let mut want = xr::ExtensionSet::default();
    want.khr_vulkan_enable2 = true;
    want.khr_composition_layer_cylinder = have.khr_composition_layer_cylinder;
    want.khr_composition_layer_equirect2 = have.khr_composition_layer_equirect2;
    want.ext_hand_tracking = have.ext_hand_tracking;
    want.ext_hand_interaction = have.ext_hand_interaction;
    want.ext_eye_gaze_interaction = have.ext_eye_gaze_interaction;
    want.ext_hp_mixed_reality_controller = have.ext_hp_mixed_reality_controller;
    want.fb_touch_controller_pro = have.fb_touch_controller_pro;
    want.meta_touch_controller_plus = have.meta_touch_controller_plus;
    want.ext_samsung_odyssey_controller = have.ext_samsung_odyssey_controller;
    want.htc_vive_cosmos_controller_interaction = have.htc_vive_cosmos_controller_interaction;
    want.htc_vive_focus3_controller_interaction = have.htc_vive_focus3_controller_interaction;
    want.bd_controller_interaction = have.bd_controller_interaction;
    want.bd_ultra_controller_interaction = have.bd_ultra_controller_interaction;
    want.msft_hand_interaction = have.msft_hand_interaction;
    want.fb_passthrough = have.fb_passthrough;
    want.fb_display_refresh_rate = have.fb_display_refresh_rate;
    #[cfg(target_os = "android")]
    {
        want.khr_android_create_instance = true;
    }
    let about = xr::ApplicationInfo {
        application_name: "WittyMediaClient",
        application_version: 1,
        engine_name: "witty-xr",
        engine_version: 1,
        api_version: xr::Version::new(1, 0, 0),
    };
    #[cfg(not(target_os = "android"))]
    let made = entry.create_instance(&about, &want, &[], &());
    #[cfg(target_os = "android")]
    // SAFETY: as in `entry`.
    let made = {
        let platform =
            unsafe { xr::AndroidPlatformInfo::new(start.android.vm_as_ptr(), start.android.activity_as_ptr()) };
        entry.create_instance(&about, &want, &[], &platform)
    };
    made.map(|made| (made, want)).map_err(|error| words("The headset software didn't start", error))
}

/// Whether this headset follows the eyes. The crate has no call for it.
fn sees_eyes(instance: &xr::Instance, system: xr::SystemId) -> bool {
    let mut eyes = xr::sys::SystemEyeGazeInteractionPropertiesEXT {
        ty: xr::sys::SystemEyeGazeInteractionPropertiesEXT::TYPE,
        next: std::ptr::null_mut(),
        supports_eye_gaze_interaction: false.into(),
    };
    // SAFETY: a structure of numbers and arrays of them, for which all zeroes is a value.
    let mut about: xr::sys::SystemProperties = unsafe { std::mem::zeroed() };
    about.ty = xr::sys::SystemProperties::TYPE;
    about.next = (&raw mut eyes).cast();
    // SAFETY: the instance and system are live, and both structures outlive the call, with their types set.
    let said = unsafe { (instance.fp().get_system_properties)(instance.as_raw(), system, &raw mut about) };
    said == xr::sys::Result::SUCCESS && bool::from(eyes.supports_eye_gaze_interaction)
}

/// Quest gives what the eyes look at only once the person has said yes to the system's question.
#[cfg(target_os = "android")]
fn ask_eyes(app: &witty_shell::AndroidApp) {
    use jni::objects::JObject;
    use jni::{JavaVM, jni_sig, jni_str};
    // SAFETY: the VM and the activity the system gave the app, which live as long as the app does.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let asked = vm.attach_current_thread(|env| {
        // SAFETY: as above.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let asked = env.call_method(&activity, jni_str!("askEyes"), jni_sig!("()V"), &[]).map(drop);
        if asked.is_err() {
            env.exception_clear();
        }
        // It isn't ours to let go of.
        let _ = activity.into_raw();
        asked
    });
    if let Err(error) = asked {
        log::warn!("The system couldn't be asked about the eyes: {error}");
    }
}

/// Runs the app in the headset until it is left.
pub fn run(start: Start, make: impl FnOnce(witty_shell::Waker) -> Client) -> Result<(), String> {
    let (instance, exts) = instance(&start)?;
    if let Ok(about) = instance.properties() {
        log::info!("Headset software: {} {}", about.runtime_name, about.runtime_version);
    }
    let system = instance.system(xr::FormFactor::HEAD_MOUNTED_DISPLAY).map_err(|error| words("The headset", error))?;
    let gpu = Gpu::new(&instance, system)?;
    log::info!("Drawing on {} ({:?})", gpu.info.name, gpu.info.backend);
    // SAFETY: the binding is of the device made for this instance and system, which `gpu` keeps until after the session.
    let (session, mut waiter, mut stream) = unsafe { instance.create_session::<xr::Vulkan>(system, &gpu.binding) }
        .map_err(|error| words("The headset", error))?;

    let blends = instance.enumerate_environment_blend_modes(system, VIEWS).unwrap_or_default();
    let shows = Shows { cylinder: exts.khr_composition_layer_cylinder, equirect: exts.khr_composition_layer_equirect2 };
    let mut real = exts.fb_passthrough.then(|| Real::new(&session)).and_then(Result::ok);
    let through = blends.contains(&xr::EnvironmentBlendMode::ALPHA_BLEND);
    let rates = if exts.fb_display_refresh_rate {
        session.enumerate_display_refresh_rates().unwrap_or_default()
    } else {
        Vec::new()
    };
    // Under 72 a turn of the head begins to blur.
    let rates: Vec<f32> = rates.into_iter().filter(|rate| *rate >= 71.5).collect();
    let can = Can {
        real: real.is_some() || through,
        rates: rates.iter().map(|rate| rate.round() as u32).collect(),
        language: start.language.clone(),
        film: if cfg!(target_os = "android") { 4096 } else { 5760 },
        density: if cfg!(target_os = "android") { QUEST_DENSITY } else { FINE_DENSITY },
        eyes: exts.ext_eye_gaze_interaction && sees_eyes(&instance, system),
    };
    let tracked = exts.ext_hand_tracking && instance.supports_hand_tracking(system).unwrap_or(false);
    let mut hands = Hands::new(&instance, &session, &exts, tracked, can.eyes)?;
    let base = session
        .create_reference_space(xr::ReferenceSpaceType::LOCAL, xr::Posef::IDENTITY)
        .map_err(|error| words("The headset's place", error))?;
    // Where the real floor is, for what stands on it.
    let floor = session.create_reference_space(xr::ReferenceSpaceType::STAGE, xr::Posef::IDENTITY).ok();
    let view = session
        .create_reference_space(xr::ReferenceSpaceType::VIEW, xr::Posef::IDENTITY)
        .map_err(|error| words("The headset's place", error))?;

    let sizes = instance
        .enumerate_view_configuration_views(system, VIEWS)
        .map_err(|error| words("The headset's display", error))?;
    let most = gpu.device.limits().max_texture_dimension_2d;
    let size = sizes.first().map_or((1680, 1760), |view| {
        (view.recommended_image_rect_width.clamp(64, most), view.recommended_image_rect_height.clamp(64, most))
    });
    let mut eyes = Chain::new(&session, &gpu.device, size, 2, false)?;
    let mut painter = Painter::new(&gpu.device, &gpu.queue);

    #[cfg(target_os = "android")]
    witty_shell::hosted::started(start.android.clone());
    let hosted = Hosted::new(Stage::viewport(), || {}, make);
    let mut stage = Stage::new(hosted, start.folder.clone(), can);
    let choose = |rate: Option<u32>| {
        let rate = match rate {
            Some(chosen) => rates.iter().copied().find(|rate| rate.round() as u32 == chosen),
            None => rates.iter().copied().reduce(f32::max),
        };
        if let Some(rate) = rate
            && let Err(error) = session.request_display_refresh_rate(rate)
        {
            log::warn!("{}", words("The display's rate wasn't changed", error));
        }
    };

    let mut events = xr::EventDataBuffer::new();
    let (mut running, mut visible, mut leaving) = (false, false, false);
    let mut before = Instant::now();
    let mut head = None;
    let result = 'whole: loop {
        #[cfg(target_os = "android")]
        if android(&start.android, &mut stage, running) {
            break Ok(());
        }
        loop {
            let event = match instance.poll_event(&mut events) {
                Ok(Some(event)) => event,
                Ok(None) => break,
                Err(error) => break 'whole Err(words("The headset", error)),
            };
            match event {
                xr::Event::SessionStateChanged(change) => {
                    let state = change.state();
                    log::info!("Headset: {state:?}");
                    match state {
                        xr::SessionState::READY => {
                            if let Err(error) = session.begin(VIEWS) {
                                break 'whole Err(words("The headset", error));
                            }
                            running = true;
                            choose(stage.prefs.rate);
                        }
                        xr::SessionState::STOPPING => {
                            running = false;
                            let _ = session.end();
                        }
                        xr::SessionState::EXITING => break 'whole Ok(()),
                        xr::SessionState::LOSS_PENDING => {
                            break 'whole Err("The headset was disconnected.".into());
                        }
                        _ => {}
                    }
                    // Without focus the runtime's own menu is over the app, and it goes on behind that.
                    let seen = matches!(state, xr::SessionState::VISIBLE | xr::SessionState::FOCUSED);
                    if seen != visible {
                        visible = seen;
                        stage.worn(seen);
                    }
                }
                xr::Event::InstanceLossPending(_) => break 'whole Err("The headset software stopped.".into()),
                // The person recentred with the headset's own button: what was in front is again.
                xr::Event::ReferenceSpaceChangePending(change)
                    if change.reference_space_type() == xr::ReferenceSpaceType::LOCAL =>
                {
                    stage.moved();
                }
                _ => {}
            }
        }
        if !running {
            #[cfg(not(target_os = "android"))]
            if start.desk.take().quit {
                break Ok(());
            }
            // Still ticks, so that a paused film is kept and a party hears of it.
            stage.step(&Default::default(), None, 0.0);
            std::thread::sleep(Duration::from_millis(100));
            before = Instant::now();
            continue;
        }

        let frame = match waiter.wait() {
            Ok(frame) => frame,
            Err(error) => break Err(words("The headset", error)),
        };
        if let Err(error) = stream.begin() {
            break Err(words("The headset", error));
        }
        let time = frame.predicted_display_time;
        let dt = before.elapsed().as_secs_f32().min(0.1);
        before = Instant::now();
        #[cfg(not(target_os = "android"))]
        let input = {
            let mut input = hands.read(&session, &base, head, time, stage.prefs.look_to_point);
            let came = start.desk.take();
            leaving |= came.quit && session.request_exit().is_ok();
            stage.desk(came, &mut input);
            input
        };
        #[cfg(target_os = "android")]
        let input = hands.read(&session, &base, head, time, stage.prefs.look_to_point);
        if let Ok(found) = view.locate(&base, time) {
            let both = xr::SpaceLocationFlags::POSITION_VALID | xr::SpaceLocationFlags::ORIENTATION_VALID;
            if found.location_flags.contains(both) {
                head = Some(pose(found.pose));
            }
        }
        if let Some(Ok(found)) = floor.as_ref().map(|floor| floor.locate(&base, time))
            && found.location_flags.contains(xr::SpaceLocationFlags::POSITION_VALID)
        {
            stage.set_floor(found.pose.position.y);
        }
        let out = stage.step(&input, head, dt);
        for (hand, strength) in out.buzz.into_iter().enumerate() {
            if strength > 0.0 {
                hands.buzz(&session, hand, strength);
            }
        }
        if let Some(rate) = out.rate {
            choose(rate);
        }
        #[cfg(target_os = "android")]
        if out.ask_eyes {
            ask_eyes(&start.android);
        }
        if out.quit && !std::mem::replace(&mut leaving, true) && session.request_exit().is_err() {
            break Ok(());
        }

        let mut drawn = None;
        if frame.should_render {
            match draw(&session, &gpu, &mut stage, &mut painter, &mut eyes, &base, shows, time, dt) {
                Ok(done) => drawn = Some(done),
                // One picture that couldn't be drawn isn't the end: the next may.
                Err(error) => log::error!("{error}"),
            }
        }
        let is_real = drawn.as_ref().is_some_and(|(seen, _)| seen.is_real());
        if let Some(real) = &mut real {
            real.run(is_real);
        }
        let blend = if is_real && real.is_none() {
            xr::EnvironmentBlendMode::ALPHA_BLEND
        } else {
            blends.first().copied().unwrap_or(xr::EnvironmentBlendMode::OPAQUE)
        };
        let ended = match &drawn {
            Some((seen, views)) => {
                let real = real.as_ref().filter(|_| is_real);
                hand_in(&mut stream, &stage, seen, views, &eyes, &base, real, time, blend)
            }
            None => stream.end(time, blend, &[]),
        };
        if let Err(error) = ended {
            break Err(words("The headset didn't take the picture", error));
        }
        let _ = gpu.device.poll(wgpu::PollType::Poll);
    };
    stage.close();
    // Everything that draws goes before the session, and that before the device.
    drop((stage, painter, eyes, hands, floor));
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    drop((real, base, view, waiter, stream, session));
    drop(gpu);
    result
}

/// Draws the surfaces that changed, and the room for both eyes.
#[expect(clippy::too_many_arguments, reason = "each is owned by the loop")]
fn draw(
    session: &xr::Session<xr::Vulkan>,
    gpu: &Gpu,
    stage: &mut Stage,
    painter: &mut Painter,
    eyes: &mut Chain,
    base: &xr::Space,
    shows: Shows,
    time: xr::Time,
    dt: f32,
) -> Result<(Seen, Vec<xr::View>), String> {
    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("surfaces") });
    let mut layers = Layers { session, shows };
    let mut kit = Kit { device: &gpu.device, queue: &gpu.queue, encoder: &mut encoder, sheets: &mut layers };
    let surfaces = stage.draw(&mut kit, dt);
    // What was begun has to be handed in and given back, whether all of it went well or not.
    gpu.queue.submit([encoder.finish()]);
    stage.sent();
    surfaces?;

    stage.hand_over(painter, &gpu.device, &gpu.queue);
    let seen = stage.seen();
    // As late as it can be, for where the head really is.
    let (_, views) = session.locate_views(VIEWS, time, base).map_err(|error| words("Where the eyes are", error))?;
    let [left, right] = views[..] else { return Err("The headset doesn't have two eyes.".into()) };
    let back = stage.base().inverse();
    let both = [left, right].map(|view| Eye { pose: back.then(&pose(view.pose)), fov: fov(view.fov) });
    let targets = eyes.begin_all()?;
    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("room") });
    let [one, two] = &targets[..] else { return Err("The headset's picture isn't for two eyes.".into()) };
    let targets = Targets { eyes: [one, two], size: eyes.size, flat: false };
    painter.draw(&gpu.device, &gpu.queue, &mut encoder, &targets, &both, &seen.world());
    gpu.queue.submit([encoder.finish()]);
    eyes.sent();
    Ok((seen, views))
}

fn visibility(eye: usize) -> xr::EyeVisibility {
    if eye == 0 { xr::EyeVisibility::LEFT } else { xr::EyeVisibility::RIGHT }
}

/// Which part of a picture, in pixels.
fn rect(size: (u32, u32), part: [f32; 4]) -> xr::Rect2Di {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let (left, top) = ((part[0] * w).round() as i32, (part[1] * h).round() as i32);
    xr::Rect2Di {
        offset: xr::Offset2Di { x: left, y: top },
        extent: xr::Extent2Di {
            width: ((part[0] + part[2]) * w).round() as i32 - left,
            height: ((part[1] + part[3]) * h).round() as i32 - top,
        },
    }
}

enum Layer<'a> {
    Quad(xr::CompositionLayerQuad<'a, xr::Vulkan>),
    Cylinder(xr::CompositionLayerCylinderKHR<'a, xr::Vulkan>),
    Equirect(xr::CompositionLayerEquirect2KHR<'a, xr::Vulkan>),
}

/// Hands in the frame: the real room, the surfaces from the back to the front, and the room over them with its holes.
#[expect(clippy::too_many_arguments, reason = "each is owned by the loop")]
fn hand_in(
    stream: &mut xr::FrameStream<xr::Vulkan>,
    stage: &Stage,
    seen: &Seen,
    views: &[xr::View],
    eyes: &Chain,
    space: &xr::Space,
    real: Option<&Real>,
    time: xr::Time,
    blend: xr::EnvironmentBlendMode,
) -> xr::Result<()> {
    let home = stage.base();
    let mut surfaces: Vec<_> =
        seen.surfaces.iter().filter(|surface| surface.seen > 0.0 && seen.layered.contains(&surface.which)).collect();
    surfaces.sort_by_key(|surface| surface.which);
    let mut layers = Vec::new();
    for surface in surfaces {
        let Some(chain) = stage.chain(surface.which) else { continue };
        let place: Pose = home.then(&surface.pose);
        let flags = if surface.opaque {
            xr::CompositionLayerFlags::EMPTY
        } else {
            xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA
        };
        // Both eyes see the same of it, so one layer does for both.
        let same = surface.parts[0] == surface.parts[1];
        for eye in 0..if same { 1 } else { 2 } {
            let sees = if same { xr::EyeVisibility::BOTH } else { visibility(eye) };
            let image = xr::SwapchainSubImage::new()
                .swapchain(&chain.swapchain)
                .image_array_index(0)
                .image_rect(rect(surface.size, surface.parts[eye]));
            layers.push(match surface.shape {
                Shape::Panel { size, radius } if radius.is_finite() => {
                    // A cylinder's place is its axis, and a panel's the middle of its picture.
                    let axis = place.then(&Pose { at: glam::Vec3::Z * radius, ..Pose::IDENTITY });
                    Layer::Cylinder(
                        xr::CompositionLayerCylinderKHR::new()
                            .layer_flags(flags)
                            .space(space)
                            .eye_visibility(sees)
                            .sub_image(image)
                            .pose(posef(&axis))
                            .radius(radius)
                            .central_angle(size.x / radius)
                            .aspect_ratio(size.x / size.y),
                    )
                }
                Shape::Panel { size, .. } => Layer::Quad(
                    xr::CompositionLayerQuad::new()
                        .layer_flags(flags)
                        .space(space)
                        .eye_visibility(sees)
                        .sub_image(image)
                        .pose(posef(&place))
                        .size(xr::Extent2Df { width: size.x, height: size.y }),
                ),
                Shape::Sphere { radius, across, up, down } => Layer::Equirect(
                    xr::CompositionLayerEquirect2KHR::new()
                        .layer_flags(flags)
                        .space(space)
                        .eye_visibility(sees)
                        .sub_image(image)
                        .pose(posef(&place))
                        .radius(radius)
                        .central_horizontal_angle(across)
                        .upper_vertical_angle(up)
                        .lower_vertical_angle(down),
                ),
            });
        }
    }
    let whole = rect(eyes.size, crate::space::WHOLE);
    let both: Vec<_> = views
        .iter()
        .enumerate()
        .map(|(eye, view)| {
            let image =
                xr::SwapchainSubImage::new().swapchain(&eyes.swapchain).image_array_index(eye as u32).image_rect(whole);
            xr::CompositionLayerProjectionView::new().pose(view.pose).fov(view.fov).sub_image(image)
        })
        .collect();
    let room = xr::CompositionLayerProjection::new()
        .layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA)
        .space(space)
        .views(&both);
    // The crate has this layer's own builder but doesn't give it out.
    let through = real.map(|real| xr::sys::CompositionLayerPassthroughFB {
        ty: xr::sys::CompositionLayerPassthroughFB::TYPE,
        next: std::ptr::null(),
        flags: xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA,
        space: <xr::sys::Space as xr::sys::Handle>::NULL,
        layer_handle: xr::AsHandle::as_handle(&real.layer),
    });
    let mut all: Vec<&xr::CompositionLayerBase<'_, xr::Vulkan>> = Vec::with_capacity(layers.len() + 2);
    if let Some(through) = &through {
        // SAFETY: every composition layer begins with the base header, which is all the base type is, and it is only read
        // through its own type's tag. The crate has no conversion for this extension's layer, as it isn't made for one
        // graphics API.
        all.push(unsafe { &*(&raw const *through).cast::<xr::CompositionLayerBase<'_, xr::Vulkan>>() });
    }
    all.extend(layers.iter().map(|layer| -> &xr::CompositionLayerBase<'_, xr::Vulkan> {
        match layer {
            Layer::Quad(layer) => layer,
            Layer::Cylinder(layer) => layer,
            Layer::Equirect(layer) => layer,
        }
    }));
    all.push(&room);
    stream.end(time, blend, &all)
}

/// What the system says of the activity. Returns whether it is over.
#[cfg(target_os = "android")]
fn android(app: &witty_shell::AndroidApp, stage: &mut Stage, running: bool) -> bool {
    use winit::platform::android::activity::input::{InputEvent, KeyAction};
    use winit::platform::android::activity::{InputStatus, MainEvent, PollEvent};
    let mut over = false;
    let wait = if running { Duration::ZERO } else { Duration::from_millis(50) };
    app.poll_events(Some(wait), |event| {
        if matches!(event, PollEvent::Main(MainEvent::Destroy)) {
            over = true;
        }
    });
    // A game controller or a keyboard that is paired with the headset.
    if let Ok(mut events) = app.input_events_iter() {
        while events.next(|event| {
            let InputEvent::KeyEvent(key) = event else { return InputStatus::Unhandled };
            let down = key.action() == KeyAction::Down;
            let code = u32::from(key.key_code());
            // A game on the television takes the controller whole.
            let taken = stage.console_pad_key(code, down) || stage.hosted.android_pad(code, down);
            if taken { InputStatus::Handled } else { InputStatus::Unhandled }
        }) {}
    }
    over
}
