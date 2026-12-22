//! Embeds the open-source credits of the target being built: `credits/crates.json` (made from the build's own
//! dependencies by `witty-credits generate`) and `credits/native.toml` (what is bundled that cargo doesn't list), kept to
//! what this target has, with each licence text once, deflated. A credit without a licence text fails the build.
//!
//! And settles the build's version, from `WITTY_VERSION` and `WITTY_RELEASE_LINE` or else Cargo's, for the app and, in
//! `witty-version.env` beside what is built, for the packaging scripts.

use std::path::Path;

// The app's own rules for versions, so what is built and what packages it can't disagree.
#[allow(dead_code)]
#[path = "src/version.rs"]
mod version;

fn main() {
    stamp_version();
    let folder = Path::new(&std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it")).join("credits");
    println!("cargo:rerun-if-changed={}", folder.display());
    println!("cargo:rerun-if-changed=build.rs");
    let read =
        |name: &str| std::fs::read_to_string(folder.join(name)).unwrap_or_else(|why| panic!("credits/{name}: {why}"));
    let mut source: witty_credits::Source =
        serde_json::from_str(&read("crates.json")).unwrap_or_else(|why| panic!("credits/crates.json: {why}"));
    let native = witty_credits::native::File::parse(&read("native.toml"))
        .unwrap_or_else(|why| panic!("credits/native.toml: {why}"));
    native.add_to(&mut source, &folder).unwrap_or_else(|why| panic!("credits/native.toml: {why}"));
    source.sort();
    let mut problems = native.problems();
    problems.extend(source.problems());
    assert!(problems.is_empty(), "the credits are not complete:\n{}", problems.join("\n"));
    let target = std::env::var("TARGET").expect("cargo sets it");
    let out = Path::new(&std::env::var_os("OUT_DIR").expect("cargo sets it")).join("credits.bin");
    std::fs::write(out, source.for_target(&target).pack()).expect("the build folder is writable");
}

fn stamp_version() {
    println!("cargo:rerun-if-changed=src/version.rs");
    println!("cargo:rerun-if-env-changed=WITTY_VERSION");
    println!("cargo:rerun-if-env-changed=WITTY_RELEASE_LINE");
    let var = |name: &str| std::env::var(name).ok();
    let cargo = var("CARGO_PKG_VERSION").expect("cargo sets it");
    let build = version::Build::resolve(var("WITTY_VERSION").as_deref(), var("WITTY_RELEASE_LINE").as_deref(), &cargo)
        .unwrap_or_else(|why| panic!("{why}"));
    println!("cargo:rustc-env=WITTY_APP_VERSION={}", build.version);
    println!("cargo:rustc-env=WITTY_APP_VERSION_SHOWN={}", build.version.shown());
    println!("cargo:rustc-env=WITTY_APP_RELEASE_LINE={}", build.line);
    // OUT_DIR is <target>/[<triple>/]<profile>/build/<package>/out, and the scripts look in the profile's folder.
    let out = std::env::var_os("OUT_DIR").expect("cargo sets it");
    let profile = Path::new(&out).ancestors().nth(3).filter(|_| {
        Path::new(&out).ancestors().nth(2).is_some_and(|folder| folder.ends_with("build"))
    });
    let profile = profile.unwrap_or_else(|| panic!("cargo's build folders aren't laid out as expected: {out:?}"));
    std::fs::write(profile.join("witty-version.env"), build.env_file()).expect("the build folder is writable");
}
