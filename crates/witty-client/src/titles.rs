//! What the app adds to a title's page beside what the server drew: its buttons in one order everywhere, what an
//! account may do with the title, the way up to its library and show, its genres, and where it can be watched. Nothing
//! here asks the server for anything ([`crate::api`]'s `added` does), and what isn't known to be allowed isn't there.

use serde_json::{Map, Value, json};
use witty_client_api::types::{Item, ItemKind, ItemSourceKind, ModuleAction, ModuleActionOn, WatchKind, WatchOffers};
use witty_screens::{Document, Node, PropsExt};

/// The titles whose buttons are put in order. Albums, books and people keep the page's own.
const KINDS: [&str; 7] = ["movie", "show", "season", "episode", "video", "disc", "collection"];
/// The pages that are about one film, show or episode, which can be kept in a list and looked after.
const TITLES: [&str; 5] = ["movie", "show", "episode", "video", "disc"];
/// What stands beside Play, in this order.
const BESIDE: [&str; 3] = ["watchLater", "watched", "share"];
/// What the menu begins with, and what it ends with: the title's upkeep.
const FIRST: [&str; 4] = ["restart", "playOn", "watchParty", "download"];
const UPKEEP: [&str; 10] = [
    "collection-delete", "edit", "fixMatch", "app-refresh", "app-artwork", "canvas", "markers", "findIntros", "app-usual", "scan",
];
/// The most genres a title's page leads to.
const GENRES: usize = 4;

/// The rows of the app's own on a title's page. They are there from the start, empty, and filled once more is known.
pub const WAY: &str = "app-way";
pub const WATCH: &str = "app-watch";

/// What this account may do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct May {
    /// Keep lists of its own: anyone but a guest.
    pub keep: bool,
    /// Look after the server.
    pub manage: bool,
}

/// The title a page is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    pub kind: String,
    /// Its number, as the server's own calls take it.
    pub id: String,
    /// The header's node.
    header: String,
}

impl About {
    /// What the server's calls about its details name it as: `show` or `item`.
    pub fn target(&self) -> &'static str {
        if self.kind == "show" { "show" } else { "item" }
    }

    pub fn is_title(&self) -> bool {
        TITLES.contains(&self.kind.as_str())
    }
}

/// What else there is to say of a title, asked for after its page is shown.
#[derive(Clone, Debug, Default)]
pub struct More {
    pub item: Option<Item>,
    /// Its season and show, the highest first.
    pub above: Vec<Item>,
    /// Its library: the number and the name.
    pub library: Option<(String, String)>,
    pub offers: Option<WatchOffers>,
    /// The show's episodes are listed in a way of its own.
    pub own_layout: bool,
    pub modules: Vec<ModuleAction>,
}

/// A number, however the page says it: a show's may be `show-5`.
fn number(id: &str) -> Option<String> {
    let id = id.strip_prefix("show-").unwrap_or(id);
    (!id.is_empty() && id.bytes().all(|c| c.is_ascii_digit())).then(|| id.to_owned())
}

/// The title a page is about, or none where it isn't a title's page.
pub fn about(document: &Document) -> Option<About> {
    if document.page.kind != "detail" {
        return None;
    }
    let header = document.root.children.iter().find(|node| node.component == "DetailHeader")?;
    let kind = header.props.text("kind");
    if !KINDS.contains(&kind) {
        return None;
    }
    let of = |name: &str| document.page.params.get(name).map(String::as_str).and_then(number);
    let id = number(header.props.text("itemId")).or_else(|| of("item")).or_else(|| of("show"));
    // A collection's number isn't a title's.
    let id = if kind == "collection" { String::new() } else { id? };
    Some(About { kind: kind.to_owned(), id, header: header.id.clone() })
}

fn button(id: &str, label: &str, icon: &str, action: Value) -> Value {
    json!({"id": id, "label": label, "icon": icon, "action": action})
}

