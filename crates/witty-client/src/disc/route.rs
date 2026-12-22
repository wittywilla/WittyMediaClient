//! The address of a disc: `/play/disc/<module>/<item>`, and what it says about how to start.

use super::wire::Start;

/// Where the pages of discs are.
pub const PREFIX: &str = "/play/disc/";
const MENUS: [&str; 6] = ["root", "title", "audio", "subpicture", "angle", "chapter"];

/// A track asked for by the disc's own number, or by language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Number(i64),
    Language(String),
    /// No subtitles.
    Off,
}

/// What the address asks for. Nothing in it leaves all of it to the viewer's own choices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub start: Option<Start>,
    /// Play the film, whatever the viewer's own start is.
    pub film: bool,
    /// This is a fresh insert, so the tray slides in; not when it goes on from a place or straight to a title.
    pub insert: bool,
    /// The disc's own choice about that animation, over the viewer's.
    pub fx: Option<bool>,
    pub angle: Option<i64>,
    pub audio: Option<Pick>,
    pub subtitle: Option<Pick>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub module: String,
    pub item: String,
    pub query: Query,
}

/// What a route turned out to be.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    /// Not about a disc at all.
    Other,
    /// About a disc, but there is no such one: the module's name can't be one, or no item is named.
    Wrong,
    Disc(Box<Route>),
}

/// Whether this can be the name of a module, so that nothing else gets into an address made with it.
fn is_module(name: &str) -> bool {
    let word = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    name.len() <= 64 && name.bytes().next().is_some_and(word) && name.bytes().all(|c| word(c) || c == b'-')
}

pub fn parse(route: &str) -> Found {
    let Some(rest) = route.strip_prefix(PREFIX) else { return Found::Other };
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let Some((module, item)) = path.split_once('/') else { return Found::Wrong };
    let item = decode(item);
    if !is_module(module) || item.is_empty() {
        return Found::Wrong;
    }
    Found::Disc(Box::new(Route { module: module.to_owned(), item, query: ask(query) }))
}

fn decode(word: &str) -> String {
    // The parser is one of forms, where a plus is a space. In a path it's a plus.
    let word = word.replace('+', "%2B").replace('&', "%26").replace('=', "%3D");
    url::form_urlencoded::parse(word.as_bytes()).next().map(|(word, _)| word.into_owned()).unwrap_or_default()
}

