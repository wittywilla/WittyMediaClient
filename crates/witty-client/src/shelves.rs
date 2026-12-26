//! What the app adds to a library's page beside what the server drew: the buttons of its title's row, which are the
//! saved views, more filters, arranging the page and managing the library.

use serde_json::{Value, json};
use witty_client_api::types::{BrowseFilters, BrowseValue, LibraryKind};
use witty_screens::{Document, Node, PropsExt};

/// The parts of a library's address that are filters, which a saved view keeps.
const KEYS: [&str; 23] = [
    "genre", "decade", "year", "content", "resolution", "watched", "studio", "network", "tag", "audio", "subtitle", "audioFormat",
    "edition", "series", "kind", "service", "reading", "format", "platform", "minRating", "within", "sort", "desc",
];
/// The filters the page's own bar doesn't have, and what each is called.
pub const FIELDS: [(&str, &str); 4] =
    [("network", "TV network"), ("year", "Year"), ("kind", "On disc"), ("series", "Movie series")];
/// What a title can be kept on.
const DISCS: [(&str, &str); 4] =
    [("disc", "On any disc"), ("dvd", "On DVD"), ("bluray", "On Blu-ray"), ("video", "Not on a disc")];
/// The most saved views that stand in the title's row. The rest are in the page's menu.
const VIEWS: usize = 4;

/// The library a page is of, and what this account may do there.
#[derive(Clone, Debug, Default)]
pub struct Here {
    pub kind: Option<LibraryKind>,
    /// The views this person saved of it: a name and where it leads.
    pub views: Vec<(String, String)>,
    pub admin: bool,
    /// There is room in the title's row for more than a button or two, and a pointer to arrange with.
    pub wide: bool,
}

/// The library a page is of.
pub fn library(document: &Document) -> Option<&str> {
    let library = document.page.params.get("library").filter(|_| document.page.kind == "library")?;
    (!library.is_empty()).then_some(library.as_str())
}

/// Whether the library's page takes the filters above.
fn shelved(kind: &LibraryKind) -> bool {
    use LibraryKind::{Anime, Discs, Movies, Shows, Videos};
    matches!(kind, Movies | Shows | Anime | Discs | Videos)
}

/// Whether these are the parts of an address that someone chose, not only the tab.
pub fn filtered(query: &[(String, String)]) -> bool {
    query.iter().any(|(name, value)| !value.is_empty() && KEYS.contains(&name.as_str()))
}

/// Every filter taken away, for the whole of the library.
pub fn cleared(query: &[(String, String)]) -> Vec<(String, String)> {
    let filters = query.iter().filter(|(name, _)| KEYS.contains(&name.as_str()));
    filters.map(|(name, _)| (name.clone(), String::new())).chain([("tab".to_owned(), "titles".to_owned())]).collect()
}

fn value<'q>(query: &'q [(String, String)], name: &str) -> &'q str {
    query.iter().find(|(each, _)| each == name).map_or("", |(_, value)| value.as_str())
}

fn is_empty(root: &Node) -> bool {
    let bare = |node: &Node| {
        node.component == "Grid" && node.children.is_empty() && !matches!(node.state.as_str(), "deferred" | "error" | "loading")
    };
    bare(root) || root.children.iter().any(is_empty)
}

/// Puts the buttons in the title's row.
pub fn arrange(document: &mut Document, here: &Here, query: &[(String, String)]) {
    let (Some(library), Some(kind)) = (library(document).map(str::to_owned), &here.kind) else { return };
    // Music has pages of its own.
    if matches!(kind, LibraryKind::Music | LibraryKind::Photos) {
        return;
    }
    let button = |id: &str, label: &str, action: Value| json!({"id": id, "label": label, "action": action});
    let command = |op: &str| json!({"type": "command", "op": op, "item": library});
    let mut buttons = match document.root.props.get("actions") {
        Some(Value::Array(buttons)) => buttons.clone(),
        _ => Vec::new(),
    };
    if here.wide {
        let own = here.views.iter().filter(|(_, to)| to.starts_with('/') && !to.starts_with("//")).take(VIEWS);
        buttons.extend(own.enumerate().map(|(at, (name, to))| {
            button(&format!("app-view-{at}"), name, json!({"type": "navigate", "to": to}))
        }));
    }
    if filtered(query) {
        buttons.push(button("app-save-view", "Save this view", command("app.view.save")));
        buttons.push(button("app-clear", "Clear filters", command("app.filters.clear")));
    }
    if shelved(kind) {
        let set = FIELDS.iter().filter(|(name, _)| !value(query, name).is_empty()).count();
        let label = if set > 0 { format!("More filters · {set}") } else { "More filters".to_owned() };
        buttons.push(button("app-filters", &label, command("app.filters")));
    }
    let arranges = document.personal.as_ref().is_some_and(|info| info.editable && !info.sections.is_empty());
    if here.wide && arranges {
        buttons.push(button(CUSTOMISE, "Customize this page", json!({"type": "command", "op": super::app::CUSTOMISE_OP})));
    }
    if here.admin {
        buttons.push(button("app-manage", "Manage", command("app.library.manage")));
    }
    if !buttons.is_empty() {
        document.root.props.insert("actions".into(), buttons.into());
    }
    if here.admin && query.is_empty() && is_empty(&document.root) {
        let check = json!({"type": "Button", "id": "app-check-folders",
            "props": {"label": "Check its folders", "variant": "secondary"},
            "action": {"type": "navigate", "to": format!("/manage/library/{library}")}});
        document.root.children.extend(serde_json::from_value::<Node>(check).ok());
    }
}

