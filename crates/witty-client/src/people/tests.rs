use serde_json::json;
use witty_client_api::types::{Account, PictureShape, Role};

use super::limits::Day;
use super::*;

fn account(id: &str, role: &str) -> Account {
    serde_json::from_value(json!({
        "id": id, "name": id, "role": role, "hasPassword": true, "twoFactor": false, "showUsername": false, "createdAt": "2030-01-01T00:00:00Z",
    }))
    .unwrap()
}

/// An administrator's pages, with a child's open.
fn room() -> Room {
    let mut room = Room::new(true);
    room.me = Some(account("ada", "admin"));
    assert!(matches!(room.enter(Page::List), Some(Ask::List)));
    room.told(Ask::List, Told::People(vec![account("ada", "admin"), account("mia", "kids")]));
    assert!(matches!(room.press(Do::Person("mia".into())), Turn::Go(Page::One)));
    assert!(matches!(room.enter(Page::One), Some(Ask::Limits(id)) if id == "mia"));
    room
}

fn limits(json: serde_json::Value) -> Told {
    Told::Limits(Box::new(serde_json::from_value(json).unwrap()))
}

#[test]
fn limits_that_were_not_read_cannot_be_opened_changed_or_saved() {
    let mut room = room();
    for page in [Page::Sees, Page::Does, Page::Time] {
        assert!(matches!(room.press(Do::Open(page)), Turn::Say(_, true)));
    }
    assert!(matches!(room.press(Do::SaveLimits), Turn::Say(_, true)));
    room.refused(&Ask::Limits("mia".into()), "No answer.");
    assert!(matches!(room.press(Do::May(LimitFeature::Games, true)), Turn::Say(_, true)));
    assert!(matches!(room.press(Do::Age(None, None)), Turn::Say(_, true)));
    assert!(matches!(room.press(Do::SaveLimits), Turn::Say(_, true)));
}

#[test]
fn limits_of_somebody_else_never_land_on_the_open_page() {
    let mut room = room();
    room.told(Ask::Limits("tom".into()), limits(json!({})));
    assert!(matches!(room.press(Do::SaveLimits), Turn::Say(_, true)));
}

#[test]
fn what_a_newer_server_limits_is_not_saved_over() {
    let mut room = room();
    room.told(Ask::Limits("mia".into()), limits(json!({"off": ["timeTravel"]})));
    assert!(matches!(room.press(Do::May(LimitFeature::Games, false)), Turn::Say(_, true)));
    assert!(matches!(room.press(Do::SaveLimits), Turn::Say(_, true)));
}

#[test]
fn changed_limits_are_sent_whole() {
    let mut room = room();
    room.told(Ask::Limits("mia".into()), limits(json!({"ages": {"age": 7, "unrated": false}, "libraryIds": ["1"]})));
    assert!(matches!(room.press(Do::Allowance(Day::School, 60)), Turn::None));
    let Turn::Ask(Ask::SetLimits(id, sent)) = room.press(Do::SaveLimits) else { panic!("it is saved") };
    assert_eq!(id, "mia");
    let want = json!({
        "ages": {"age": 7, "unrated": false}, "libraryIds": ["1"], "time": {"schoolDayMinutes": 60},
    });
    assert_eq!(serde_json::to_value(sent).unwrap(), want);
}

#[test]
fn a_new_kids_profile_always_has_an_age_limit() {
    let mut room = room();
    room.enter(Page::New);
    room.store(Line::Name, " Leo ".into());
    let Turn::Ask(Ask::Create(new, limits, _)) = room.press(Do::Create) else { panic!("it is added") };
    assert_eq!((new.name.as_str(), new.role, new.password.is_none()), ("Leo", Role::Kids, true));
    let ages = limits.expect("a Kids profile has limits").ages.expect("and an age");
    assert_eq!((ages.age, ages.unrated), (KIDS_AGE, false));
}

