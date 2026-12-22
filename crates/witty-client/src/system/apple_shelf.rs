//! Apple TV's home screen: the rows go into the folder shared with the extension in `packaging/ios/TopShelf`, and the
//! system is told to look again.

use std::path::Path;

use objc2::runtime::AnyClass;
use objc2_foundation::{NSFileManager, NSString};

use super::{Shelf, shelf_file};

/// The group the app and its extension are both in: `packaging/ios/TopShelf/group.entitlements`.
const GROUP: &str = "group.com.wittywilla.wittymediaclient.next";

// Loads the framework the class below is in.
#[link(name = "TVServices", kind = "framework")]
unsafe extern "C" {}

pub fn put(pictures: Option<&Path>, rows: &[Shelf]) {
    let group = NSString::from_str(GROUP);
    let shared = NSFileManager::defaultManager().containerURLForSecurityApplicationGroupIdentifier(&group);
    let Some(shared) = shared.and_then(|url| url.path()).map(|path| path.to_string()) else {
        log::info!("This copy of the app shares no folder, so the home screen shows none of its titles");
        return;
    };
    if let Err(error) = shelf_file::write(Path::new(&shared), pictures, rows) {
        log::warn!("The home screen's rows weren't written: {error}");
        return;
    }
    if let Some(class) = AnyClass::get(c"TVTopShelfContentProvider") {
        // SAFETY: a class method of TVServices that takes nothing and returns nothing.
        let () = unsafe { objc2::msg_send![class, topShelfContentDidChange] };
    }
}
