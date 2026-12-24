//! The system's own colour picker, on the systems that have one: an iPhone's, an iPad's and a Mac's. Everywhere the page
//! has its own colours and a field for a code; this is beside them.

/// Told each colour that is picked, as its red, green and blue. It may be called more than once: a Mac's stays open.
pub type Told = Box<dyn Fn([u8; 3])>;

pub const THERE: bool = cfg!(any(target_os = "ios", target_os = "visionos", target_os = "macos"));

#[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "macos")))]
pub fn pick(_: [u8; 3], _: Told) {}

#[cfg(any(target_os = "ios", target_os = "visionos"))]
pub use ios::pick;
#[cfg(target_os = "macos")]
pub use mac::pick;

/// A part of a colour, from the 0 to 1 the system has it in.
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "macos"))]
fn byte(part: f64) -> u8 {
    (part.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{NSColor, NSColorPanel, NSColorSpace};
    use objc2_foundation::{NSObject, NSObjectProtocol};

    use super::{Told, byte};

    define_class!(
        // SAFETY: NSObject asks nothing of a subclass, and this one has no `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "WittyColourTarget"]
        #[ivars = Told]
        struct Target;

        unsafe impl NSObjectProtocol for Target {}

        impl Target {
            #[unsafe(method(picked:))]
            fn picked(&self, panel: &NSColorPanel) {
                // One from a list, or a grey, is told as the screen's red, green and blue.
                let colour = panel.color().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace());
                if let Some(colour) = colour {
                    self.ivars()([colour.redComponent(), colour.greenComponent(), colour.blueComponent()].map(byte));
                }
            }
        }
    );

    thread_local! {
        /// The panel keeps its target weakly, so it is kept here until the next one.
        static TARGET: RefCell<Option<Retained<Target>>> = const { RefCell::new(None) };
    }

    pub fn pick(now: [u8; 3], told: Told) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let target = Target::alloc(mtm).set_ivars(told);
        // SAFETY: NSObject's `init` takes nothing and gives the object back.
        let target: Retained<Target> = unsafe { msg_send![super(target), init] };
        let panel = NSColorPanel::sharedColorPanel(mtm);
        // Setting the colour tells the target, so nobody is listening yet.
        // SAFETY: a target that is kept, and a method it has.
        unsafe { panel.setTarget(None) };
        let [red, green, blue] = now.map(|part| f64::from(part) / 255.0);
        panel.setColor(&NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, 1.0));
        panel.setShowsAlpha(false);
        // Once, when the mouse is let go: each is a step that can be undone.
        panel.setContinuous(false);
        let any: &AnyObject = &target;
        // SAFETY: as above.
        unsafe {
            panel.setAction(Some(sel!(picked:)));
            panel.setTarget(Some(any));
        }
        TARGET.with(|kept| kept.replace(Some(target)));
        panel.makeKeyAndOrderFront(None);
    }
}

#[cfg(any(target_os = "ios", target_os = "visionos"))]
mod ios {
    use std::cell::RefCell;

    use objc2::rc::Retained;
    use objc2::runtime::{Bool, ProtocolObject};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
    use objc2_foundation::{NSObject, NSObjectProtocol};
    use objc2_ui_kit::{UIColor, UIColorPickerViewController, UIColorPickerViewControllerDelegate};

    use super::{Told, byte};

    define_class!(
        // SAFETY: NSObject asks nothing of a subclass, and this one has no `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "WittyColourDelegate"]
        #[ivars = Told]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UIColorPickerViewControllerDelegate for Delegate {
            #[unsafe(method(colorPickerViewControllerDidFinish:))]
            fn finished(&self, picker: &UIColorPickerViewController) {
                let colour = picker.selectedColor();
                let [mut red, mut green, mut blue, mut alpha] = [0.0_f64; 4];
                // SAFETY: four places to write to, as the method asks.
                let read: Bool = unsafe {
                    msg_send![&*colour, getRed: &mut red, green: &mut green, blue: &mut blue, alpha: &mut alpha]
                };
                if read.as_bool() {
                    self.ivars()([red, green, blue].map(byte));
                }
            }
        }
    );

    thread_local! {
        static DELEGATE: RefCell<Option<Retained<Delegate>>> = const { RefCell::new(None) };
    }

    pub fn pick(now: [u8; 3], told: Told) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(front) = crate::picker::front(mtm) else { return };
        let delegate = Delegate::alloc(mtm).set_ivars(told);
        // SAFETY: NSObject's `init` takes nothing and gives the object back.
        let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
        let picker = UIColorPickerViewController::new(mtm);
        let [red, green, blue] = now.map(|part| f64::from(part) / 255.0);
        picker.setSelectedColor(&UIColor::colorWithRed_green_blue_alpha(red, green, blue, 1.0));
        picker.setSupportsAlpha(false);
        picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        DELEGATE.with(|kept| kept.replace(Some(delegate)));
        front.presentViewController_animated_completion(&picker, true, None);
    }
}
