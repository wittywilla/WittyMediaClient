//! The TV module's places in the app, and the page each shows. The server has no call yet that tells an app which routes
//! its modules have, so they are kept here, in the module's own words, beside [`crate::router`]'s table.

use crate::router::Row;

pub const ROUTES: &[Row] = &[
    ("/tv", "wittytv", &[("query", "?at"), ("item", "?find")]),
    ("/tv/recordings", "wittytv-recordings", &[]),
    ("/tv/reminders", "wittytv-reminders", &[]),
    ("/tv/sets", "wittytv-sets", &[]),
    ("/tv/sets/{item}", "wittytv-set", &[("item", "{item}"), ("name", "?q")]),
    ("/tv/channel-sets/{item}", "wittytv-channel-sets", &[("item", "{item}")]),
    ("/tv/record/{item}", "wittytv-record", &[("item", "{item}")]),
    ("/tv/rules/{item}", "wittytv-rule", &[("item", "{item}")]),
    ("/tv/programme/{item}", "wittytv-programme", &[("item", "{item}")]),
    ("/tv/menu/{item}", "wittytv-guide-menu", &[("item", "{item}")]),
    ("/tv/channel/{key}", "wittytv-station", &[("item", "{key}"), ("name", "?day")]),
    ("/tv/days", "wittytv-guide-days", &[]),
    ("/tv/show", "wittytv-guide-channels", &[]),
    ("/tv/search", "wittytv-search", &[("item", "?q")]),
    ("/tv/look", "wittytv-look", &[]),
    ("/tv/settings", "wittytv-tvsettings", &[]),
    ("/tv/channels", "wittytv-channels", &[]),
    ("/tv/channels/{item}", "wittytv-channel", &[("item", "{item}")]),
    ("/tv/channels/{item}/breaks", "wittytv-channel-breaks", &[("item", "{item}")]),
    ("/tv/channels/{item}/rules", "wittytv-channel-rules", &[("item", "{item}")]),
    ("/tv/channels/{item}/look", "wittytv-channel-look", &[("item", "{item}")]),
    ("/tv/channels/{item}/next", "wittytv-channel-next", &[("item", "{item}")]),
    ("/tv/channels/{item}/timetable", "wittytv-channel-timetable", &[("item", "{item}")]),
    ("/tv/channels/{item}/timetable/{name}", "wittytv-channel-block", &[("item", "{item}"), ("name", "{name}")]),
    ("/tv/channels/{item}/discs", "wittytv-channel-discs", &[("item", "{item}")]),
    ("/tv/disc-scenes/{item}", "wittytv-disc-scenes", &[("item", "{item}"), ("name", "?title")]),
    ("/tv/bumpers", "wittytv-bumpers", &[]),
    ("/tv/break-rules/{item}", "wittytv-bumper-rule", &[("item", "{item}")]),
    ("/tv/pick/{item}", "wittytv-pick", &[("item", "{item}"), ("name", "?q"), ("of", "?chosen")]),
    ("/tv/clone", "wittytv-clone", &[("name", "?q")]),
    ("/tv/clone/review", "wittytv-clone-review", &[("name", "?show")]),
];
