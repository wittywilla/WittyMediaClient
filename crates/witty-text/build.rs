//! Finds the one Inter that every WittyModule app draws with, which sits in `witty-screens-text` in the repository
//! `witty-screens` comes from, so text is measured at the same width everywhere.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../Cargo.lock");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("Cargo.toml");
    let target = std::env::var("TARGET").unwrap();
    let output = Command::new(cargo)
        .args(["metadata", "--format-version=1", "--offline", "--filter-platform", &target, "--manifest-path"])
        .arg(&manifest)
        .output()
        .expect("cargo metadata starts");
    assert!(output.status.success(), "cargo metadata: {}", String::from_utf8_lossy(&output.stderr));
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).expect("cargo metadata is JSON");
    let screens = metadata["packages"]
        .as_array()
        .and_then(|packages| packages.iter().find(|package| package["name"] == "witty-screens"))
        .and_then(|package| package["manifest_path"].as_str())
        .expect("witty-screens is a dependency");
    // <repository>/crates/witty-screens/Cargo.toml
    let font = PathBuf::from(screens).ancestors().nth(2).unwrap().join("witty-screens-text/fonts/Inter.ttf");
    assert!(font.exists(), "no Inter at {}", font.display());
    println!("cargo:rustc-env=WITTY_INTER={}", font.display());
}