fn navigate(to: String) -> Value {
    json!({"type": "navigate", "to": to})
}

fn node(value: Value) -> Option<Node> {
    serde_json::from_value(value).map_err(|error| log::warn!("A row of the app's own can't be made: {error}")).ok()
}

/// The app's own words for what the server's button does, where the web says the same thing with others.
fn label(id: &str, kind: &str) -> Option<&'static str> {
    Some(match id {
        "edit" => "Edit details",
        "fixMatch" => "Choose the match",
        "canvas" => "Canvas",
        "markers" if kind == "show" => "Skip times",
        "markers" => "Edit scenes and skips",
        "versions" => "Extras and versions",
        _ => return None,
    })
}

/// Whether a module's button is for this title. A list that names kinds is for those alone.
fn is_for(action: &ModuleAction, about: &About, more: &More, may: May) -> bool {
    let library = more.item.as_ref().and_then(|item| item.library_kind.as_ref());
    let library = library.and_then(|kind| serde_json::to_value(kind).ok());
    let library = library.as_ref().and_then(Value::as_str).unwrap_or_default();
    let own = more.item.as_ref().and_then(|item| item.module_kind.as_deref()).unwrap_or_default();
    let takes = |kinds: &[String], known: &[&str]| {
        kinds.is_empty() || known.iter().any(|kind| !kind.is_empty() && kinds.iter().any(|each| each == kind))
    };
    matches!(action.on, ModuleActionOn::Item)
        && (may.manage || !action.admin)
        && takes(&action.media_kinds, &[&about.kind, own])
        && takes(&action.library_kinds, &[library])
}

/// A module's button on a title or a library: where it leads, or the command it runs. `about` is `item` or `library`.
pub fn module_button(action: &ModuleAction, about: &str, id: &str) -> Option<Value> {
    let name = format!("app-module-{}.{}", action.module, action.id);
    let confirm = action.confirm.clone().unwrap_or_default();
    if let Some(to) = crate::settings_home::leads(&action.module, &action.run) {
        let mut does = navigate(format!("{to}?{about}={id}"));
        does["confirm"] = confirm.into();
        return Some(button(&name, &action.label, "plug", does));
    }
    let command = action.run.command.as_ref()?;
    let does = json!({"type": "command", "op": "app.module", "item": format!("{about}/{id}/{command}"), "confirm": confirm});
    Some(button(&name, &action.label, "plug", does))
}

/// The header's buttons as every app has them: Play, what is pressed often beside it, and the rest in one menu, with
/// the title's upkeep last. Answers how many stand on their own.
fn ordered(buttons: Vec<Value>, kind: &str) -> (Vec<Value>, usize) {
    let id = |button: &Value| button["id"].as_str().unwrap_or_default().to_owned();
    let mut rest = buttons;
    let main = rest
        .iter()
        .position(|button| button["primary"] == true)
        .or_else(|| rest.iter().position(|button| button["id"] == "play"));
    let mut out: Vec<Value> = main.map(|at| rest.remove(at)).into_iter().collect();
    let shuffle = (kind == "collection").then_some("shuffle");
    for name in shuffle.into_iter().chain(BESIDE) {
        if let Some(at) = rest.iter().position(|button| button["id"] == name) {
            out.push(rest.remove(at));
        }
    }
    let shown = out.len();
    rest.sort_by_key(|button| {
        let id = id(button);
        match (FIRST.iter().position(|each| *each == id), UPKEEP.iter().position(|each| *each == id)) {
            (Some(at), _) => (0, at),
            (None, Some(at)) => (2, at),
            // Sorting keeps the page's own order among these.
            (None, None) => (1, 0),
        }
    });
    out.extend(rest);
    (out, shown)
}

