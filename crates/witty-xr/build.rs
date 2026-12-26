//! Gives the Windows program our logo and its name, for the desktop, the taskbar and the headset's list of apps.

fn main() {
    const ICON: &str = "../../packaging/icons/icon.ico";
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    // What is built for, and not on: Windows' own tools make it, so only a build on Windows has it.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || !cfg!(windows) {
        return;
    }
    let mut about = winresource::WindowsResource::new();
    about.set_icon(ICON).set("ProductName", "WittyMediaClient").set("FileDescription", "WittyMediaClient VR");
    if let Err(why) = about.compile() {
        // The app works without it, so a computer without Windows' resource tool still builds it.
        println!("cargo:warning=The program has no icon: {why}");
    }
}
