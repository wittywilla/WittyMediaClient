//! What the app adds to Home beside what the server drew: the welcome of a server with no libraries, a tile that adds
//! one, what is said while nothing is there yet or files are still being read, "Can't decide?", and the way to the
//! libraries' settings.

use serde_json::{Value, json};
use witty_client_api::types::Item;
use witty_screens::{Document, Node, PropsExt};

/// Where an administrator adds and changes libraries.
const LIBRARIES: &str = "/manage/libraries";
/// The line, or the notice, about what is still to come. Empty until it is known whether files are being read.
pub const NEWS: &str = "app-news";
/// The server's own shuffle, whose place the app's card takes, so that it moves and hides as that does.
pub const SHUFFLE: &str = "shuffle";

/// What is asked for after Home is shown.
#[derive(Clone, Debug, Default)]
pub struct More {
    pub scanning: bool,
    /// A title for someone who can't decide, with the address of its picture.
    pub pick: Option<(Box<Item>, Option<String>)>,
}

fn node(value: Value) -> Option<Node> {
    serde_json::from_value(value).map_err(|error| log::warn!("A row of the app's own can't be made: {error}")).ok()
}

fn button(id: &str, label: &str, variant: &str, action: Value) -> Value {
    json!({"type": "Button", "id": id, "props": {"label": label, "variant": variant}, "action": action})
}

pub fn is_home(document: &Document) -> bool {
    document.page.kind == "home" && document.page.id == "home"
}

fn any(node: &Node, is: &dyn Fn(&Node) -> bool) -> bool {
    is(node) || node.children.iter().any(|child| any(child, is))
}

/// Whether Home has libraries but nothing of what is in them.
fn bare(root: &Node) -> bool {
    !any(root, &|node| {
        matches!(node.component.as_str(), "Hero" | "Grid" | "WidgetGrid") || node.component == "Shelf" && node.id != "libraries"
    })
}

pub fn has_shuffle(document: &Document) -> bool {
    any(&document.root, &|node| node.id == SHUFFLE)
}

/// A card of the server's that is a library: its item is `lib` and a number.
fn is_library(node: &Node) -> bool {
    let number = node.props.text("itemId").strip_prefix("lib");
    node.component == "Card"
        && node.props.text("style") == "tile"
        && number.is_some_and(|number| !number.is_empty() && number.bytes().all(|c| c.is_ascii_digit()))
}

/// Puts the tile after the last library. `true` once it is there.
fn add_tile(node: &mut Node) -> bool {
    if node.children.iter().any(is_library) {
        let tile = json!({"type": "Card", "id": "app-add-library",
            "props": {"style": "tile", "title": "Add a library", "icon": "plus"},
            "action": {"type": "navigate", "to": LIBRARIES}});
        // It is a stop right after the last library: a card without its place among the stops can't be chosen.
        let after = node.children.iter().rev().find_map(|child| child.focus.clone());
        let after = after.map(|focus| witty_screens::Focus { default: false, ..focus });
        node.children.extend(self::node(tile).map(|tile| Node { focus: after, ..tile }));
        return true;
    }
    node.children.iter_mut().any(add_tile)
}

/// The words of a server that has no libraries: who may adds one, everyone else is told who can.
fn welcome(root: &mut Node, admin: bool) {
    let Some(notice) = root.children.iter_mut().find(|node| node.id == "welcome" && node.component == "Notice") else { return };
    let hello = notice.props.text("title").trim_end_matches('!').to_owned();
    if !hello.is_empty() {
        notice.props.insert("title".into(), format!("{hello}! Let’s fill your server.").into());
    }
    let words = if admin {
        "Choose what kind of media you have, then point to the folder it’s in. Your files stay where they are; nothing is moved or changed. You can add more libraries any time."
    } else {
        "There’s nothing to watch, read or listen to yet. Whoever runs this server can add libraries in Settings, and they’ll appear here."
    };
    notice.props.insert("text".into(), words.into());
    if admin {
        notice.props.insert("buttonLabel".into(), "Add a library".into());
        notice.action = Some(Box::new(witty_screens::Action::navigate(LIBRARIES)));
    } else {
        notice.props.remove("buttonLabel");
        notice.action = None;
    }
}

