//! The one window, as big as the screen, as winit's trait has windows.

use std::sync::atomic::{AtomicBool, Ordering};

use winit::cursor::Cursor;
use winit::dpi::{PhysicalInsets, PhysicalPosition, PhysicalSize, Position, Size};
use winit::error::{NotSupportedError, RequestError};
use winit::icon::Icon;
use winit::monitor::{Fullscreen, MonitorHandle};
use winit::raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use winit::window::{
    CursorGrabMode, ImeCapabilities, ImeRequest, ImeRequestError, ResizeDirection, Theme, UserAttentionType, Window,
    WindowButtons, WindowId, WindowLevel, WindowType,
};

use crate::ffi;

pub const ID: WindowId = WindowId::from_raw(1);

/// Whether the window is to be drawn.
pub static REDRAW: AtomicBool = AtomicBool::new(false);

#[derive(Debug)]
pub struct Screen;

const NOT_HERE: NotSupportedError = NotSupportedError::new("a television has one window");

impl HasDisplayHandle for Screen {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::NotSupported)
    }
}

impl HasWindowHandle for Screen {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::NotSupported)
    }
}

impl Window for Screen {
    fn window_type(&self) -> WindowType {
        WindowType::Window
    }
    fn id(&self) -> WindowId {
        ID
    }
    // A television's pages are laid out 1080 points high: a 720p or 4K surface is scaled to that.
    fn scale_factor(&self) -> f64 {
        f64::from(self.surface_size().height) / 1080.0
    }
    fn request_redraw(&self) {
        if !REDRAW.swap(true, Ordering::AcqRel) {
            // SAFETY: it wakes whoever waits, from any thread.
            unsafe { ffi::vp_wake() };
        }
    }
    fn pre_present_notify(&self) {}
    fn reset_dead_keys(&self) {}
    fn surface_position(&self) -> PhysicalPosition<i32> {
        PhysicalPosition::new(0, 0)
    }
    fn outer_position(&self) -> Result<PhysicalPosition<i32>, RequestError> {
        Ok(PhysicalPosition::new(0, 0))
    }
    fn set_outer_position(&self, _: Position) {}
    fn surface_size(&self) -> PhysicalSize<u32> {
        let (mut width, mut height) = (0, 0);
        // SAFETY: both are written to, and stay for the call.
        unsafe { ffi::vp_window_size(&mut width, &mut height) };
        if width > 0 && height > 0 { PhysicalSize::new(width as u32, height as u32) } else { PhysicalSize::new(1920, 1080) }
    }
    fn request_surface_size(&self, _: Size) -> Option<PhysicalSize<u32>> {
        Some(self.surface_size())
    }
    fn outer_size(&self) -> PhysicalSize<u32> {
        self.surface_size()
    }
    fn safe_area(&self) -> PhysicalInsets<u32> {
        PhysicalInsets::new(0, 0, 0, 0)
    }
    fn set_min_surface_size(&self, _: Option<Size>) {}
    fn set_max_surface_size(&self, _: Option<Size>) {}
    fn surface_resize_increments(&self) -> Option<PhysicalSize<u32>> {
        None
    }
    fn set_surface_resize_increments(&self, _: Option<Size>) {}
    fn set_title(&self, _: &str) {}
    fn set_transparent(&self, _: bool) {}
    fn set_blur(&self, _: bool) {}
    fn set_visible(&self, _: bool) {}
    fn is_visible(&self) -> Option<bool> {
        Some(!crate::away::is_away())
    }
    fn set_resizable(&self, _: bool) {}
    fn is_resizable(&self) -> bool {
        false
    }
    fn set_enabled_buttons(&self, _: WindowButtons) {}
    fn enabled_buttons(&self) -> WindowButtons {
        WindowButtons::empty()
    }
    fn set_minimized(&self, _: bool) {}
    fn is_minimized(&self) -> Option<bool> {
        Some(false)
    }
    fn set_maximized(&self, _: bool) {}
    fn is_maximized(&self) -> bool {
        false
    }
    fn set_fullscreen(&self, _: Option<Fullscreen>) {}
    fn fullscreen(&self) -> Option<Fullscreen> {
        Some(Fullscreen::Borderless(None))
    }
    fn set_decorations(&self, _: bool) {}
    fn is_decorated(&self) -> bool {
        false
    }
    fn set_window_level(&self, _: WindowLevel) {}
    fn set_window_icon(&self, _: Option<Icon>) {}
    fn request_ime_update(&self, _: ImeRequest) -> Result<(), ImeRequestError> {
        // The app has a keyboard of its own for a television.
        Err(ImeRequestError::NotSupported)
    }
    fn ime_capabilities(&self) -> Option<ImeCapabilities> {
        None
    }
    fn focus_window(&self) {}
    fn has_focus(&self) -> bool {
        !crate::away::is_away()
    }
    fn request_user_attention(&self, _: Option<UserAttentionType>) {}
    fn set_theme(&self, _: Option<Theme>) {}
    fn theme(&self) -> Option<Theme> {
        None
    }
    fn set_content_protected(&self, _: bool) {}
    fn title(&self) -> String {
        String::new()
    }
    fn set_cursor(&self, _: Cursor) {}
    fn set_cursor_position(&self, _: Position) -> Result<(), RequestError> {
        Err(NOT_HERE.into())
    }
    fn set_cursor_grab(&self, _: CursorGrabMode) -> Result<(), RequestError> {
        Err(NOT_HERE.into())
    }
    fn set_cursor_visible(&self, _: bool) {}
    fn drag_window(&self) -> Result<(), RequestError> {
        Err(NOT_HERE.into())
    }
    fn drag_resize_window(&self, _: ResizeDirection) -> Result<(), RequestError> {
        Err(NOT_HERE.into())
    }
    fn show_window_menu(&self, _: Position) {}
    fn set_cursor_hittest(&self, _: bool) -> Result<(), RequestError> {
        Err(NOT_HERE.into())
    }
    fn current_monitor(&self) -> Option<MonitorHandle> {
        None
    }
    fn available_monitors(&self) -> Box<dyn Iterator<Item = MonitorHandle>> {
        Box::new(std::iter::empty())
    }
    fn primary_monitor(&self) -> Option<MonitorHandle> {
        None
    }
    fn rwh_06_display_handle(&self) -> &dyn HasDisplayHandle {
        self
    }
    fn rwh_06_window_handle(&self) -> &dyn HasWindowHandle {
        self
    }
}
