//! H.264 decoded by Apple's VideoToolbox, which spares the battery and the heat of doing it on the processor.

use ffmpeg_next::ffi::{
    AVCodecContext, AVHWDeviceType, AVPixelFormat, av_frame_copy_props, av_hwdevice_ctx_create,
    av_hwframe_transfer_data, av_pix_fmt_desc_get,
};
use ffmpeg_next::{codec, frame};

/// `AV_PIX_FMT_FLAG_HWACCEL`.
const IN_GRAPHICS_MEMORY: u64 = 1 << 3;

/// The hardware's pictures where it offers them for this stream, the processor's otherwise.
extern "C" fn pick(_: *mut AVCodecContext, offered: *const AVPixelFormat) -> AVPixelFormat {
    // SAFETY: get_format is given a list ended by AV_PIX_FMT_NONE, and each name in it has a description or none.
    unsafe {
        let mut at = offered;
        while *at != AVPixelFormat::AV_PIX_FMT_NONE {
            if *at == AVPixelFormat::AV_PIX_FMT_VIDEOTOOLBOX {
                return *at;
            }
            at = at.add(1);
        }
        at = offered;
        while *at != AVPixelFormat::AV_PIX_FMT_NONE {
            let about = av_pix_fmt_desc_get(*at);
            if !about.is_null() && (*about).flags & IN_GRAPHICS_MEMORY == 0 {
                return *at;
            }
            at = at.add(1);
        }
        *offered
    }
}

/// Points a decoder that isn't open yet at the hardware. Where there is none it stays as it was.
pub(super) fn use_on(context: &mut codec::Context) {
    // SAFETY: the context isn't open, so these may be set. The device made here has one reference, which the context
    // takes over and lets go of when it is freed.
    unsafe {
        let context = context.as_mut_ptr();
        let mut device = std::ptr::null_mut();
        let kind = AVHWDeviceType::AV_HWDEVICE_TYPE_VIDEOTOOLBOX;
        if av_hwdevice_ctx_create(&mut device, kind, std::ptr::null(), std::ptr::null_mut(), 0) >= 0 {
            (*context).hw_device_ctx = device;
            (*context).get_format = Some(pick);
        }
    }
}

/// A picture as the processor can read it: brought over from graphics memory if that is where it is.
pub(super) fn in_memory(picture: frame::Video) -> Option<frame::Video> {
    // SAFETY: two live frames; the one written is empty.
    unsafe {
        if (*picture.as_ptr()).hw_frames_ctx.is_null() {
            return Some(picture);
        }
        let mut brought = frame::Video::empty();
        if av_hwframe_transfer_data(brought.as_mut_ptr(), picture.as_ptr(), 0) < 0 {
            return None;
        }
        av_frame_copy_props(brought.as_mut_ptr(), picture.as_ptr());
        Some(brought)
    }
}
