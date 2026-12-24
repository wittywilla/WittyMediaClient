//! What a remote's colour keys do on a page is what the page declares, so that the hints it shows and the keys agree
//! everywhere it is drawn. Nothing is bound here: a key the page says nothing of does nothing.

use serde::Deserialize;
use serde_json::Value;
use witty_screens::{Action, Node, PropsExt};

/// What a part's own `keys` give this one.
fn own(node: &Node, key: &str) -> Option<Action> {
    let found = node.props.array("keys").iter().filter_map(Value::as_object).find(|one| one.text("key") == key)?;
    Action::deserialize(found.get("action")?).ok()
}

fn of(node: &Node, component: &str, key: &str) -> Option<Action> {
    let here = (node.component == component).then(|| own(node, key)).flatten();
    here.or_else(|| node.children.iter().find_map(|child| of(child, component, key)))
}

/// Whether a page says at its foot what the keys do.
pub fn hints(page: &Node) -> bool {
    page.component == "KeyLegend" || page.children.iter().any(hints)
}

/// What a key does with the highlight on a programme of a guide: what the guide says, else what the page's legend
/// says. `{item}` in an address is the programme and `{row}` its channel; a command without an item is about the
/// programme, and is told the channel.
pub fn declared(page: &Node, key: &str, row: &str, slot: &str) -> Option<Action> {
    let mut action = of(page, "TimeGrid", key).or_else(|| of(page, "KeyLegend", key))?;
    let item = if slot.is_empty() { row } else { slot };
    if action.kind == "navigate" {
        action.to = action.to.replace("{item}", &crate::api::encode(item)).replace("{row}", &crate::api::encode(row));
    } else if action.item.is_empty() && !item.is_empty() {
        action.item = item.into();
        action.params.entry("row").or_insert_with(|| row.into());
    }
    Some(action)
}

/// The names a guide gives a channel's row and a programme on it, by where the highlight is.
pub fn named(page: &Node, row: &str, start: i64) -> String {
    fn find<'a>(node: &'a Node, row: &str, start: i64) -> Option<&'a str> {
        if node.component == "TimeGrid" {
            let row = node.children.iter().find(|one| one.id == row)?;
            return row.children.iter().find(|slot| slot.props.int("start", 0) == start).map(|slot| slot.id.as_str());
        }
        node.children.iter().find_map(|child| find(child, row, start))
    }
    find(page, row, start).unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn page(grid: Value, legend: Value) -> Node {
        serde_json::from_value(json!({"id": "page", "type": "Page", "children": [
            {"id": "guide", "type": "TimeGrid", "props": grid, "children": [
                {"id": "row-1", "type": "TimeRow", "children": [
                    {"id": "slot-1", "type": "TimeSlot", "props": {"start": 100}},
                ]},
            ]},
            {"id": "legend", "type": "KeyLegend", "props": legend},
        ]}))
        .expect("a page as the server draws it")
    }

    #[test]
    fn a_key_does_what_the_page_declares_and_nothing_else() {
        let page = page(
            json!({"keys": [
                {"key": "red", "label": "Record", "action": {"type": "command", "op": "m:record"}},
                {"key": "blue", "action": {"type": "navigate", "to": "/find?of={row}"}},
            ]}),
            json!({"keys": [{"key": "green", "action": {"type": "command", "op": "m:remind", "item": "own"}}]}),
        );
        let slot = named(&page, "row-1", 100);
        assert_eq!(slot, "slot-1");
        let red = declared(&page, "red", "row-1", &slot).expect("declared");
        assert_eq!((red.op.as_str(), red.item.as_str()), ("m:record", "slot-1"));
        assert_eq!(red.params.get("row"), Some(&json!("row-1")));
        assert_eq!(declared(&page, "blue", "row-1", &slot).expect("declared").to, "/find?of=row-1");
        assert_eq!(declared(&page, "green", "row-1", &slot).expect("the legend's").item, "own");
        assert!(declared(&page, "yellow", "row-1", &slot).is_none());
    }

    #[test]
    fn a_page_without_keys_binds_none() {
        let page = page(json!({}), json!({}));
        for key in ["red", "green", "yellow", "blue"] {
            assert!(declared(&page, key, "row-1", "slot-1").is_none(), "{key}");
        }
    }
}
