//! A picture or a file a person chooses: the system's file dialog on a computer, the photo picker on iOS, and on
//! Android the system's chooser, in a small activity of its own.
//!
//! The choice may come later and on another thread: [`pick`] takes what to do with it.

/// The type and bytes of what was chosen. `None` when nothing was, or what was can't be used.
pub type Picked = Option<(&'static str, Vec<u8>)>;

/// What is done with the choice, once.
pub type Done = Box<dyn FnOnce(Picked) + Send>;

/// The most a picture may be, so that a wrong pick can't fill the server.
#[cfg(any(not(any(target_os = "tvos", vega)), test))]
pub const LARGEST: usize = 8 * 1024 * 1024;

/// The types the server takes, by the name of the type.
#[cfg(any(target_os = "android", test))]
fn kind_of_type(mime: &str) -> Option<&'static str> {
    ["image/png", "image/jpeg", "image/webp", "image/gif", "image/svg+xml"].into_iter().find(|kind| *kind == mime)
}

/// The picture, if it is of a type the server takes and not too big.
#[cfg(any(not(any(target_os = "tvos", vega)), test))]
pub fn usable(kind: Option<&'static str>, data: Vec<u8>) -> Picked {
    if data.len() > LARGEST {
        log::warn!("A chosen picture is too big.");
        return None;
    }
    Some((kind?, data)).filter(|(_, data)| !data.is_empty())
}

/// Takes the file someone chose, nothing when they chose none, or why it can't be used.
pub type File = Box<dyn FnOnce(Result<Option<Vec<u8>>, String>) + Send>;

/// Whether a file of these kinds can be chosen here: any on a computer, elsewhere only pictures.
pub fn takes(accept: &[String]) -> bool {
    let picture = |kind: &String| {
        let kind = kind.to_ascii_lowercase();
        kind.starts_with("image/") || [".png", ".jpg", ".jpeg", ".webp", ".gif", ".svg"].contains(&kind.as_str())
    };
    cfg!(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))
        || (!cfg!(any(target_os = "tvos", vega)) && accept.iter().any(picture))
}

/// Has any file chosen, of these kinds (`.zip`, `image/png`) and at most this big.
#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
pub fn file(accept: &[String], most: Option<u64>, done: File) {
    let mut dialog = rfd::FileDialog::new().set_title("Choose a file");
    let kinds: Vec<&str> = accept
        .iter()
        .map(|kind| kind.rsplit(['.', '/']).next().unwrap_or_default().trim_end_matches("+xml"))
        .filter(|kind| !kind.is_empty() && *kind != "*")
        .collect();
    // A kind that isn't said by its ending could be any file.
    if !kinds.is_empty() && accept.iter().all(|kind| kind.starts_with('.') || kind.starts_with("image/")) {
        dialog = dialog.add_filter("Files", &kinds);
    }
    let Some(path) = dialog.pick_file() else { return done(Ok(None)) };
    let big = std::fs::metadata(&path).is_ok_and(|about| most.is_some_and(|most| about.len() > most));
    if big {
        return done(Err(format!(
            "That file is too big. It can be at most {} MB.",
            most.unwrap_or_default() / 1024 / 1024
        )));
    }
    std::thread::spawn(move || {
        done(std::fs::read(&path).map(Some).map_err(|error| format!("That file can't be read: {error}")));
    });
}

/// The system's picture picker, for a page that takes pictures.
#[cfg(any(vega, not(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"))))]
pub fn file(_accept: &[String], most: Option<u64>, done: File) {
    pick(Box::new(move |picked| match picked {
        Some((_, data)) if most.is_some_and(|most| data.len() as u64 > most) => {
            done(Err("That picture is too big.".into()));
        }
        picked => done(Ok(picked.map(|(_, data)| data))),
    }));
}

/// Puts a file of the app's where the person says, under a name: the system's save dialog, on the window's thread as
/// macOS wants, and the copy on a thread of its own.
#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
pub fn give(from: std::path::PathBuf, name: &str) -> Result<(), String> {
    if cfg!(test) {
        return Ok(());
    }
    let Some(to) = rfd::FileDialog::new().set_title("Save a copy").set_file_name(name).save_file() else {
        return Ok(());
    };
    std::thread::spawn(move || {
        if let Err(error) = std::fs::copy(from, to) {
            log::warn!("A copy couldn't be saved: {error}");
        }
    });
    Ok(())
}

