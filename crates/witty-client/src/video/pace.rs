//! Whether the server keeps up with how fast a title is watched, in words, when it converts the title for this device.

use witty_client_api::types::PlaybackWork;

/// What to say when it doesn't keep up. Nothing when it does, or when the server is still getting going.
pub fn falling_behind(work: &PlaybackWork, speed: f64) -> Option<String> {
    let pace = &work.pace;
    if pace.keeping_up || pace.speed_percent <= 0 {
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

/// The lines about it for "How this is playing".
pub fn lines(work: &PlaybackWork) -> Vec<(String, String)> {
    let pace = &work.pace;
    let by = if work.work.gpu_encode { "graphics hardware" } else { "the processor" };
    let mut out = vec![("Converted by".to_owned(), format!("{} on the server's {by}", work.work.encoder))];
    if pace.speed_percent > 0 {
        out.push(("Converted at".to_owned(), format!("{:.1}× the title's speed", f64::from(pace.speed_percent) / 100.0)));
    }
    out.push(("Ready ahead on the server".to_owned(), format!("{} s", pace.lead_seconds.max(0))));
    let keeps = if pace.keeping_up { "Yes" } else { "No" };
    out.push(("The server keeps up".to_owned(), keeps.to_owned()));
    out
}
