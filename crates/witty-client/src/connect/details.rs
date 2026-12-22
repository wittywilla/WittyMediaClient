//! What "Copy details" puts on the clipboard about connecting: enough for whoever helps to see what happened, and
//! nothing that lets anyone in. It is made only from what is passed here, so a name, a password, a code or a sign-in
//! can't be in it.

use super::Stage;

/// How connecting stands.
pub enum Standing<'a> {
    /// It is still going on: what it is waiting for, and for how long.
    Waiting { stage: Stage, waited: &'a str },
    /// It couldn't be done: the title and the explanation on the screen.
    Failed { title: &'a str, body: &'a str },
}

pub fn details(server: &str, standing: &Standing<'_>) -> String {
    let what = match standing {
        Standing::Waiting { stage, waited } => {
            let step = match stage {
                Stage::Reaching => "reaching the server",
                Stage::Identity => "checking the server's identity",
                Stage::Entering => "signing in",
            };
            format!("Still {step} after {waited}")
        }
        Standing::Failed { title, body } => format!("{title}. {body}"),
    };
    format!(
        "WittyMediaClient {} on {}\nAddress tried: {server}\nWhat happened: {what}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_say_the_app_the_address_and_what_happened() {
        let failed = Standing::Failed { title: "Can't reach the server", body: "Nothing answered." };
        let text = details("http://mediabox:9797", &failed);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("WittyMediaClient ") && lines[0].ends_with(std::env::consts::OS));
        assert_eq!(lines[1], "Address tried: http://mediabox:9797");
        assert_eq!(lines[2], "What happened: Can't reach the server. Nothing answered.");
        let waiting = Standing::Waiting { stage: Stage::Identity, waited: "0:07" };
        assert!(details("a", &waiting).ends_with("Still checking the server's identity after 0:07"));
    }
}
