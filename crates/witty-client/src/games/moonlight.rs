//! Hands a PC's game over to the Moonlight app, where someone has installed it. It is a separate free program: this only
//! starts it, with arguments that are checked here, and the server never gets to name a program or a path.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::pc::Method;

const ANDROID_PACKAGE: &str = "com.limelight";
/// The most often it is started.
const GAP: Duration = Duration::from_secs(2);
const MOST_NAME: usize = 200;

/// A name, an IPv4 address or [an IPv6 address], with a port if it needs one.
fn valid_host(host: &str) -> bool {
    let port = |port: &str| port.parse::<u16>().is_ok_and(|port| port > 0);
    if let Some(inside) = host.strip_prefix('[') {
        let Some((address, rest)) = inside.split_once(']') else { return false };
        return address.parse::<std::net::Ipv6Addr>().is_ok()
            && (rest.is_empty() || rest.strip_prefix(':').is_some_and(port));
    }
    let (name, at) = host.split_once(':').map_or((host, None), |(name, at)| (name, Some(at)));
    let plain = !name.is_empty()
        && name.len() <= 253
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));
    plain && at.is_none_or(port)
}

/// Only starting a game, or pairing with a PIN. Game names are free text set on the PC, so none may read as an option.
fn valid(args: &[String]) -> bool {
    match args {
        [what, host, name] if what == "stream" => {
            valid_host(host)
                && !name.trim().is_empty()
                && name.len() <= MOST_NAME
                && !name.trim_start().starts_with('-')
                && !name.chars().any(char::is_control)
        }
        [what, host, flag, pin] if what == "pair" && flag == "--pin" => {
            valid_host(host) && pin.len() == 4 && pin.bytes().all(|b| b.is_ascii_digit())
        }
        _ => false,
    }
}

/// Where this computer has it, and what goes before its arguments.
fn found() -> Option<(PathBuf, Vec<&'static str>)> {
    let file = |path: PathBuf| path.is_file().then_some(path);
    let on_path = |name: &str| {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path).filter(|folder| folder.is_absolute()).find_map(|folder| file(folder.join(name)))
    };
    match std::env::consts::OS {
        "windows" => ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .find_map(|folder| file(folder.join("Moonlight Game Streaming").join("Moonlight.exe")))
            .map(|program| (program, Vec::new())),
        "macos" => {
            file("/Applications/Moonlight.app/Contents/MacOS/Moonlight".into()).map(|program| (program, Vec::new()))
        }
        _ => on_path("moonlight").map(|program| (program, Vec::new())).or_else(|| {
            const APP: &str = "com.moonlight_stream.Moonlight";
            let home = std::env::var_os("HOME").map(PathBuf::from)?;
            let installed = [PathBuf::from("/var/lib/flatpak/app"), home.join(".local/share/flatpak/app")]
                .iter()
                .any(|folder| folder.join(APP).is_dir());
            on_path("flatpak").filter(|_| installed).map(|program| (program, vec!["run", APP]))
        }),
    }
}

/// Starts it the way a plan says to: the program on a computer, the app on Android.
pub fn open(method: &Method) -> Result<(), String> {
    const NOT_THERE: &str = "Moonlight isn’t installed on this device. Get it, then try again.";
    const REFUSED: &str = "That isn’t something Moonlight can be asked to do.";
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    {
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        if last.is_some_and(|at| at.elapsed() < GAP) {
            return Err("Moonlight was only just started. Give it a moment.".into());
        }
        *last = Some(Instant::now());
    }
    if method.kind == "intent" {
        let ours = method.package == ANDROID_PACKAGE && method.activity.starts_with("com.limelight.");
        if !ours {
            return Err(REFUSED.into());
        }
        let extras: Vec<(&str, &str)> =
            method.extras.iter().map(|(key, value)| (key.as_str(), value.as_str())).collect();
        return witty_shell::system::open_app(&method.package, &method.activity, &extras).map_err(|_| NOT_THERE.into());
    }
    if !valid(&method.args) {
        return Err(REFUSED.into());
    }
    let (program, before) = found().ok_or(NOT_THERE)?;
    let mut child = std::process::Command::new(program)
        .args(before)
        .args(&method.args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|_| "Moonlight couldn’t be started.".to_owned())?;
    // It carries on by itself; this only takes its end.
    std::thread::spawn(move || _ = child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_game_or_a_pin_is_asked_for() {
        let args = |all: &[&str]| all.iter().map(|each| (*each).to_owned()).collect::<Vec<_>>();
        assert!(valid(&args(&["stream", "192.168.1.5:47990", "A game"])));
        assert!(valid(&args(&["pair", "[fe80::1]", "--pin", "0123"])));
        for bad in
            [&["stream", "-h", "x"][..], &["stream", "pc", "--quit"], &["quit", "pc"], &["pair", "pc", "--pin", "1"]]
        {
            assert!(!valid(&args(bad)), "{bad:?}");
        }
    }
}
