//! What the app may be opened with from outside: `wittymedia:` links, pairing links and media files. A link only ever
//! chooses a screen or a title: it can't name a server to send anything to, and carries no sign-in.

use std::path::PathBuf;

use url::Url;

use crate::modroutes::Routes;

pub const SCHEME: &str = "wittymedia";

/// What to open.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// A page of the server's, by its route.
    Route(String),
    /// Plays a title.
    Play(String),
    /// A pairing link, as a scanned code has it.
    Pair(String),
    /// An invite to a server that is reached from away. It is only put where an address is typed: the person joins.
    Invite(String),
    /// A film or a song on this device.
    File(PathBuf),
    /// An invitation's file on this device. It is shown, and nothing in it is contacted before the person says so.
    Invitation(PathBuf),
    /// One the system handed over without a path: the address it plays by (`handed:<number>/<name>`).
    Handed(String),
}

/// The files the app says it opens, by their endings.
pub const KINDS: [&str; 24] = [
    "mkv", "mp4", "m4v", "mov", "webm", "avi", "ts", "m2ts", "mts", "mpg", "mpeg", "wmv", "flv", "ogv", "3gp", "mp3",
    "m4a", "m4b", "flac", "ogg", "opus", "wav", "aac", "wma",
];

/// The longest link that is looked at.
const LONGEST: usize = 2048;

/// Reads a link. Files aren't links: the shell gives those to the app by themselves.
pub fn read(text: &str) -> Option<Link> {
    let text = text.trim();
    if text.is_empty() || text.len() > LONGEST || text.chars().any(char::is_control) {
        return None;
    }
    let url = Url::parse(text).ok()?;
    match url.scheme() {
        SCHEME if witty_away::looks_like(text) => witty_away::invite(text).map(|_| Link::Invite(text.to_owned())),
        SCHEME => ours(text, &url),
        "handed" => handed(text),
        "wms" => Some(Link::Pair(text.to_owned())),
        "http" | "https" if url.path().trim_end_matches('/').ends_with("/pair") => Some(Link::Pair(text.to_owned())),
        "http" | "https" => party(&url),
        _ => None,
    }
}

impl Link {
    /// A file from this device: a film, music or an invitation.
    pub fn is_file(&self) -> bool {
        matches!(self, Self::File(_) | Self::Invitation(_) | Self::Handed(_))
    }
}

/// A handed file, when its name ends as a film or music does. Only `witty_player::hand` makes numbers that open.
fn handed(text: &str) -> Option<Link> {
    let (_, name) = text.split_once('/')?;
    let kind = name.rsplit_once('.')?.1.to_ascii_lowercase();
    (KINDS.contains(&kind.as_str()) || kind == wittyrelay_file::ENDING).then(|| Link::Handed(text.to_owned()))
}

/// `<server>/party`, a party's `<server>/party/<code>`, and an invitation's secret after `#`.
fn party(url: &Url) -> Option<Link> {
    let path = url.path().trim_end_matches('/');
    let place = &path[path.rfind("/party")?..];
    let code = place.strip_prefix("/party")?;
    let code = if code.is_empty() { "" } else { code.strip_prefix('/')? };
    if !code.chars().all(|letter| letter.is_ascii_alphanumeric()) {
        return None;
    }
    let fragment = url.fragment().map(|fragment| format!("#{fragment}")).unwrap_or_default();
    Some(Link::Route(format!("{place}{fragment}")))
}

/// A film, music or an invitation on this device, by its ending.
pub fn file(path: PathBuf) -> Option<Link> {
    let kind = path.extension()?.to_str()?.to_ascii_lowercase();
    if kind == wittyrelay_file::ENDING {
        return path.is_absolute().then_some(Link::Invitation(path));
    }
    (path.is_absolute() && KINDS.contains(&kind.as_str())).then_some(Link::File(path))
}

/// `wittymedia://item/12`, `wittymedia://show/12`, `wittymedia://play/12` and `wittymedia://route/%2Falbum%2F5`.
fn ours(text: &str, url: &Url) -> Option<Link> {
    let rest = url.path().strip_prefix('/')?;
    let id = || {
        (!rest.is_empty()
            && rest.len() <= 64
            && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .then(|| rest.to_owned())
    };
    // Dot segments are resolved away by the parser, so a link that has them is not what it reads as.
    let dots = |part: &str| matches!(part.to_ascii_lowercase().replace("%2e", ".").as_str(), "." | "..");
    if text.split(['/', '\\', '?', '#']).any(dots) {
        return None;
    }
    match url.host_str()? {
        "item" => Some(Link::Route(format!("/item/{}", id()?))),
        "show" => Some(Link::Route(format!("/show/{}", id()?))),
        "play" => Some(Link::Play(id()?)),
        "route" => {
            let route = percent(rest)?;
            // A place of the server's, and never an address of another.
            let plain = route.starts_with('/') && !route.starts_with("//") && !route.contains(['\\', '\n', '\r']);
            plain.then_some(Link::Route(route))
        }
        _ => None,
    }
}

/// Whether a route a link names is one this app opens: asked when it is followed, by which time the server has listed
/// the modules' routes.
pub fn known(route: &str, modules: &Routes) -> bool {
    // Those the app draws itself, beside the server's pages.
    const OWN: [&str; 12] = [
        "/watch/",
        "/play/",
        "/read/",
        "/game/",
        "/settings",
        "/you",
        "/downloads",
        "/remote",
        "/now-playing",
        "/pair",
        "/party",
        "/modules/",
    ];
    modules.find(route).is_some()
        || crate::router::resolve(modules, route).is_some()
        || OWN.iter().any(|own| route.starts_with(own))
}

/// Without its percent signs. `None` when that isn't text.
pub(crate) fn percent(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let pair = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok().filter(|text| !text.chars().any(char::is_control))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<Link> {
        super::read(text).filter(|link| match link {
            Link::Route(route) => known(route, &Routes::default()),
            _ => true,
        })
    }

    #[test]
    fn links_choose_a_screen_and_nothing_else() {
        assert_eq!(read("wittymedia://item/12"), Some(Link::Route("/item/12".into())));
        assert_eq!(read("wittymedia://play/ab-1"), Some(Link::Play("ab-1".into())));
        for bad in [
            "wittymedia://route/%2F%2Felsewhere.example",
            "wittymedia://route/https%3A%2F%2Felsewhere.example",
            "wittymedia://item/../../x",
            "wittymedia://settings/1",
            "https://elsewhere.example/item/1",
            "javascript:alert(1)",
            "/etc/passwd",
            "",
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_media_file_is_opened_and_a_pairing_link_goes_to_pairing() {
        #[cfg(unix)]
        assert_eq!(file("/films/one two.mkv".into()), Some(Link::File("/films/one two.mkv".into())));
        assert_eq!(read("file:///films/one%20two.mkv"), None);
        let party = read("https://home.example/party/ABC234#invite=s3");
        assert_eq!(party, Some(Link::Route("/party/ABC234#invite=s3".into())));
        assert!(matches!(read("wms://pair?c=123456"), Some(Link::Pair(_))));
    }
}