/// A phone hands the file to its share sheet, from where it can be saved or sent. The copy it takes carries the title.
#[cfg(any(target_os = "ios", target_os = "visionos"))]
pub fn give(from: std::path::PathBuf, name: &str) -> Result<(), String> {
    let folder = std::env::temp_dir().join("shared");
    let to = folder.join(name);
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::copy(from, &to))
        .map_err(|error| format!("A copy couldn't be made: {error}"))?;
    witty_shell::system::share_file(&to)
}

/// On Android the share sheet too: the copy is made by the part of the app that is allowed to hand it over.
#[cfg(target_os = "android")]
pub fn give(from: std::path::PathBuf, name: &str) -> Result<(), String> {
    match crate::system::android::give(&from.to_string_lossy(), name, false) {
        true => Ok(()),
        false => Err("The system couldn't be asked to take the file.".into()),
    }
}

#[cfg(any(target_os = "tvos", vega))]
pub fn give(_: std::path::PathBuf, _: &str) -> Result<(), String> {
    Err("This device can't hand the file to other apps.".into())
}

/// Puts an invitation where the person says. On a computer it goes straight there, and `true` is that it was saved; a
/// phone hands it to its share sheet, by way of a file in `folder` that [`tidy`] removes.
#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
pub fn save(_: Option<&std::path::Path>, name: &str, data: &[u8]) -> Result<bool, String> {
    if cfg!(test) {
        return Ok(true);
    }
    let Some(to) = rfd::FileDialog::new().set_title("Save the invitation").set_file_name(name).save_file() else {
        return Ok(false);
    };
    std::fs::write(to, data).map(|()| true).map_err(|error| format!("The file couldn't be saved: {error}"))
}

#[cfg(any(target_os = "android", any(target_os = "ios", target_os = "visionos")))]
pub fn save(folder: Option<&std::path::Path>, name: &str, data: &[u8]) -> Result<bool, String> {
    let folder = folder.ok_or("This device has no place for the file.")?.join(HANDING);
    let from = folder.join(name);
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&from, data))
        .map_err(|error| format!("The file couldn't be made: {error}"))?;
    give(from, name).map(|()| true)
}

#[cfg(any(target_os = "tvos", vega))]
pub fn save(_: Option<&std::path::Path>, _: &str, _: &[u8]) -> Result<bool, String> {
    Err("This device can't save files.".into())
}

/// Where a phone has an invitation until it was handed over.
const HANDING: &str = "handing";

/// Removes what [`save`] left behind.
pub fn tidy(folder: Option<&std::path::Path>) {
    // The share sheet read a second copy, in the app's cache.
    #[cfg(target_os = "android")]
    crate::system::android::unshare(wittyrelay_file::ENDING);
    let shared = std::env::temp_dir().join("shared");
    for folder in folder.map(|folder| folder.join(HANDING)).into_iter().chain([shared]) {
        for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if file.path().extension().is_some_and(|ending| ending == wittyrelay_file::ENDING) {
                drop(std::fs::remove_file(file.path()));
            }
        }
    }
}

/// Has an invitation's file chosen: any file, as a phone has no kind for it. Whether it is one is for its reader.
#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
pub fn invitation(done: File) {
    if cfg!(test) {
        return done(Ok(None));
    }
    file(&[format!(".{}", wittyrelay_file::ENDING)], Some(1024 * 1024), done);
}

#[cfg(any(target_os = "android", any(target_os = "ios", target_os = "visionos")))]
pub fn invitation(done: File) {
    let done: Brought = Box::new(move |brought| done(brought.map(|(_, _, data)| Some(data))));
    #[cfg(target_os = "android")]
    android::invitation(done);
    #[cfg(not(target_os = "android"))]
    ios::document(wittyrelay_file::ENDING, done);
}

#[cfg(any(target_os = "tvos", vega))]
pub fn invitation(done: File) {
    done(Err("This device can't choose files.".into()));
}

/// Whether pictures can be chosen here.
pub const PICTURES: bool = cfg!(not(any(target_os = "tvos", vega)));

/// Whether any other file can be: everywhere but on an Apple TV and on Vega, which have no files.
pub const FILES: bool = cfg!(not(any(target_os = "tvos", vega)));

/// The most a theme's file may be, as the server has it.
#[cfg(not(any(target_os = "tvos", vega)))]
const LARGEST_THEME: u64 = 25 * 1024 * 1024;