/// The button that arranges the page, in the title's row.
const CUSTOMISE: &str = "app-customise";

/// Whether the page's title has the button that arranges it, so that its foot needs none.
pub fn has_customise(document: &Document) -> bool {
    let Some(Value::Array(buttons)) = document.root.props.get("actions") else { return false };
    buttons.iter().any(|button| button["id"] == CUSTOMISE)
}

/// What each filter is now, as the lines of a menu: its name, and what to say.
pub fn fields(query: &[(String, String)], filters: &BrowseFilters) -> Vec<(&'static str, String)> {
    let there = |name: &str| match name {
        "network" => !filters.networks.is_empty(),
        "year" => !filters.years.is_empty(),
        "series" => !filters.series.is_empty(),
        _ => true,
    };
    let of = |name: &str| {
        let now = value(query, name);
        choices(name, filters).into_iter().find(|(each, _)| each == now && !now.is_empty()).map_or_else(
            || if now.is_empty() { "Any".to_owned() } else { now.to_owned() },
            |(_, label)| label,
        )
    };
    FIELDS.iter().filter(|(name, _)| there(name)).map(|(name, label)| (*name, format!("{label}: {}", of(name)))).collect()
}

/// What a filter can be: the value and what is said of it. The first takes it away.
pub fn choices(name: &str, filters: &BrowseFilters) -> Vec<(String, String)> {
    let any = (String::new(), "Any".to_owned());
    let listed = |list: &[BrowseValue]| list.iter().map(|each| (each.value.clone(), format!("{} ({})", each.label, each.count))).collect();
    let rest: Vec<(String, String)> = match name {
        "network" => listed(&filters.networks),
        "year" => listed(&filters.years),
        "series" => listed(&filters.series),
        "kind" => DISCS.iter().map(|(value, label)| ((*value).to_owned(), (*label).to_owned())).collect(),
        _ => Vec::new(),
    };
    std::iter::once(any).chain(rest).collect()
}

/// The months, as a season of a saved view begins and ends.
pub const MONTHS: [(&str, u32); 12] = [
    ("January", 31), ("February", 29), ("March", 31), ("April", 30), ("May", 31), ("June", 30), ("July", 31), ("August", 31),
    ("September", 30), ("October", 31), ("November", 30), ("December", 31),
];

/// A day of the year as the server keeps it, from the numbers a menu gave: `10-5` is `10-05`.
pub fn day(text: &str) -> Option<String> {
    let (month, day) = text.split_once('-')?;
    let (month, day): (usize, u32) = (month.parse().ok()?, day.parse().ok()?);
    let most = MONTHS.get(month.checked_sub(1)?)?.1;
    (1..=most).contains(&day).then(|| format!("{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Document {
        let mut document = Document::default();
        document.page.kind = "library".into();
        document.page.params.insert("library".into(), "2".into());
        document
    }

    fn query(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
    }

    fn labels(document: &Document) -> Vec<String> {
        let Some(Value::Array(buttons)) = document.root.props.get("actions") else { return Vec::new() };
        buttons.iter().map(|button| button["label"].as_str().unwrap().to_owned()).collect()
    }

    #[test]
    fn a_filtered_library_can_be_saved_and_cleared() {
        let here = Here { kind: Some(LibraryKind::Movies), wide: true, ..Here::default() };
        let mut plain = page();
        arrange(&mut plain, &here, &query(&[("tab", "titles")]));
        assert_eq!(labels(&plain), ["More filters"]);
        let mut chosen = page();
        let asked = query(&[("tab", "titles"), ("year", "1950"), ("genre", "Made up")]);
        arrange(&mut chosen, &here, &asked);
        assert_eq!(labels(&chosen), ["Save this view", "Clear filters", "More filters · 1"]);
        assert_eq!(cleared(&asked), query(&[("year", ""), ("genre", ""), ("tab", "titles")]));
    }

    #[test]
    fn only_an_administrator_manages_it() {
        let mut document = page();
        document.root.children.push(Node { component: "Grid".into(), id: "all".into(), ..Node::default() });
        let here = Here { kind: Some(LibraryKind::Books), admin: true, ..Here::default() };
        arrange(&mut document, &here, &[]);
        assert_eq!((labels(&document), document.root.children.len()), (vec!["Manage".to_owned()], 2));
        let mut other = page();
        arrange(&mut other, &Here { admin: false, ..here }, &[]);
        assert!(labels(&other).is_empty());
    }

    #[test]
    fn a_library_that_isnt_known_gets_nothing() {
        let mut document = page();
        arrange(&mut document, &Here { admin: true, wide: true, ..Here::default() }, &[]);
        assert!(labels(&document).is_empty());
    }

    #[test]
    fn a_day_has_to_be_in_its_month() {
        assert_eq!(day("10-5").as_deref(), Some("10-05"));
        for wrong in ["2-30", "13-1", "0-1", "4-0", "", "4"] {
            assert_eq!(day(wrong), None, "{wrong}");
        }
    }
}