fn ask(query: &str) -> Query {
    let pairs: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
    let word = |name: &str| pairs.iter().find(|(key, value)| key == name && !value.is_empty()).map(|(_, v)| v.as_str());
    // Rubbish isn't guessed at.
    let number = |name: &str| word(name).and_then(|word| word.parse::<i64>().ok()).filter(|number| *number >= 0);
    let seconds =
        word("t").and_then(|word| word.parse::<f64>().ok()).filter(|seconds| seconds.is_finite() && *seconds >= 0.0);
    let (title, chapter) = (number("ttn"), number("chapter"));
    let resume = seconds.is_some() || matches!(word("resume"), Some("1" | "true"));
    let start = match (word("mode"), title) {
        (Some("menu"), _) => Some(Start::Menu {
            menu: word("menu").filter(|menu| MENUS.contains(menu)).unwrap_or("root").to_owned(),
            vts: number("menuVts"),
        }),
        (_, Some(ttn)) => Some(match (number("episode"), seconds) {
            (Some(item), _) => Start::Item { ttn, item },
            (None, Some(sec)) => Start::From { ttn, chapter: chapter.unwrap_or(1), sec },
            (None, None) => Start::Title { ttn, chapter },
        }),
        _ => None,
    };
    let pick = |name: &str| {
        word(name).map(|word| match word.parse::<i64>() {
            Ok(number) if number >= 0 => Pick::Number(number),
            _ => Pick::Language(word.to_owned()),
        })
    };
    Query {
        film: start.is_none() && word("mode") == Some("title"),
        insert: !resume && title.is_none() && chapter.is_none(),
        fx: match word("fx") {
            Some("on") => Some(true),
            Some("off") => Some(false),
            _ => None,
        },
        angle: number("angle").filter(|angle| *angle > 0),
        audio: pick("audio"),
        subtitle: if word("subtitle") == Some("off") { Some(Pick::Off) } else { pick("subtitle") },
        start,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(menu: &str, vts: Option<i64>) -> Option<Start> {
        Some(Start::Menu { menu: menu.into(), vts })
    }

    #[test]
    fn a_disc_route_names_its_module_and_item_and_nothing_else_gets_through() {
        let Found::Disc(route) = parse("/play/disc/wittydvd/films%2Fdisc%20one?mode=menu") else { panic!() };
        assert_eq!((route.module.as_str(), route.item.as_str()), ("wittydvd", "films/disc one"));
        assert_eq!(route.query.start, menu("root", None));
        for bad in [
            "/play/disc/../settings/7",
            "/play/disc/WittyDVD/7",
            "/play/disc/-x/7",
            "/play/disc/wittydvd/",
            "/play/disc/x",
        ] {
            assert_eq!(parse(bad), Found::Wrong, "{bad}");
        }
        assert_eq!(parse("/item/7"), Found::Other);
    }

    #[test]
    fn an_address_with_nothing_in_it_leaves_the_start_to_the_viewer_and_plays_the_animation() {
        assert_eq!(ask(""), Query { insert: true, ..Query::default() });
    }

    #[test]
    fn a_menu_mode_opens_the_menu_it_names_and_the_root_one_otherwise() {
        assert_eq!(ask("mode=menu&menu=audio&menuVts=3").start, menu("audio", Some(3)));
        assert_eq!(ask("mode=menu&menu=nonsense").start, menu("root", None));
        assert_eq!(ask("mode=menu&ttn=3").start, menu("root", None), "a menu wins over a title");
        assert!(ask("mode=menu").insert);
    }

    #[test]
    fn a_title_mode_with_no_title_named_is_the_film() {
        let query = ask("mode=title");
        assert!(query.film && query.insert && query.start.is_none());
        assert!(!ask("mode=title&ttn=2").film);
    }

    #[test]
    fn a_title_chapter_episode_or_place_starts_there_with_no_animation() {
        assert_eq!(ask("ttn=4").start, Some(Start::Title { ttn: 4, chapter: None }));
        assert_eq!(ask("ttn=2&chapter=5").start, Some(Start::Title { ttn: 2, chapter: Some(5) }));
        assert_eq!(ask("ttn=1&episode=3").start, Some(Start::Item { ttn: 1, item: 3 }));
        assert_eq!(ask("ttn=1&chapter=2&t=90.5").start, Some(Start::From { ttn: 1, chapter: 2, sec: 90.5 }));
        assert_eq!(ask("ttn=1&t=10").start, Some(Start::From { ttn: 1, chapter: 1, sec: 10.0 }));
        assert!(!ask("ttn=4").insert && !ask("chapter=5").insert && !ask("ttn=1&t=10").insert);
    }

    #[test]
    fn resuming_skips_the_animation_and_rubbish_numbers_are_ignored() {
        assert!(!ask("resume=1").insert && !ask("resume=true").insert && ask("resume=0").insert);
        assert!(ask("ttn=abc").start.is_none() && ask("ttn=-1").start.is_none() && ask("ttn=abc").insert);
    }

    #[test]
    fn tracks_are_the_discs_own_numbers_or_a_language_and_off_is_no_subtitles() {
        let query = ask("angle=2&audio=2&subtitle=nl");
        assert_eq!((query.angle, query.audio), (Some(2), Some(Pick::Number(2))));
        assert_eq!(query.subtitle, Some(Pick::Language("nl".into())));
        assert_eq!(ask("subtitle=off").subtitle, Some(Pick::Off));
        assert_eq!((ask("angle=0").angle, ask("angle=x").angle), (None, None));
    }

    #[test]
    fn a_discs_own_insert_effect_is_on_or_off_and_anything_else_is_left_to_the_viewer() {
        let fx = ["fx=on", "fx=off", "fx=maybe", ""].map(|query| ask(query).fx);
        assert_eq!(fx, [Some(true), Some(false), None, None]);
    }
}
