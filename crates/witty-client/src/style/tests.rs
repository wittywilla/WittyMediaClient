use serde_json::json;

use super::*;
use crate::settings::Item;

fn room(admin: bool) -> Room {
    let mut room = Room::new(admin);
    room.around(Around { form: FormFactor::Desktop, look: "one", menu: None });
    room
}

fn there() -> Box<Appearance> {
    let dark = themes::built_in_ids().filter_map(themes::built_in).find(|one| one.file.scheme == Scheme::Dark).unwrap();
    let list = serde_json::from_value(json!({
        "looks": [
            {"id": "one", "name": "One", "tagline": "", "icon": "", "allowed": true, "theme": "dusk"},
            {"id": "two", "name": "Two", "tagline": "", "icon": "", "allowed": true, "theme": "dusk"},
        ],
        "chosen": [],
    }));
    let theme = serde_json::from_value(json!({
        "id": "dusk", "name": "Dusk", "scheme": "dark", "builtin": true, "own": false, "size": 0,
        "design": {"colors": dark.colours},
    }));
    Box::new(Appearance { list: list.unwrap(), themes: vec![theme.unwrap()] })
}

#[test]
fn a_colour_that_cannot_be_read_is_not_saved_and_said_in_words() {
    let mut room = room(false);
    assert!(matches!(room.enter(Page::Colours), Some(Ask::Colours(PersonalFor::Me))));
    room.told(Ask::Colours(PersonalFor::Me), Told::Colours(Palette::new(), there()));
    let page = room.worn()["bg"].clone();
    room.press(Page::Colours, Do::Pick("fg".into()));
    room.press(Page::Colours, Do::Colour(page));
    let Turn::Say(words, true) = room.press(Page::Colours, Do::Save) else { panic!("it is refused") };
    assert!(words.contains("Words") && words.contains("Page"), "{words}");
    room.press(Page::Colours, Do::Undo);
    assert!(room.unreadable().is_empty());
}

#[test]
fn what_was_not_read_is_never_saved_over() {
    let mut room = room(true);
    for page in [Page::Colours, Page::Regions, Page::Menu, Page::Policy] {
        room.enter(page);
        assert!(matches!(room.press(page, Do::Save), Turn::Say(_, true)), "{page:?}");
    }
}

#[test]
fn requiring_something_keeps_the_rest_of_the_policy_and_taking_it_back_leaves_nothing() {
    let mut room = room(true);
    room.enter(Page::Policy);
    let policy = json!({"default": {"tv": "two"}, "required": {"kids": {"theme": "dusk"}}});
    let policy = Box::new(serde_json::from_value(policy).unwrap());
    room.told(Ask::Policy, Told::Policy(policy, there(), Vec::new()));
    room.press(Page::Policy, Do::Of(Of::Profile("7".into())));
    room.press(Page::Policy, Do::RequireLook(Some("two".into())));
    assert_eq!(room.required("experience"), Some("two"));
    let Turn::Ask(Ask::SavePolicy(sent)) = room.press(Page::Policy, Do::Save) else { panic!("it is saved") };
    let want = json!({"kids": {"theme": "dusk"}, "profiles": {"7": {"experience": "two"}}});
    assert_eq!(serde_json::to_value(&sent.required).unwrap(), want);
    assert_eq!(serde_json::to_value(&sent.default).unwrap(), json!({"tv": "two"}));
    room.press(Page::Policy, Do::RequireLook(None));
    let policy = room.policy.as_ref().unwrap();
    assert_eq!(serde_json::to_value(&policy.now.required).unwrap(), json!({"kids": {"theme": "dusk"}}));
}

#[test]
fn at_least_one_layout_is_left_to_choose() {
    let mut room = room(true);
    room.enter(Page::Policy);
    room.told(Ask::Policy, Told::Policy(Box::default(), there(), Vec::new()));
    room.press(Page::Policy, Do::MayLook("one".into(), false));
    assert_eq!(room.policy.as_ref().unwrap().now.allowed, Some(vec!["two".to_owned()]));
    assert!(matches!(room.press(Page::Policy, Do::MayLook("two".into(), false)), Turn::Say(_, true)));
    room.press(Page::Policy, Do::MayLook("one".into(), true));
    assert_eq!(room.policy.as_ref().unwrap().now.allowed, None, "a look that comes later is allowed too");
}

#[test]
fn a_theme_needs_a_name_and_colours_that_can_be_read() {
    let mut room = room(false);
    room.enter(Page::Maker);
    assert!(matches!(room.press(Page::Maker, Do::Make), Turn::Say(_, true)));
    room.store(Line::ThemeName, "Night".into());
    let back = room.making.seeds.bg.clone();
    room.press(Page::Maker, Do::Pick("fg".into()));
    room.press(Page::Maker, Do::Colour(back));
    assert!(matches!(room.press(Page::Maker, Do::Make), Turn::Say(_, true)));
}

#[test]
fn a_layout_that_is_not_one_is_not_put_in() {
    let mut room = room(false);
    room.enter(Page::Regions);
    let regions = json!({"look": "one", "regions": [], "placements": {}, "own": {}, "editable": true});
    room.told(Ask::Regions(FormFactor::Desktop), Told::Regions(serde_json::from_value(regions).unwrap()));
    for wrong in ["hello", r#"{"nav": {"position": "nowhere"}}"#] {
        room.store(Line::Layout, wrong.into());
        assert!(matches!(room.press(Page::Regions, Do::PasteLayout), Turn::Say(_, true)), "{wrong}");
    }
    room.store(Line::Layout, r#"{"nav": {"position": "top"}}"#.into());
    assert!(matches!(room.press(Page::Regions, Do::PasteLayout), Turn::Say(_, false)));
    assert_eq!(room.placed.as_ref().unwrap().now["nav"].position, "top");
}

#[test]
fn a_part_is_taken_up_and_put_somewhere_else_on_the_drawing() {
    let mut room = room(true);
    room.enter(Page::Regions);
    let regions: Regions = serde_json::from_value(serde_json::json!({
        "look": "witty",
        "editable": true,
        "regions": [{"id": "nav", "label": "Menu", "positions": ["start", "top"], "locked": true}],
        "placements": {"nav": {"position": "start"}},
    }))
    .unwrap();
    room.told(Ask::Regions(FormFactor::Desktop), Told::Regions(Box::new(regions)));
    let chips = |room: &Room| -> Vec<(String, String)> {
        let slots = room.items(Page::Regions, true).into_iter().find_map(|item| match item {
            Item::Map(slots) => Some(slots),
            _ => None,
        });
        let slots = slots.expect("a drawing of the window");
        slots.iter().flat_map(|slot| slot.chips.iter().map(|chip| (slot.at.clone(), chip.words.clone()))).collect()
    };
    let one = |at: &str, words: &str| (at.to_owned(), words.to_owned());
    assert_eq!(chips(&room), [one("start", "Menu")]);
    room.press(Page::Regions, Do::PickUp("nav".into()));
    assert_eq!(chips(&room), [one("start", "Menu"), one("top", "Put it here")]);
    room.press(Page::Regions, Do::Drop("top".into()));
    assert_eq!(chips(&room), [one("top", "Menu")]);
}
