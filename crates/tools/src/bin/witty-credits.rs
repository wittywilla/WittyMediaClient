//! `witty-credits generate [--check] | check-native`: makes and checks the app's open-source credits
//! (docs/RUST-REBUILD.md, "Credits").

use std::path::Path;
use std::process::ExitCode;

use witty_credits::app::tool::{Places, run};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let places = Places {
        root: Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        credits: "crates/witty-client/credits".into(),
        app: "crates/witty-client/Cargo.toml".into(),
        web_view: Some("crates/web-view-library/Cargo.toml".into()),
    };
    match run(&places, &args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("witty-credits: {why}");
            ExitCode::FAILURE
        }
    }
}
