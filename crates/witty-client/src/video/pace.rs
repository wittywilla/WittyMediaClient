//! Whether the server keeps up with how fast a title is watched, in words, when it converts the title for this device.

use witty_client_api::types::PlaybackWork;

/// What to say when it doesn't keep up. Nothing when it does, or when the server is still getting going.
pub fn falling_behind(work: &PlaybackWork, speed: f64) -> Option<String> {
    let pace = &work.pace;
    if pace.keeping_up || pace.preparing || pace.speed_percent <= 0 {
        return None;
    }
    let makes = f64::from(pace.speed_percent) / 100.0;
    let advice = if speed > 1.0 {
        "Slow down, or choose a smaller quality."
    } else if pace.fastest {
        "Choose a smaller quality."
    } else {
        "It is trying a faster way."
    };
    Some(format!("The server makes this title at {makes:.1}×, and you watch at {speed}×. {advice}"))
}

/// What is done about a server that stays behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Ask for a smaller size.
    Smaller,
    /// Watch no faster than this.
    Speed(f64),
}

/// What to do, `again` when it was behind the last time too: while the server still tries a faster way, nothing; then a
/// smaller size while there is one, and after that the fastest of `speeds` it makes, but not under the usual speed.
pub fn answer(work: &PlaybackWork, speed: f64, again: bool, smaller: bool, speeds: &[f64]) -> Option<Step> {
    let pace = &work.pace;
    if !again || pace.keeping_up || pace.preparing || pace.speed_percent <= 0 || !pace.fastest {
        return None;
    }
    if smaller {
        return Some(Step::Smaller);
    }
    let makes = f64::from(pace.speed_percent) / 100.0;
    let to = speeds.iter().copied().filter(|one| *one <= makes).fold(1.0, f64::max);
    (to < speed).then_some(Step::Speed(to))
}

/// The lines about it for "How this is playing".
pub fn lines(work: &PlaybackWork) -> Vec<(String, String)> {
    let pace = &work.pace;
    let by = if work.work.gpu_encode { "graphics hardware" } else { "the processor" };
    let mut out = vec![("Converted by".to_owned(), format!("{} on the server's {by}", work.work.encoder))];
    if pace.speed_percent > 0 {
        out.push((
            "Converted at".to_owned(),
            format!("{:.1}× the title's speed", f64::from(pace.speed_percent) / 100.0),
        ));
    }
    out.push(("Ready ahead on the server".to_owned(), format!("{} s", pace.lead_seconds.max(0))));
    let keeps = if pace.keeping_up { "Yes" } else { "No" };
    out.push(("The server keeps up".to_owned(), keeps.to_owned()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn behind(makes: i32, fastest: bool) -> PlaybackWork {
        let json = serde_json::json!({
            "work": {"encoder": "made-up", "gpuEncode": false, "gpuDecode": false, "gpuToneMap": false,
                     "hdrLeft": false, "running": true},
            "pace": {"speedPercent": makes, "ratePercent": 200, "leadSeconds": 0, "keepingUp": false, "fastest": fastest, "preparing": false},
        });
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn a_first_piece_still_being_made_changes_nothing() {
        let mut starting = behind(50, true);
        starting.pace.preparing = true;
        assert_eq!(falling_behind(&starting, 1.0), None);
        assert_eq!(answer(&starting, 1.0, true, true, &[1.0]), None);
    }

    #[test]
    fn a_server_that_stays_behind_gets_a_smaller_size_and_then_a_slower_speed() {
        let speeds = [0.5, 1.0, 1.5, 2.0];
        assert_eq!(answer(&behind(160, true), 2.0, false, true, &speeds), None);
        assert_eq!(answer(&behind(160, false), 2.0, true, true, &speeds), None);
        assert_eq!(answer(&behind(160, true), 2.0, true, true, &speeds), Some(Step::Smaller));
        assert_eq!(answer(&behind(160, true), 2.0, true, false, &speeds), Some(Step::Speed(1.5)));
        assert_eq!(answer(&behind(60, true), 1.0, true, false, &speeds), None);
    }
}