#[cfg(not(any(target_os = "tvos", vega)))]
const TOO_LARGE: &str = "That file is too big.";
#[cfg(any(target_os = "android", any(target_os = "ios", target_os = "visionos")))]
const UNREAD: &str = "That file couldn't be read.";

/// A theme's file: its name, its type, and what is in it.
pub type Theme = Result<(String, &'static str, Vec<u8>), String>;

/// What is done with a theme's file, once. It isn't called when nothing was chosen.
pub type Brought = Box<dyn FnOnce(Theme) + Send>;

/// Asks for the file of a theme. On the window's thread, as macOS wants, and read on another.
#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
pub fn theme(done: Brought) {
    if cfg!(test) {
        return;
    }
    let chosen = rfd::FileDialog::new().set_title("Choose a theme").add_filter("Themes", &["zip"]).pick_file();
    if let Some(path) = chosen {
        std::thread::spawn(move || done(read_theme(&path)));
    }
}

/// Apple TV and Vega have no files.
#[cfg(any(target_os = "tvos", vega))]
pub fn theme(_: Brought) {}

/// Reads the theme's file: its name and what is in it. Its size is looked at first, as a wrong pick may be huge.
#[cfg(not(any(target_os = "android", target_os = "tvos", vega)))]
fn read_theme(path: &std::path::Path) -> Theme {
    let read = || {
        if std::fs::metadata(path)?.len() > LARGEST_THEME {
            return Ok(None);
        }
        std::fs::read(path).map(Some)
    };
    match read() {
        Ok(Some(data)) => {
            let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            Ok((name, "application/zip", data))
        }
        Ok(None) => Err(TOO_LARGE.into()),
        Err(error) => {
            log::warn!("A theme's file couldn't be read: {error}");
            Err("That file couldn't be read.".into())
        }
    }
}

#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
pub fn pick(done: Done) {
    done(dialog());
}

/// The system's file dialog. It runs on the thread that asks, which is the window's: macOS wants it there.
#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
fn dialog() -> Picked {
    if cfg!(test) {
        return None;
    }
    let chosen = rfd::FileDialog::new()
        .set_title("Choose a picture")
        .add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "gif", "svg"])
        .pick_file()?;
    let kind = kind_of_name(&chosen.to_string_lossy())?;
    // Before reading: a wrong pick may be a huge file.
    if std::fs::metadata(&chosen).ok()?.len() > LARGEST as u64 {
        log::warn!("A chosen picture is too big.");
        return None;
    }
    usable(Some(kind), std::fs::read(&chosen).ok()?)
}

/// The picture's type, from its file's name.
#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
fn kind_of_name(name: &str) -> Option<&'static str> {
    match name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

#[cfg(target_os = "android")]
pub use android::{brought, pick, picked, theme};

#[cfg(target_os = "android")]
mod android {
    use std::sync::Mutex;

    use super::{Brought, Done, LARGEST_THEME, TOO_LARGE, UNREAD, kind_of_type, usable};

    /// Who is waiting for the chooser. One at a time: the chooser is in front of everything.
    static WAITING: Mutex<Option<Done>> = Mutex::new(None);

    pub fn pick(done: Done) {
        if let Some(earlier) = WAITING.lock().ok().and_then(|mut waiting| waiting.replace(done)) {
            earlier(None);
        }
        if !witty_webview::android::pick_image() {
            picked("", Vec::new());
        }
    }

    /// What the chooser's activity says: the picture's type and bytes, or nothing.
    pub fn picked(mime: &str, data: Vec<u8>) {
        if let Some(done) = WAITING.lock().ok().and_then(|mut waiting| waiting.take()) {
            done(usable(kind_of_type(mime), data));
        }
    }

    static THEME: Mutex<Option<Brought>> = Mutex::new(None);

    pub fn theme(done: Brought) {
        if let Ok(mut waiting) = THEME.lock() {
            *waiting = Some(done);
        }
        if !witty_webview::android::pick_theme(LARGEST_THEME as i32) {
            brought(String::new(), Vec::new(), false);
        }
    }

    /// The same chooser, for an invitation.
    pub fn invitation(done: Brought) {
        if let Ok(mut waiting) = THEME.lock() {
            *waiting = Some(done);
        }
        if !crate::system::android::pick_file(1024 * 1024) {
            brought(String::new(), Vec::new(), false);
        }
    }