/// The header with its buttons in order and what this account may do besides.
fn dress(header: &mut Node, about: &About, may: May, more: Option<&More>) {
    let mut buttons = match header.props.get("actions") {
        Some(Value::Array(buttons)) => buttons.clone(),
        _ => Vec::new(),
    };
    // Made again each time, so that nothing is there twice.
    buttons.retain(|button| !button["id"].as_str().unwrap_or_default().starts_with("app-"));
    for button in &mut buttons {
        if let Some(words) = button["id"].as_str().and_then(|id| label(id, &about.kind)) {
            button["label"] = words.into();
        }
    }
    let has = |buttons: &[Value], id: &str| buttons.iter().any(|button| button["id"] == id);
    if about.is_title() {
        let (id, target) = (&about.id, about.target());
        if may.keep {
            buttons.push(button("app-save", "Save to collection or playlist", "plus", navigate(format!("/save-to/{id}"))));
            if about.kind != "show" && !has(&buttons, "versions") {
                buttons.push(button("app-versions", "Extras and versions", "collection", navigate(format!("/versions/{id}"))));
            }
        }
        if may.manage {
            let ask = json!({"type": "command", "op": "app.title.refresh", "item": format!("{target}/{id}")});
            buttons.push(button("app-refresh", "Check for new details", "refresh", ask));
            buttons.push(button("app-artwork", "Artwork", "photo", navigate(format!("{ARTWORK}{target}/{id}"))));
            if more.is_some_and(|more| more.own_layout) {
                let usual = json!({"type": "command", "op": "app.episodes.usual", "item": id});
                buttons.push(button("app-usual", "Use the default layout", "list", usual));
            }
        }
        if let Some(more) = more {
            let theirs = more.modules.iter().filter(|action| is_for(action, about, more, may));
            buttons.extend(theirs.filter_map(|action| module_button(action, "item", id)));
        }
    }
    if buttons.is_empty() {
        return;
    }
    let (buttons, shown) = ordered(buttons, &about.kind);
    header.props.insert("actions".into(), buttons.into());
    header.props.insert("menuAfter".into(), shown.max(1).into());
    // Worked out again for the window from the number above.
    header.props.remove("menuAsked");
}

/// Puts a title's page in the app's order as it comes, with empty rows for what is asked for after it.
pub fn arrange(document: &mut Document, may: May) {
    let Some(about) = about(document) else { return };
    let Some(at) = document.root.children.iter().position(|node| node.id == about.header) else { return };
    dress(&mut document.root.children[at], &about, may, None);
    let empty = |id: &str| node(json!({"type": "Stack", "id": id, "hidden": true}));
    if let Some(way) = empty(WAY) {
        document.root.children.insert(at + 1, way);
    }
    if let Some(watch) = empty(WATCH) {
        document.root.children.push(watch);
    }
}

fn link(id: String, label: &str, to: String) -> Value {
    json!({"type": "Button", "id": id, "props": {"label": label, "variant": "ghost"}, "action": navigate(to)})
}

/// Where the title is: its library, its show and season, and its genres.
fn way(more: &More) -> Vec<Value> {
    let encode = crate::api::encode;
    let mut row = Vec::new();
    let Some(item) = &more.item else { return row };
    if let Some((id, name)) = &more.library {
        row.push(link("app-way-library".into(), name, format!("/library/{id}")));
    }
    let above = |kind: ItemKind| more.above.iter().find(|item| item.kind == kind);
    let show = above(ItemKind::Show);
    if let Some(show) = show {
        row.push(link("app-way-show".into(), &show.title, format!("/show/{}", show.id)));
    }
    if let Some(season) = above(ItemKind::Season) {
        let number = season.index.unwrap_or_default();
        let name = if number == 0 { "Specials".to_owned() } else { format!("Season {number}") };
        let to = show.map_or_else(|| format!("/item/{}", season.id), |show| format!("/show/{}?season={number}", show.id));
        row.push(link("app-way-season".into(), &name, to));
    }
    if let (ItemKind::Episode, Some(number)) = (item.kind, item.index) {
        row.push(json!({"type": "Text", "id": "app-way-episode", "props": {"role": "caption", "text": format!("Episode {number}")}}));
    }
    if let Some((library, _)) = &more.library {
        for (at, genre) in item.genres.iter().flatten().take(GENRES).enumerate() {
            row.push(link(format!("app-way-genre-{at}"), genre, format!("/library/{library}?genre={}", encode(genre))));
        }
    }
    row
}

