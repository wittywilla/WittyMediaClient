//! The lamps of controllers on Linux, which the system shows as LEDs in `/sys/class/leds`. Only the lamps of
//! controllers with a coloured one (`input<n>:rgb:indicator`) are touched, and only where the system lets this account
//! write to them: where it doesn't, the lamp stays as it is.

use std::io;
use std::path::Path;

/// Lights every controller's lamp white at `level`, from 0, which is off, to 1.
#[cfg_attr(not(all(target_os = "linux", not(vega))), allow(dead_code, reason = "tried everywhere, used on Linux"))]
pub fn light(level: f32) {
    if let Err(error) = light_in(Path::new("/sys/class/leds"), level) {
        log::debug!("A controller's lamp can't be set: {error}");
    }
}

fn light_in(leds: &Path, level: f32) -> io::Result<()> {
    for led in std::fs::read_dir(leds)?.flatten() {
        let name = led.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("input") || !name.ends_with(":rgb:indicator") {
            continue;
        }
        let led = led.path();
        let most: u32 = std::fs::read_to_string(led.join("max_brightness"))?.trim().parse().unwrap_or(255);
        std::fs::write(led.join("multi_intensity"), format!("{most} {most} {most}"))?;
        let brightness = (level.clamp(0.0, 1.0) * most as f32).round() as u32;
        std::fs::write(led.join("brightness"), brightness.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_controllers_lamp_is_set() {
        let leds = std::env::temp_dir().join(format!("witty-lamps-{}", std::process::id()));
        for name in ["input7:rgb:indicator", "input7::capslock"] {
            std::fs::create_dir_all(leds.join(name)).unwrap();
            std::fs::write(leds.join(name).join("max_brightness"), "200\n").unwrap();
        }
        light_in(&leds, 0.5).unwrap();
        let said = |name: &str, file: &str| std::fs::read_to_string(leds.join(name).join(file)).ok();
        assert_eq!(said("input7:rgb:indicator", "brightness").as_deref(), Some("100"));
        assert_eq!(said("input7::capslock", "brightness"), None);
        std::fs::remove_dir_all(leds).unwrap();
    }
}