/// Adds what is known from the start, as Home comes.
pub fn arrange(document: &mut Document, admin: bool) {
    if !is_home(document) {
        return;
    }
    let root = &mut document.root;
    if root.children.iter().any(|node| node.id == "welcome") {
        return welcome(root, admin);
    }
    let has = |root: &Node| any(root, &is_library);
    if !has(root) {
        return;
    }
    // Under the libraries where there is nothing else, and over everything where there is, but for a picture at the top.
    let at = match root.children.first() {
        _ if bare(root) => root.children.len(),
        Some(first) if first.component == "Hero" => 1,
        _ => 0,
    };
    if let Some(news) = node(json!({"type": "Stack", "id": NEWS, "hidden": true})) {
        root.children.insert(at, news);
    }
    if admin {
        add_tile(root);
        let to = json!({"type": "navigate", "to": LIBRARIES});
        root.children.extend(node(button("app-manage-libraries", "Manage libraries", "ghost", to)));
    }
}

fn minutes(item: &Item) -> Option<String> {
    let minutes = (item.runtime_ms? + 30_000) / 60_000;
    (minutes > 0).then(|| if minutes == 1 { "1 minute".to_owned() } else { format!("{minutes} minutes") })
}

/// The card for someone who can't decide.
fn card(item: &Item, picture: Option<&str>) -> Value {
    let genres = item.genres.as_deref().unwrap_or_default().iter().take(2).cloned().collect::<Vec<_>>().join(", ");
    let facts = [item.year.map(|year| year.to_string()), minutes(item), Some(genres).filter(|genres| !genres.is_empty())];
    let facts = facts.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let begun = item.progress.as_ref().is_some_and(|progress| progress.position_ms > 0 && !progress.watched);
    let buttons = json!([
        button("app-pick-play", if begun { "Resume" } else { "Play" }, "primary", json!({"type": "play", "item": item.id})),
        button("app-pick-details", "Details", "secondary", json!({"type": "navigate", "to": format!("/item/{}", item.id)})),
        button("app-pick-another", "Another", "ghost", json!({"type": "command", "op": "app.shuffle"})),
    ]);
    let mut words = vec![json!({"type": "Text", "id": "app-pick-title", "props": {"role": "title", "text": item.title}})];
    if !facts.is_empty() {
        words.push(json!({"type": "Text", "id": "app-pick-facts", "props": {"role": "caption", "text": facts}}));
    }
    words.push(json!({"type": "Stack", "id": "app-pick-buttons", "props": {"direction": "row", "gap": "s"}, "children": buttons}));
    let words = json!({"type": "Stack", "id": "app-pick-words", "props": {"gap": "s"}, "children": words});
    let mut row = Vec::new();
    if let Some(url) = picture {
        row.push(json!({"type": "Image", "id": "app-pick-picture",
            "props": {"image": {"url": url, "width": 160, "height": 240}, "aspect": "2/3"}}));
    }
    row.push(words);
    json!({"type": "Stack", "id": SHUFFLE, "props": {"gap": "m"}, "children": [
        {"type": "Text", "id": "app-pick-heading", "props": {"role": "heading", "text": "Can’t decide?"}},
        {"type": "Stack", "id": "app-pick", "props": {"direction": "row", "gap": "m"}, "children": row},
    ]})
}