fn how(kind: WatchKind) -> &'static str {
    match kind {
        WatchKind::Subscription => "With a subscription",
        WatchKind::Free => "Free",
        WatchKind::Ads => "Free with adverts",
        WatchKind::Rent => "To rent",
        WatchKind::Buy => "To buy",
        _ => "Elsewhere",
    }
}

/// Where else it can be watched, what it is kept as, and everything of its network.
fn watch(more: &More) -> Vec<Value> {
    let mut rows = Vec::new();
    if let Some(offers) = more.offers.as_ref().filter(|offers| !offers.groups.is_empty()) {
        for (at, group) in offers.groups.iter().enumerate() {
            let names: Vec<_> = group.services.iter().map(|service| service.name.as_str()).collect();
            rows.push(json!({"type": "ListItem", "id": format!("app-watch-{at}"),
                "props": {"title": how(group.kind), "subtitle": names.join(", ")}}));
        }
        // A link that came from elsewhere is only followed when it is a web address.
        if let Some(link) = offers.link.as_ref().filter(|link| link.starts_with("https://") || link.starts_with("http://")) {
            rows.push(json!({"type": "ListItem", "id": "app-watch-all",
                "props": {"title": "See all offers", "subtitle": offers.credit.clone().unwrap_or_default()},
                "action": {"type": "external", "url": link}}));
        }
    }
    let mut out = Vec::new();
    if !rows.is_empty() {
        out.push(json!({"type": "List", "id": "app-watch-list", "props": {"title": "Where to watch"}, "children": rows}));
    }
    let Some(item) = &more.item else { return out };
    let mut last = Vec::new();
    let source = match item.source {
        Some(ItemSourceKind::DiscImage) => "Source: disc image",
        Some(ItemSourceKind::DiscFolder) => "Source: disc folder",
        _ => "",
    };
    if !source.is_empty() {
        last.push(json!({"type": "Text", "id": "app-watch-source", "props": {"role": "caption", "text": source}}));
    }
    if let Some(network) = item.network.as_deref().filter(|network| !network.is_empty()) {
        let to = format!("/network/{}", crate::api::encode(network));
        last.push(link("app-watch-network".into(), &format!("See all: {network}"), to));
    }
    if !last.is_empty() {
        out.push(json!({"type": "Stack", "id": "app-watch-last",
            "props": {"direction": "row", "align": "center", "gap": "s"}, "children": last}));
    }
    out
}

/// The nodes of the page that say more now that this is known, each to take the place of the one with its ID.
pub fn with_more(document: &Document, may: May, more: &More) -> Vec<Node> {
    let Some(about) = about(document) else { return Vec::new() };
    let mut out = Vec::new();
    if let Some(mut header) = document.root.children.iter().find(|node| node.id == about.header).cloned() {
        dress(&mut header, &about, may, Some(more));
        out.push(header);
    }
    let mut put = |id: &str, mut props: Map<String, Value>, rows: Vec<Value>| {
        if !rows.is_empty() {
            props.insert("gap".into(), "s".into());
            out.extend(node(json!({"type": "Stack", "id": id, "props": props, "children": rows})));
        }
    };
    let row = json!({"direction": "row", "align": "center"});
    put(WAY, row.as_object().cloned().unwrap_or_default(), way(more));
    put(WATCH, Map::new(), watch(more));
    out
}

// The page a title's pictures are chosen on, which the app makes itself: the server leaves it to the apps.

