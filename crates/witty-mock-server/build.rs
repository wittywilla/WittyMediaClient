//! Finds where `witty-screens` is, so Home can be made from its golden cases (`schemas/sdui/9/cases`), which sit beside
//! the crate in its repository and not inside it.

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
    let cases = PathBuf::from(screens).ancestors().nth(3).unwrap().join("schemas/sdui/9/cases");
    assert!(cases.join("home-phone.json").exists(), "no golden cases at {}", cases.display());
    println!("cargo:rustc-env=WITTY_SCREENS_CASES={}", cases.display());
}