#[test]
fn a_new_profile_can_have_a_shown_name_and_a_picture_from_the_start() {
    let mut room = room();
    room.enter(Page::New);
    room.store(Line::Name, "leo".into());
    room.store(Line::Shown, " Leo the Brave ".into());
    room.press(Do::Shape(PictureShape::Star));
    let Turn::Ask(Ask::Create(new, _, shown)) = room.press(Do::Create) else { panic!("it is added") };
    assert_eq!(shown.as_deref(), Some("Leo the Brave"));
    assert_eq!(new.picture.map(|picture| picture.shape), Some(PictureShape::Star));
}

#[test]
fn an_adult_needs_a_password() {
    let mut room = room();
    room.enter(Page::New);
    room.press(Do::Role(Role::Adult));
    room.store(Line::Name, "Sam".into());
    assert!(matches!(room.press(Do::Create), Turn::Say(_, true)));
    room.store(Line::Password, "correct horse".into());
    assert!(matches!(room.press(Do::Create), Turn::Say(_, true)), "it was typed once");
    room.store(Line::Again, "correct horse".into());
    let Turn::Ask(ask) = room.press(Do::Create) else { panic!("it is added") };
    assert!(!format!("{ask:?}").contains("horse"), "a password is never in what a log could hold");
    assert!(matches!(ask, Ask::Create(_, None, _)));
}

#[test]
fn ones_own_limits_and_an_administrators_are_not_asked_for() {
    let mut room = room();
    room.press(Do::Person("ada".into()));
    assert!(room.enter(Page::One).is_none());
}

#[test]
fn signing_out_the_others_leaves_this_device() {
    let mut room = room();
    room.enter(Page::Devices);
    let one = |id: &str, current: bool| -> Session {
        serde_json::from_value(json!({
            "id": id, "device": id, "accountId": "ada", "accountName": "ada", "expiresAt": "2031-01-01T00:00:00Z",
            "address": "", "place": "", "via": "", "streaming": false, "plainAway": false, "createdAt": "2030-01-01T00:00:00Z", "lastSeenAt": "2030-01-01T00:00:00Z",
            "current": current,
        }))
        .unwrap()
    };
    room.told(Ask::Sessions, Told::Sessions(vec![one("a", false), one("b", true), one("c", false)]));
    let Turn::Ask(Ask::SignOut(ids)) = room.press(Do::SignOutOthers) else { panic!("they are signed out") };
    assert_eq!(ids, ["a", "c"]);
}

#[test]
fn a_deleted_profile_is_gone_from_the_list() {
    let mut room = room();
    let Turn::Ask(ask) = room.press(Do::Delete) else { panic!("it is asked") };
    assert!(matches!(room.told(ask, Told::Done), Turn::Back(_)));
    assert_eq!(room.people.here().map(Vec::len), Some(1));
    assert_eq!(room.items(Page::One, true).len(), 1);
}

#[test]
fn a_parent_is_asked_for_a_code_when_their_account_wants_one_and_a_wrong_password_is_not_left_there() {
    let mut room = Room::new(false);
    room.me = Some(account("mia", "kids"));
    room.enter(Page::Parent);
    assert!(matches!(room.press(Do::Give), Turn::Say(_, true)), "nobody said yes");
    room.store(Line::Parent, "ada".into());
    room.store(Line::ParentPassword, "correct horse".into());
    let Turn::Ask(ask) = room.press(Do::Give) else { panic!("it is asked") };
    assert!(!format!("{ask:?}").contains("horse"));
    room.told(ask.clone(), Told::CodeNeeded);
    assert!(matches!(room.press(Do::Give), Turn::Say(_, true)), "the code is wanted now");
    room.refused(&ask, "That isn't the password.");
    assert_eq!(room.text(Line::ParentPassword), "");
    assert_eq!(room.text(Line::Parent), "ada");
}

