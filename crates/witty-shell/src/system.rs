//! What a window's app may ask of the system around it: put words on the clipboard, hand them to the share sheet, show a
//! folder in the file manager. Each is there on the systems that have it, and `can_*` says which, so a screen offers only
//! buttons that work.
//!
//! Desktop uses `arboard` and `open`, Android its own services through JNI, iPhone and iPad their pasteboard and share sheet.
//! Apple TV has none of them.

use std::path::Path;

/// Whether words can be put on the clipboard.
pub const fn can_copy() -> bool {
    !cfg!(target_os = "tvos")
}

/// Whether the system has a share sheet to hand words to.
pub const fn can_share() -> bool {
    cfg!(any(target_os = "android", target_os = "ios"))
}

/// Whether a folder can be shown in the file manager. A phone's app folder is the app's own, which nothing else opens.
pub const fn can_show_folder() -> bool {
    !cfg!(any(target_os = "android", target_os = "ios", target_os = "tvos"))
}

#[cfg(not(any(target_os = "android", target_os = "ios", target_os = "tvos")))]
mod platform {
    use std::path::Path;
    use std::sync::Mutex;

    /// Kept for as long as the app runs: on X11 the words are served by the program that copied them.
    static BOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

    pub fn copy(words: &str) -> Result<(), String> {
        let mut board = BOARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if board.is_none() {
            *board = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
        }
        let Some(board) = board.as_mut() else { return Err("no clipboard".into()) };
        board.set_text(words).map_err(|error| error.to_string())
    }

    pub fn share(_: &str, _: &str) -> Result<(), String> {
        Err("This system has no share sheet.".into())
    }

    pub fn show_folder(folder: &Path) -> Result<(), String> {
        open::that_detached(folder).map_err(|error| error.to_string())
    }
}

#[cfg(target_os = "android")]
mod platform {
    use std::path::Path;

    use jni::objects::{JObject, JValue};
    use jni::{JNIEnv, JavaVM};

    /// Runs something against the activity, on this thread attached to the JVM.
    fn with_activity(work: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<()>) -> Result<(), String> {
        let context = ndk_context::android_context();
        // SAFETY: the pointers are the JVM and the activity that the activity glue gave to `ndk_context`.
        let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }.map_err(|error| error.to_string())?;
        let mut env = vm.attach_current_thread().map_err(|error| error.to_string())?;
        // SAFETY: as above; a `JObject` doesn't own what it points at.
        let activity = unsafe { JObject::from_raw(context.context().cast()) };
        let result = work(&mut env, &activity);
        if result.is_err() {
            let _ = env.exception_clear();
        }
        result.map_err(|error| error.to_string())
    }

    pub fn copy(words: &str) -> Result<(), String> {
        with_activity(|env, activity| {
            let service = env.new_string("clipboard")?;
            let manager = env
                .call_method(
                    activity,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::from(&service)],
                )?
                .l()?;
            let label = env.new_string("WittyMediaClient")?;
            let text = env.new_string(words)?;
            let clip = env
                .call_static_method(
                    "android/content/ClipData",
                    "newPlainText",
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                    &[JValue::from(&label), JValue::from(&text)],
                )?
                .l()?;
            env.call_method(&manager, "setPrimaryClip", "(Landroid/content/ClipData;)V", &[JValue::from(&clip)])?;
            Ok(())
        })
    }

    pub fn share(title: &str, words: &str) -> Result<(), String> {
        with_activity(|env, activity| {
            let class = "android/content/Intent";
            let intent = env.new_object(class, "()V", &[])?;
            let call = "(Ljava/lang/String;)Landroid/content/Intent;";
            let action = env.new_string("android.intent.action.SEND")?;
            env.call_method(&intent, "setAction", call, &[JValue::from(&action)])?;
            let kind = env.new_string("text/plain")?;
            env.call_method(&intent, "setType", call, &[JValue::from(&kind)])?;
            let put = "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;";
            for (name, value) in [("android.intent.extra.TEXT", words), ("android.intent.extra.SUBJECT", title)] {
                let (name, value) = (env.new_string(name)?, env.new_string(value)?);
                env.call_method(&intent, "putExtra", put, &[JValue::from(&name), JValue::from(&value)])?;
            }
            let heading = env.new_string(title)?;
            let chooser = env
                .call_static_method(
                    class,
                    "createChooser",
                    "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                    &[JValue::from(&intent), JValue::from(&heading)],
                )?
                .l()?;
            env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[JValue::from(&chooser)])?;
            Ok(())
        })
    }

    pub fn show_folder(_: &Path) -> Result<(), String> {
        Err("The app's folder is its own: nothing else can open it.".into())
    }
}

#[cfg(target_os = "ios")]
mod platform {
    use std::path::Path;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSString};
    use objc2_ui_kit::{UIActivityViewController, UIApplication, UIPasteboard};

    pub fn copy(words: &str) -> Result<(), String> {
        let board = UIPasteboard::generalPasteboard();
        // SAFETY: any string may go on the clipboard.
        unsafe { board.setString(Some(&NSString::from_str(words))) };
        Ok(())
    }

    #[allow(deprecated, reason = "the key window is the one the share sheet comes up over")]
    pub fn share(_: &str, words: &str) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("The share sheet is used from the main thread.")?;
        let string = NSString::from_str(words);
        let items: Retained<NSArray<NSString>> = NSArray::from_slice(&[&*string]);
        // SAFETY: an array of strings is an array of objects.
        let items: Retained<NSArray<AnyObject>> = unsafe { Retained::cast_unchecked(items) };
        // SAFETY: the items are strings, which the sheet takes, and there are no activities of the app's own.
        let sheet =
            unsafe { UIActivityViewController::initWithActivityItems_applicationActivities(mtm.alloc(), &items, None) };
        let window = UIApplication::sharedApplication(mtm).keyWindow().ok_or("There is no window to share from.")?;
        let root = window.rootViewController().ok_or("There is no screen to share from.")?;
        // On an iPad the sheet is a popover, which needs somewhere to come from.
        if let Some(popover) = sheet.popoverPresentationController() {
            if let Some(view) = root.view() {
                popover.setSourceView(Some(&view));
                popover.setSourceRect(view.bounds());
            }
        }
        root.presentViewController_animated_completion(&sheet, true, None);
        Ok(())
    }

    pub fn show_folder(_: &Path) -> Result<(), String> {
        Err("The app's folder is its own: nothing else can open it.".into())
    }
}

#[cfg(target_os = "tvos")]
mod platform {
    use std::path::Path;

    pub fn copy(_: &str) -> Result<(), String> {
        Err("A television has no clipboard.".into())
    }

    pub fn share(_: &str, _: &str) -> Result<(), String> {
        Err("A television has no share sheet.".into())
    }

    pub fn show_folder(_: &Path) -> Result<(), String> {
        Err("The app's folder is its own: nothing else can open it.".into())
    }
}

/// Puts words on the clipboard.
pub fn copy(words: &str) -> Result<(), String> {
    platform::copy(words)
}

/// Hands words to the system's share sheet.
pub fn share(title: &str, words: &str) -> Result<(), String> {
    platform::share(title, words)
}

/// Shows a folder in the file manager.
pub fn show_folder(folder: &Path) -> Result<(), String> {
    platform::show_folder(folder)
}