    /// What the chooser's activity says: the file's name and bytes, no name when nothing was chosen.
    pub fn brought(name: String, data: Vec<u8>, large: bool) {
        let Some(done) = THEME.lock().ok().and_then(|mut waiting| waiting.take()) else { return };
        match (name.is_empty(), large, data.is_empty()) {
            (true, ..) => {}
            (_, true, _) => done(Err(TOO_LARGE.into())),
            (_, _, true) => done(Err(UNREAD.into())),
            _ => done(Ok((name, "application/zip", data))),
        }
    }
}

#[cfg(any(target_os = "ios", target_os = "visionos"))]
pub use ios::{front, pick, theme};

#[cfg(any(target_os = "ios", target_os = "visionos"))]
mod ios {
    use std::cell::RefCell;
    use std::sync::Mutex;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, extern_class, msg_send};
    use objc2_foundation::{NSArray, NSData, NSError, NSItemProvider, NSObject, NSObjectProtocol, NSString, NSURL};
    use objc2_photos_ui::{
        PHPickerConfiguration, PHPickerConfigurationAssetRepresentationMode, PHPickerFilter, PHPickerResult,
        PHPickerViewControllerDelegate,
    };
    use objc2_ui_kit::{
        UIApplication, UIDocumentPickerDelegate, UIDocumentPickerViewController, UIResponder, UIViewController,
    };
    use objc2_uniform_type_identifiers::UTType;

    use super::{Brought, Done, UNREAD, read_theme, usable};

    /// The system's names of the types the server takes. A photo kept in another is given as JPEG, which the
    /// picker is asked for.
    const TYPES: [(&str, &str); 4] = [
        ("public.png", "image/png"),
        ("public.jpeg", "image/jpeg"),
        ("com.compuserve.gif", "image/gif"),
        ("org.webmproject.webp", "image/webp"),
    ];

    extern_class!(
        /// The picker's own screen, which objc2-photos-ui only has for a Mac.
        #[unsafe(super(UIViewController, UIResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        struct PHPickerViewController;
    );

    impl PHPickerViewController {
        fn new(mtm: MainThreadMarker, configuration: &PHPickerConfiguration) -> Retained<Self> {
            // SAFETY: the class's own initialiser, which takes a configuration and never gives null.
            unsafe { msg_send![Self::alloc(mtm), initWithConfiguration: configuration] }
        }

        fn set_delegate(&self, delegate: &ProtocolObject<dyn PHPickerViewControllerDelegate>) {
            // SAFETY: the class's own property, kept weakly: `DELEGATE` keeps it.
            unsafe { msg_send![self, setDelegate: delegate] }
        }
    }

    define_class!(
        // SAFETY: NSObject asks nothing of a subclass, and this one has no `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "WittyPickerDelegate"]
        #[ivars = RefCell<Option<Done>>]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl PHPickerViewControllerDelegate for Delegate {
            #[unsafe(method(picker:didFinishPicking:))]
            fn finished(&self, picker: &PHPickerViewController, results: &NSArray<PHPickerResult>) {
                picker.dismissViewControllerAnimated_completion(true, None);
                let Some(done) = self.ivars().borrow_mut().take() else { return };
                match results.firstObject() {
                    // SAFETY: a result's provider is there for as long as the result is.
                    Some(result) => load(&*unsafe { result.itemProvider() }, done),
                    None => done(None),
                }
            }
        }
    );

    impl Delegate {
        fn new(mtm: MainThreadMarker, done: Done) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(RefCell::new(Some(done)));
            // SAFETY: NSObject's `init` takes nothing and gives the object back.
            unsafe { msg_send![super(this), init] }
        }
    }

    thread_local! {
        /// The picker keeps its delegate weakly, so it is kept here until the next one.
        static DELEGATE: RefCell<Option<Retained<Delegate>>> = const { RefCell::new(None) };
    }

    fn load(provider: &NSItemProvider, done: Done) {
        let offered = provider.registeredTypeIdentifiers();
        let found = (0..offered.count()).find_map(|at| {
            let name = offered.objectAtIndex(at).to_string();
            TYPES.iter().find(|(system, _)| *system == name)
        });
        // Anything else that is a picture is asked for as JPEG.
        let (system, mime) = found.copied().unwrap_or(TYPES[1]);
        let done = Mutex::new(Some(done));
        let handler = RcBlock::new(move |data: *mut NSData, _: *mut NSError| {
            let Some(done) = done.lock().ok().and_then(|mut done| done.take()) else { return };
            // SAFETY: the system gives the data, or null, for as long as this runs.
            let data = unsafe { data.as_ref() }.map(NSData::to_vec);
            done(data.and_then(|data| usable(Some(mime), data)));
        });
        // SAFETY: the handler holds only what may go to another thread.
        unsafe {
            provider.loadDataRepresentationForTypeIdentifier_completionHandler(&NSString::from_str(system), &handler);
        }
    }

    /// What is in front in the app's one window, which a picker is presented over.
    pub fn front(mtm: MainThreadMarker) -> Option<Retained<UIViewController>> {
        #[allow(deprecated)]
        let window = UIApplication::sharedApplication(mtm).keyWindow();
        let mut front = window?.rootViewController()?;
        while let Some(over) = front.presentedViewController() {
            front = over;
        }
        Some(front)
    }

    define_class!(
        // SAFETY: NSObject asks nothing of a subclass, and this one has no `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "WittyThemeDelegate"]
        #[ivars = RefCell<Option<Brought>>]
        struct ThemeDelegate;

        unsafe impl NSObjectProtocol for ThemeDelegate {}

        unsafe impl UIDocumentPickerDelegate for ThemeDelegate {
            #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
            fn picked(&self, _: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
                let Some(done) = self.ivars().borrow_mut().take() else { return };
                // A copy in the app's own folder: the picker is asked for one.
                let path = urls.firstObject().and_then(|url| url.path()).map(|path| path.to_string());
                match path.map(std::path::PathBuf::from) {
                    Some(path) => {
                        std::thread::spawn(move || {
                            done(read_theme(&path));
                            let _ = std::fs::remove_file(&path);
                        });
                    }
                    None => done(Err(UNREAD.into())),
                }
            }
        }
    );

    thread_local! {
        static THEME: RefCell<Option<Retained<ThemeDelegate>>> = const { RefCell::new(None) };
    }

    /// The system's screen of files, for a theme's.
    pub fn theme(done: Brought) {
        document("zip", done);
    }

    /// The same, for a file with this ending.
    pub fn document(ending: &str, done: Brought) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(front) = front(mtm) else { return };
        let Some(kind) = UTType::typeWithFilenameExtension(&NSString::from_str(ending)) else { return };
        let this = ThemeDelegate::alloc(mtm).set_ivars(RefCell::new(Some(done)));
        // SAFETY: NSObject's `init` takes nothing and gives the object back.
        let delegate: Retained<ThemeDelegate> = unsafe { msg_send![super(this), init] };
        let picker = UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(
            UIDocumentPickerViewController::alloc(mtm),
            &NSArray::from_retained_slice(&[kind]),
            true,
        );
        picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        THEME.with(|kept| kept.replace(Some(delegate)));
        front.presentViewController_animated_completion(&picker, true, None);
    }

    pub fn pick(done: Done) {
        let Some(mtm) = MainThreadMarker::new() else { return done(None) };
        let Some(front) = front(mtm) else { return done(None) };
        let delegate = Delegate::new(mtm, done);
        // SAFETY: a configuration of images, one at a time, on the main thread.
        let configuration = unsafe {
            let configuration = PHPickerConfiguration::new();
            configuration.setFilter(Some(&PHPickerFilter::imagesFilter()));
            configuration.setPreferredAssetRepresentationMode(PHPickerConfigurationAssetRepresentationMode::Compatible);
            configuration
        };
        let picker = PHPickerViewController::new(mtm, &configuration);
        picker.set_delegate(ProtocolObject::from_ref(&*delegate));
        DELEGATE.with(|kept| kept.replace(Some(delegate)));
        front.presentViewController_animated_completion(&picker, true, None);
    }
}

/// Apple TV and Vega have no pictures to choose from.
#[cfg(any(target_os = "tvos", vega))]
pub fn pick(done: Done) {
    done(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_the_server_takes_and_not_too_big_are_used() {
        assert_eq!(usable(kind_of_type("image/png"), vec![1]), Some(("image/png", vec![1])));
        assert_eq!(usable(kind_of_type("image/heic"), vec![1]), None);
        assert_eq!(usable(kind_of_type("image/png"), Vec::new()), None);
        assert_eq!(usable(kind_of_type("image/png"), vec![0; LARGEST + 1]), None);
    }
}
