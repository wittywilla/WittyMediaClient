//! A module's view that keeps playing in a corner of the screen after the page it was on is left.
//!
//! The frame places the corner and draws its card (WittyScreens' `FrameState::corner`). What plays in it is a module's
//! web view, which a host draws in the rectangle the frame leaves for it. This app has no host yet, and says so by not
//! sending the `moduleViews` capability; what it keeps right is the state a host needs: which view is in the corner,
//! that Close stops it, and that opening its page takes it out of the corner without stopping it.

use witty_screens::FrameCorner;

/// A view that plays in the corner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CornerView {
    /// The view, as `<module>.<name>`.
    pub view: String,
    /// What it is called, for the buttons that open it and close it.
    pub label: String,
    /// The page it plays on, which opening it goes to.
    pub to: String,
}

impl CornerView {
    pub(crate) fn corner(&self) -> FrameCorner {
        FrameCorner { label: self.label.clone(), to: self.to.clone(), ..Default::default() }
    }
}

/// What draws and runs a module's views. Close in the corner tells it to stop one.
pub trait ViewHost {
    /// The view is to stop playing: Close was pressed in the corner, another view took its place, or the person signed
    /// out.
    fn stop(&mut self, view: &str);
}

/// Whether the corner is for this platform: Apple TV can't host a web view.
pub const fn corner_wanted(apple_tv: bool) -> bool {
    !apple_tv
}

/// Whether this build has a corner at all.
pub const SUPPORTED: bool = corner_wanted(cfg!(any(target_os = "tvos", vega)));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apple_tv_has_no_corner() {
        assert!(!corner_wanted(true));
        assert!(corner_wanted(false));
    }
}