/// The nodes that say more now that this is known, each to take the place of the one with its ID.
pub fn with_more(document: &Document, admin: bool, more: &More) -> Vec<Node> {
    if !is_home(document) {
        return Vec::new();
    }
    let news = match (bare(&document.root), more.scanning) {
        (true, true) => json!({"type": "Notice", "id": NEWS, "props": {"tone": "info", "title": "Reading your files",
            "text": "What’s in your folders appears here as it is read. The first time can take a while."}}),
        (true, false) if admin => json!({"type": "Notice", "id": NEWS, "props": {"tone": "info", "title": "Nothing to show yet",
            "text": "Check that your libraries’ folders hold media, then scan them.", "buttonLabel": "Open library settings"},
            "action": {"type": "navigate", "to": LIBRARIES}}),
        (true, false) => json!({"type": "Notice", "id": NEWS, "props": {"tone": "info", "title": "Nothing to show yet",
            "text": "Whoever runs this server can add media to it."}}),
        (false, true) => json!({"type": "Text", "id": NEWS,
            "props": {"role": "caption", "text": "Still reading your files. More will appear."}}),
        (false, false) => json!({"type": "Stack", "id": NEWS, "hidden": true}),
    };
    let pick = more.pick.as_ref().filter(|_| has_shuffle(document));
    let pick = pick.map(|(item, picture)| card(item, picture.as_deref()));
    [Some(news), pick].into_iter().flatten().filter_map(node).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(children: Value) -> Document {
        let mut document = Document::default();
        (document.page.id, document.page.kind) = ("home".into(), "home".into());
        document.root = serde_json::from_value(json!({"type": "Page", "id": "page", "children": children})).unwrap();
        document
    }

    fn libraries() -> Value {
        json!({"type": "Shelf", "id": "libraries", "children": [
            {"type": "Card", "id": "a", "props": {"style": "tile", "itemId": "lib2"}}]})
    }

    fn ids(document: &Document) -> Vec<&str> {
        document.root.children.iter().map(|node| node.id.as_str()).collect()
    }

    #[test]
    fn only_an_administrator_adds_a_library() {
        for (admin, tiles) in [(true, 2), (false, 1)] {
            let mut document = home(json!([{"type": "Hero", "id": "hero"}, libraries()]));
            arrange(&mut document, admin);
            // A picture at the top of the page stays there.
            assert_eq!(ids(&document)[..3], ["hero", NEWS, "libraries"]);
            assert_eq!(document.root.children[2].children.len(), tiles);
            assert_eq!(ids(&document).contains(&"app-manage-libraries"), admin);
        }
    }

    #[test]
    fn a_home_with_nothing_in_it_says_why() {
        let mut document = home(json!([libraries()]));
        arrange(&mut document, false);
        let said = |admin, scanning| {
            let nodes = with_more(&document, admin, &More { scanning, pick: None });
            (nodes[0].props.text("title").to_owned(), nodes[0].action.is_some())
        };
        assert_eq!(said(true, true), ("Reading your files".into(), false));
        assert_eq!(said(true, false), ("Nothing to show yet".into(), true));
        assert_eq!(said(false, false), ("Nothing to show yet".into(), false));
    }

    #[test]
    fn a_server_with_no_libraries_says_who_can_add_one() {
        let notice = json!([{"type": "Notice", "id": "welcome", "props": {"title": "Welcome, Sam", "buttonLabel": "Open settings"},
            "action": {"type": "native", "to": "settings"}}]);
        let mut document = home(notice.clone());
        arrange(&mut document, true);
        let shown = &document.root.children[0];
        assert_eq!(shown.props.text("title"), "Welcome, Sam! Let’s fill your server.");
        assert_eq!(shown.action.as_ref().unwrap().to, LIBRARIES);
        let mut document = home(notice);
        arrange(&mut document, false);
        assert!(document.root.children[0].action.is_none());
    }

    #[test]
    fn a_pick_takes_the_place_of_the_servers_shuffle() {
        let item: Item = serde_json::from_value(json!({"id": "9", "libraryId": "2", "kind": "movie", "title": "Made up",
            "addedAt": "", "year": 1950, "runtimeMs": 5_400_000, "genres": ["One", "Two", "Three"]}))
        .unwrap();
        let more = More { scanning: false, pick: Some((Box::new(item), None)) };
        let with = home(json!([libraries(), {"type": "Banner", "id": SHUFFLE}]));
        let nodes = with_more(&with, false, &more);
        assert_eq!(nodes[1].id, SHUFFLE);
        assert!(serde_json::to_string(&nodes[1]).unwrap().contains("1950 · 90 minutes · One, Two"));
        assert_eq!(with_more(&home(json!([libraries()])), false, &more).len(), 1);
    }
}