#[test]
fn a_wrong_pin_does_not_let_a_profile_go_and_is_not_left_there() {
    let mut room = Room::new(false);
    room.me = Some(account("mia", "kids"));
    room.enter(Page::LeaveByPin);
    assert!(matches!(room.press(Do::LeaveByPin), Turn::Say(_, true)), "there is no PIN yet");
    room.store(Line::ParentPin, "2468".into());
    let Turn::Ask(ask) = room.press(Do::LeaveByPin) else { panic!("it is asked") };
    assert!(!format!("{ask:?}").contains("2468"));
    assert!(matches!(room.refused(&ask, "That isn't the PIN."), Turn::Say(_, true)));
    assert_eq!(room.text(Line::ParentPin), "");
    assert!(matches!(room.told(ask, Told::Done), Turn::Left));
}

#[test]
fn limits_that_could_not_be_read_take_away_what_was_allowed() {
    let mut room = Room::new(false);
    let mine = mine::Mine::read(br#"{"features":{"editProfile":true},"parentsPinSet":true}"#).unwrap();
    room.told(Ask::Mine, Told::Mine(mine));
    assert!(room.mine.may("editProfile"));
    assert!(matches!(room.refused(&Ask::Mine, "No answer."), Turn::None));
    assert!(!room.mine.may("editProfile"));
}

#[test]
fn a_history_is_deleted_only_once_that_is_meant_and_only_of_whose_page_is_open() {
    let mut room = room();
    assert!(matches!(room.enter(Page::History), Some(Ask::History(want)) if want.whose.as_deref() == Some("mia")));
    assert!(matches!(room.press(Do::HistoryClearGo), Turn::None));
    room.press(Do::HistoryClear(true));
    let Turn::Ask(Ask::ClearHistory(whose)) = room.press(Do::HistoryClearGo) else { panic!("it is asked") };
    assert_eq!(whose.as_deref(), Some("mia"));
}

#[test]
fn module_switches_that_could_not_be_read_are_never_saved() {
    let mut room = room();
    room.told(Ask::Limits("mia".into()), limits(json!({})));
    assert!(matches!(room.enter(Page::Does), Some(Ask::Switches(id)) if id == "mia"));
    room.refused(&Ask::Switches("mia".into()), "No answer.");
    assert!(matches!(room.press(Do::Module("a:one".into())), Turn::None));
    let Turn::Ask(ask @ Ask::SetLimits(..)) = room.press(Do::SaveLimits) else { panic!("the limits are saved") };
    assert!(matches!(room.told(ask, limits(json!({}))), Turn::Say(_, false)), "and no switches after them");
}

#[test]
fn module_switches_that_were_shown_are_saved_after_the_limits() {
    let mut room = room();
    room.told(Ask::Limits("mia".into()), limits(json!({})));
    room.enter(Page::Does);
    let answer = serde_json::from_value(json!({"modules": [{"module": "a", "name": "A", "enabled": true,
        "switches": [{"id": "a:one", "label": "One", "off": false, "new": true}]}], "gone": []}))
    .unwrap();
    room.told(Ask::Switches("mia".into()), Told::Switches(Box::new(answer)));
    room.items(Page::Does, true);
    let Turn::Ask(ask) = room.press(Do::SaveLimits) else { panic!("the limits are saved") };
    let Turn::Ask(Ask::SetSwitches(id, sent)) = room.told(ask, limits(json!({}))) else { panic!("then the switches") };
    assert_eq!((id.as_str(), sent), ("mia", vec![("a:one".to_owned(), false)]));
}

#[test]
fn a_child_whose_time_is_up_is_told_with_a_picture_and_two_words() {
    let mut room = Room::new(false);
    room.time_over(
        serde_json::from_value(json!({"allowed": false, "reason": "bedtime", "usedSeconds": 600, "extraSeconds": 0}))
            .unwrap(),
    );
    let items = room.items(Page::Over, true);
    assert!(matches!(items[0], crate::settings::Item::Big { words: "Good night", .. }));
    assert_eq!(items.len(), 2, "the picture and the buttons, and nothing else to read");
}

#[test]
fn a_child_asks_for_more_time_sees_it_was_asked_and_gets_none_by_it() {
    let mut room = Room::new(false);
    room.time_over(
        serde_json::from_value(json!({"allowed": false, "reason": "allowance", "usedSeconds": 600, "extraSeconds": 0}))
            .unwrap(),
    );
    room.items(Page::Over, true);
    let Turn::Ask(ask) = room.press(Do::AskMore) else { panic!("it is asked for") };
    assert!(matches!(ask, Ask::Request(30)));
    let asked = crate::people::mine::Asked { minutes: 30, given: None };
    assert!(matches!(room.told(ask, Told::Asked(asked)), Turn::Say(..)));
    let items = room.items(Page::Over, true);
    assert!(items.iter().any(|item| format!("{item:?}").contains("No answer yet")));
    assert!(!items.iter().any(|item| format!("{item:?}").contains("Ask for more time")));
    assert!(items.iter().any(|item| matches!(item, crate::settings::Item::Big { .. })), "the time is still over");
}

#[test]
fn an_age_says_which_ratings_it_lets_through() {
    let mut room = room();
    assert!(matches!(room.enter(Page::Sees), Some(Ask::Ratings)));
    let systems = serde_json::from_value(json!([
        {"id": "a", "name": "A", "kinds": ["film", "tv"], "ratings": [{"label": "U", "age": 0},
            {"label": "12A", "age": 12}, {"label": "18", "age": 18}]},
        {"id": "g", "name": "G", "kinds": ["game"], "ratings": [{"label": "PEGI 7", "age": 7}]},
    ]))
    .unwrap();
    room.told(Ask::Ratings, Told::Ratings(systems));
    assert!(room.enter(Page::Sees).is_none(), "they are asked for once");
}

fn asks_for_titles(room: &mut Room, may: bool) {
    let json = format!(r#"{{"features":{{}},"mayAskForTitles":{may}}}"#);
    let mine = crate::people::mine::Mine::read(json.as_bytes()).unwrap();
    room.told(Ask::Mine, Told::Mine(mine));
}

#[test]
fn a_child_not_allowed_to_ask_for_a_title_has_no_page_or_chip_for_it() {
    let mut room = Room::new(false);
    room.time_over(
        serde_json::from_value(json!({"allowed": false, "reason": "allowance", "usedSeconds": 600, "extraSeconds": 0}))
            .unwrap(),
    );
    asks_for_titles(&mut room, false);
    let over = format!("{:?}", room.items(Page::Over, true));
    assert!(!over.contains("Ask for a title"), "{over}");
    assert!(room.enter(Page::AskTitle).is_none(), "nothing is asked for");
    let page = format!("{:?}", room.items(Page::AskTitle, true));
    assert!(!page.contains("The title") && page.contains("can't be asked for"), "{page}");
    assert!(matches!(room.press(Do::SendTitle), Turn::Say(..)), "no request is sent");
}

#[test]
fn a_title_is_asked_only_with_words_and_its_answer_shows_as_its_state() {
    let mut room = Room::new(false);
    asks_for_titles(&mut room, true);
    assert!(matches!(room.enter(Page::AskTitle), Some(Ask::TitleRequests)));
    assert!(matches!(room.press(Do::SendTitle), Turn::Say(..)), "nothing typed is nothing asked");
    room.store(Line::Words, "   ".into());
    assert!(matches!(room.press(Do::SendTitle), Turn::Say(..)), "only spaces is nothing asked");
    room.store(Line::Words, " Heat ".into());
    let Turn::Ask(ask) = room.press(Do::SendTitle) else { panic!("it is asked") };
    assert!(matches!(&ask, Ask::RequestTitle(words, None) if words == "Heat"));
    let one: crate::people::titles::Request =
        serde_json::from_value(json!({"id": "7", "words": "Heat", "state": "yes", "once": true})).unwrap();
    assert!(matches!(room.told(ask, Told::TitleAsked(one)), Turn::Say(..)));
    let page = format!("{:?}", room.items(Page::AskTitle, true));
    assert!(page.contains("Heat: yes, for one viewing"), "{page}");
    assert!(room.text(Line::Words).is_empty(), "the words are cleared once asked");
}
