//! Embeds the open-source credits of the target being built: `credits/crates.json` (made from the build's own
//! dependencies by `witty-credits generate`) and `credits/native.toml` (what is bundled that cargo doesn't list), kept to
//! what this target has, with each licence text once, deflated. A credit without a licence text fails the build.

use std::path::Path;

fn main() {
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