/// Where it is, followed by `<item or show>/<number>`.
pub const ARTWORK: &str = "/artwork/";
/// The pictures a title can have, and what each is called.
pub const PICTURES: [(&str, &str); 4] =
    [("poster", "Poster"), ("backdrop", "Backdrop"), ("banner", "Banner"), ("logo", "Title logo")];

/// What the page of pictures is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artwork {
    pub target: String,
    pub id: String,
    pub kind: &'static str,
}

/// One picture there is to choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// What the server takes it by.
    pub url: String,
    /// Where it is drawn from.
    pub shown: String,
    pub from: String,
    pub in_use: bool,
}

/// What the page says.
#[derive(Clone, Debug, Default)]
pub struct Pictures {
    pub name: String,
    pub kinds: Vec<&'static str>,
    pub choices: Vec<Choice>,
    pub warnings: Vec<String>,
    /// It has a picture now, which can be taken away.
    pub has: bool,
    /// The source's own picture can come back.
    pub reverts: bool,
}

/// Reads such a route.
pub fn artwork(route: &str) -> Option<Artwork> {
    let (path, query) = route.split_once('?').unwrap_or((route, ""));
    let (target, id) = path.strip_prefix(ARTWORK)?.split_once('/')?;
    if !matches!(target, "item" | "show") || number(id).as_deref() != Some(id) {
        return None;
    }
    let asked = query.split('&').find_map(|pair| pair.strip_prefix("tab=")).unwrap_or_default();
    let kind = PICTURES.iter().find(|(kind, _)| *kind == asked).map_or(PICTURES[0].0, |(kind, _)| kind);
    Some(Artwork { target: target.to_owned(), id: id.to_owned(), kind })
}

