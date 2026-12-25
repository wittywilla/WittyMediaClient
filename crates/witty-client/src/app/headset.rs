//! How a server's page is fitted to a headset's panel: large and near, where a few things take a head turn or are
//! louder than they need to be. Only a headset's host does any of this.

use witty_screens::{Document, Node, PropsExt};

/// The most a person's round picture is across, in points (142 mm on a panel a metre away): six and more in sight.
const FACE: i64 = 96;
/// How far a library's heading stands under the menu, in points: 32 mm.
const UNDER_MENU: f32 = 22.0;

pub(super) fn fit(document: &mut Document) {
    // Home's greeting is one quiet line in the letters of the rows' headings, not a title over them.
    if document.page.kind == "home" {
        for node in &mut document.root.children {
            if node.component == "Text" && node.props.text("role") == "pageTitle" {
                node.props.insert("role".into(), "heading".into());
                node.props.insert("maxLines".into(), 1.into());
            }
        }
    }
    faces(&mut document.root);
}

fn faces(node: &mut Node) {
    if node.props.text("cardStyle") == "person"
        && let Some(card) = node.props.get_mut("card").and_then(|card| card.as_object_mut())
    {
        let number = |card: &serde_json::Map<String, serde_json::Value>, key: &str| {
            card.get(key).and_then(serde_json::Value::as_i64)
        };
        if let Some(wide) = number(card, "width").filter(|wide| *wide > FACE) {
            if let Some(high) = number(card, "height") {
                card.insert("height".into(), (high * FACE / wide).into());
            }
            card.insert("width".into(), FACE.into());
        }
    }
    node.children.iter_mut().for_each(faces);
}

/// What a page's window gives up at its top so that its heading has its room under the menu.
pub(super) fn under_menu(document: &Document) -> f32 {
    if document.page.kind != "library" {
        return 0.0;
    }
    let usual = document.layout.as_ref().and_then(|layout| layout.spacing.get("m")).copied().unwrap_or(16);
    (UNDER_MENU - usual as f32).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_are_small_and_the_greeting_is_a_line() {
        let mut document: Document = serde_json::from_value(serde_json::json!({
            "version": 9,
            "page": {"id": "home", "kind": "home", "title": "Home"},
            "root": {"type": "Page", "id": "page", "children": [
                {"type": "Text", "id": "greeting", "props": {"role": "pageTitle", "text": "Good evening"}},
                {"type": "Credits", "id": "cast", "props": {"cardStyle": "person", "card": {"width": 200, "height": 200}}},
            ]},
        }))
        .expect("a page");
        fit(&mut document);
        let [greeting, cast] = document.root.children.as_slice() else { panic!("two nodes") };
        assert_eq!(greeting.props.text("role"), "heading");
        assert_eq!(cast.props.get("card").and_then(|card| card["width"].as_i64()), Some(FACE));
    }
}
