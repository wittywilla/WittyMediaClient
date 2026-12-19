#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    if let Err(error) = witty_client::start() {
        log::error!("{error}");
        std::process::exit(1);
    }
}