/// The page, laid out as the title's own is (`like`).
pub fn artwork_page(of: &Artwork, pictures: &Pictures, like: &Document) -> Document {
    let Artwork { target, id, kind } = of;
    let name = PICTURES.iter().find(|(each, _)| each == kind).map_or("Picture", |(_, name)| name);
    let command = |op: &str, more: &str| json!({"type": "command", "op": op, "item": format!("{target}/{id}/{kind}{more}")});
    let does = |id: &str, label: &str, action: Value| {
        json!({"type": "Button", "id": id, "props": {"label": label, "variant": "secondary"}, "action": action})
    };
    let tabs = pictures.kinds.iter().filter(|_| pictures.kinds.len() > 1).map(|each| {
        let label = PICTURES.iter().find(|(kind, _)| kind == each).map_or("Picture", |(_, name)| name);
        let look = if each == kind { "primary" } else { "secondary" };
        json!({"type": "Button", "id": format!("app-art-kind-{each}"), "props": {"label": label, "variant": look},
            "action": {"type": "command", "op": "app.art.kind", "item": each}})
    });
    let row = |id: &str, children: Vec<Value>| {
        json!({"type": "Stack", "id": id, "props": {"direction": "row", "gap": "s"}, "children": children})
    };
    let mut children = Vec::new();
    let tabs: Vec<_> = tabs.collect();
    if !tabs.is_empty() {
        children.push(row("app-art-kinds", tabs));
    }
    let mut own = vec![does("app-art-upload", "Upload a file", command("app.art.upload", ""))];
    if target == "item" && matches!(*kind, "poster" | "backdrop") {
        own.push(does("app-art-frame", "Use a frame from the video", command("app.art.frame", "")));
    }
    if pictures.has {
        let mut remove = command("app.art.remove", "");
        remove["confirm"] = "Take this picture away from the title?".into();
        own.push(does("app-art-remove", "Remove the picture", remove));
    }
    if pictures.reverts {
        own.push(does("app-art-revert", "Back to the source’s picture", command("app.art.revert", "")));
    }
    children.push(row("app-art-own", own));
    children.extend(pictures.warnings.iter().enumerate().map(
        |(at, words)| json!({"type": "Text", "id": format!("app-art-note-{at}"), "props": {"role": "caption", "text": words}}),
    ));
    if pictures.choices.is_empty() {
        children.push(json!({"type": "Text", "id": "app-art-none",
            "props": {"role": "body", "text": "No pictures were found for this. Bring your own."}}));
    } else {
        let style = if *kind == "poster" { "poster" } else { "landscape" };
        let cards = pictures.choices.iter().enumerate().map(|(at, choice)| {
            let mut card = json!({"type": "Card", "id": format!("app-art-{at}"),
                "props": {"style": style, "title": if choice.in_use { "In use" } else { &choice.from },
                    "image": {"url": choice.shown}},
                // A card without its place among the stops can't be chosen.
                "focus": {"order": at + 1, "group": "app-art"}});
            // The one in use has nothing more to do.
            if !choice.in_use {
                card["action"] = command("app.art.use", &format!("/{}", choice.url));
            }
            card
        });
        children.push(json!({"type": "Grid", "id": "app-art", "props": {"title": name, "cardStyle": style},
            "children": cards.collect::<Vec<_>>()}));
    }
    let title = format!("Artwork for {}", pictures.name);
    let mut document = Document { layout: like.layout.clone(), meta: like.meta.clone(), version: like.version.clone(), ..Document::default() };
    (document.page.id, document.page.kind, document.page.title) = ("app-artwork".into(), "custom".into(), title.clone());
    if let Some(root) = node(json!({"type": "Page", "id": "page", "props": {"title": title}, "children": children})) {
        document.root = root;
    }
    document
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: May = May { keep: true, manage: true };

    fn page(kind: &str, ids: &[&str]) -> Document {
        let actions: Vec<_> = ids.iter().map(|id| json!({"id": id, "label": id, "primary": *id == "play"})).collect();
        let mut document = Document::default();
        document.page.kind = "detail".into();
        document.root.children.push(
            serde_json::from_value(json!({"type": "DetailHeader", "id": "header",
                "props": {"kind": kind, "itemId": "7", "title": "Made up", "actions": actions}}))
            .unwrap(),
        );
        document
    }

    fn ids(node: &Node) -> Vec<String> {
        let Some(Value::Array(actions)) = node.props.get("actions") else { return Vec::new() };
        actions.iter().map(|action| action["id"].as_str().unwrap().to_owned()).collect()
    }

    fn item(value: Value) -> Item {
        let mut whole = json!({"id": "7", "libraryId": "2", "kind": "episode", "title": "Made up", "addedAt": ""});
        whole.as_object_mut().unwrap().extend(value.as_object().unwrap().clone());
        serde_json::from_value(whole).unwrap()
    }

    #[test]
    fn the_buttons_are_in_one_order_and_upkeep_is_last() {
        let mut film = page("movie", &["edit", "download", "toLibrary", "share", "watched", "play", "watchLater", "restart", "scan"]);
        arrange(&mut film, OWNER);
        let header = &film.root.children[0];
        assert_eq!(ids(header), [
            "play", "watchLater", "watched", "share", "restart", "download", "toLibrary", "app-save", "app-versions", "edit",
            "app-refresh", "app-artwork", "scan",
        ]);
        assert_eq!(header.props.int("menuAfter", 0), 4);
    }

    #[test]
    fn who_may_not_is_offered_nothing_more() {
        let mut film = page("movie", &["play", "share"]);
        arrange(&mut film, May::default());
        assert_eq!(ids(&film.root.children[0]), ["play", "share"]);
        let mut film = page("movie", &["play"]);
        arrange(&mut film, May { keep: true, manage: false });
        assert_eq!(ids(&film.root.children[0]), ["play", "app-save", "app-versions"]);
    }

    #[test]
    fn an_album_keeps_the_pages_own_order() {
        let mut album = page("album", &["more", "play"]);
        arrange(&mut album, OWNER);
        assert_eq!((ids(&album.root.children[0]), album.root.children.len()), (vec!["more".into(), "play".into()], 1));
    }

    #[test]
    fn an_episode_leads_up_to_its_season_and_show() {
        let mut document = page("episode", &["play"]);
        arrange(&mut document, OWNER);
        let more = More {
            item: Some(item(json!({"index": 3, "genres": ["Made & up"], "network": "Channel one"}))),
            above: vec![
                item(json!({"id": "4", "kind": "show", "title": "A show"})),
                item(json!({"id": "5", "kind": "season", "title": "", "index": 2})),
            ],
            library: Some(("2".into(), "Shows".into())),
            ..More::default()
        };
        let nodes = with_more(&document, OWNER, &more);
        let way = nodes.iter().find(|node| node.id == WAY).unwrap();
        let to: Vec<_> =
            way.children.iter().filter_map(|node| node.action.as_ref()).map(|action| action.to.as_str()).collect();
        assert_eq!(to, ["/library/2", "/show/4", "/show/4?season=2", "/library/2?genre=Made%20%26%20up"]);
        // Said once more, nothing is there twice.
        document.root.children[0] = nodes[0].clone();
        assert_eq!(ids(&with_more(&document, OWNER, &more)[0]), ids(&nodes[0]));
    }

    #[test]
    fn a_modules_button_is_only_on_the_kinds_it_is_for() {
        let action = |value: Value| -> ModuleAction {
            let mut whole = json!({"module": "made-up", "id": "go", "label": "Go", "admin": false, "on": "item",
                "mediaKinds": [], "libraryKinds": [], "run": {"command": "made-up.go"}});
            whole.as_object_mut().unwrap().extend(value.as_object().unwrap().clone());
            serde_json::from_value(whole).unwrap()
        };
        let document = page("movie", &["play"]);
        let count = |action: ModuleAction, may: May| {
            let more = More { modules: vec![action], ..More::default() };
            ids(&with_more(&document, may, &more)[0]).iter().filter(|id| id.starts_with("app-module")).count()
        };
        assert_eq!(count(action(json!({})), May::default()), 1);
        assert_eq!(count(action(json!({"admin": true})), May::default()), 0);
        assert_eq!(count(action(json!({"mediaKinds": ["episode"]})), OWNER), 0);
        // The library isn't known, so one for a kind of library isn't offered.
        assert_eq!(count(action(json!({"libraryKinds": ["movies"]})), OWNER), 0);
        assert_eq!(count(action(json!({"on": "library"})), OWNER), 0);
    }

    #[test]
    fn a_route_of_pictures_is_of_one_title() {
        let of = artwork("/artwork/show/12?tab=logo").unwrap();
        assert_eq!((of.target.as_str(), of.id.as_str(), of.kind), ("show", "12", "logo"));
        assert_eq!(artwork("/artwork/item/12").unwrap().kind, "poster");
        for no in ["/artwork/item/", "/artwork/item/../x", "/artwork/other/1", "/item/1"] {
            assert_eq!(artwork(no), None, "{no}");
        }
    }

    #[test]
    fn the_picture_in_use_is_not_chosen_again() {
        let of = artwork("/artwork/item/12").unwrap();
        let choice = |url: &str, in_use| Choice { url: url.into(), shown: url.into(), from: "Beside the file".into(), in_use };
        let pictures = Pictures {
            name: "Made up".into(),
            kinds: vec!["poster", "logo"],
            choices: vec![choice("a", true), choice("https://b/c", false)],
            has: true,
            ..Pictures::default()
        };
        let page = artwork_page(&of, &pictures, &Document::default());
        let grid = page.root.children.iter().find(|node| node.component == "Grid").unwrap();
        assert!(grid.children[0].action.is_none());
        assert_eq!(grid.children[1].action.as_ref().unwrap().item, "item/12/poster/https://b/c");
    }
}
