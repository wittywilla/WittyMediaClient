//! The little shapes of the settings' rows, by the names the settings menu gives them. The catalogue's own where it has
//! one; the rest are outlines on the same grid of 24.

/// What `Paint::Icon` takes for a shape of the menu's.
pub fn named(name: &str) -> String {
    let shared = match name {
        "Person" => "user",
        "Users" => "users",
        "Devices" => "devices",
        "Tv" => "tv",
        "Sparkles" => "sparkles",
        "Stack" => "collection",
        "Gamepad" => "game",
        "Plug" => "plug",
        "Download" => "download",
        "Globe" => "globe",
        "Play" => "play",
        "Library" => "library",
        "Image" => "photo",
        "Channels" => "live",
        "Info" => "info",
        "Book" => "book",
        "Settings" => "settings",
        _ => "",
    };
    if !shared.is_empty() {
        return shared.to_owned();
    }
    let outline = match name {
        "Key" => {
            "M2 12a5 5 0 1 1 10 0a5 5 0 1 1-10 0zM5 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0zM11 11h11v5h-3v-3h-2v3h-3v-3h-3z"
        }
        "Shield" => "M12 2l8 3v6c0 5-3.4 9-8 11c-4.6-2-8-6-8-11V5z",
        "Link" => {
            "M7 7h4v2H7a3 3 0 0 0 0 6h4v2H7A5 5 0 0 1 7 7zM13 7h4a5 5 0 0 1 0 10h-4v-2h4a3 3 0 0 0 0-6h-4zM8 11h8v2H8z"
        }
        "Tune" => "M3 5h18v2H3zM3 11h18v2H3zM3 17h18v2H3zM7 3h3v6H7zM14 9h3v6h-3zM8 15h3v6H8z",
        "Activity" => "M2 11h4l3-8l5 14l3-6h5v2h-3.8L14 21.5L9 8.5L7.4 13H2z",
        "Bell" => "M12 2a6 6 0 0 1 6 6v6l2 3v1H4v-1l2-3V8a6 6 0 0 1 6-6zM9.5 19h5a2.5 2.5 0 0 1-5 0z",
        "Remote" => {
            "M3 4h18a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1h-7v-2h6V6H4v3H2V5a1 1 0 0 1 1-1zM2 17a3 3 0 0 1 3 3H2zM2 11a9 9 0 0 1 \
             9 9H9a7 7 0 0 0-7-7z"
        }
        "Sidebar" => "M3 4h18v16H3zM10 6v12h9V6z",
        "Edit" => "M4 16L15 5l4 4L8 20H4zM16 4l2-2l4 4l-2 2z",
        "Palette" => {
            "M12 2a10 10 0 1 0 0 20a2.5 2.5 0 0 0 2-4c-.8-1.2 0-3 2-3h2a4 4 0 0 0 4-4c0-5-4.5-9-10-9zM5.5 11a1.5 1.5 0 1 \
             1 3 0a1.5 1.5 0 1 1-3 0zM8.5 6.8a1.5 1.5 0 1 1 3 0a1.5 1.5 0 1 1-3 0zM13.5 7.2a1.5 1.5 0 1 1 3 0a1.5 1.5 0 1 1-3 0z"
        }
        "Calendar" => "M4 5h16v16H4zM6 10v9h12v-9zM7 2h2v4H7zM15 2h2v4h-2z",
        "Star" => "M12 2l3 7h7l-5.5 4.5l2 7.5l-6.5-4.5L5.5 21l2-7.5L2 9h7z",
        "Lock" => "M7 10V7a5 5 0 0 1 10 0v3h2v11H5V10zM9 10h6V7a3 3 0 0 0-6 0z",
        "Folder" => "M2 5h7l2 3h11v11H2z",
        "Audio" => "M9 4l11-2v14a3 3 0 1 1-2-2.8V7l-7 1.3V18a3 3 0 1 1-2-2.8z",
        "Skip" => "M4 5l9 7l-9 7zM14 5h3v14h-3z",
        "Keyboard" => "M2 6h20v12H2zM5 9v2h2V9zM9 9v2h2V9zM13 9v2h2V9zM17 9v2h2V9zM7 14v2h10v-2z",
        "Server" => "M3 4h18v7H3zM6 6.5v2h2v-2zM3 13h18v7H3zM6 15.5v2h2v-2z",
        "Wand" => "M3 19L14 8l2 2L5 21zM17 2l1 3l3 1l-3 1l-1 3l-1-3l-3-1l3-1z",
        "Bolt" => "M13 2L4 14h6l-1 8l9-12h-6z",
        "Refresh" => "M12 4a8 8 0 1 0 8 8h-2.5a5.5 5.5 0 1 1-5.5-5.5V10l6-4.7L12 .8z",
        "Network" => "M9 2h6v5h-2v4h6v4h2v5h-6v-5h2v-2H7v2h2v5H3v-5h2v-4h6V7H9z",
        "Drive" => "M5 5h14l3 8v6H2v-6zM16 15v2h3v-2z",
        "Brush" => "M20 2l2 2l-9 11l-3-3zM9 13l3 3c0 4-4 6-9 5c2-1 2-3 2-4a4 4 0 0 1 4-4z",
        "Wrench" => "M21 6a6 6 0 0 1-8 7l-8 8l-3-3l8-8a6 6 0 0 1 7-8l-3 3l1 3l3 1z",
        "Help" => {
            "M12 2a10 10 0 1 1 0 20a10 10 0 1 1 0-20zM11 16v2h2v-2zM8 9h2a2 2 0 0 1 4 0c0 2-3 2-3 5h2c0-2 3-2 3-5a4 4 0 0 \
             0-8 0z"
        }
        // A page of words, for a log and for anything the menu names that this app doesn't know.
        _ => "M5 2h9l5 5v15H5zM8 11v2h8v-2zM8 15v2h8v-2z",
    };
    format!("outline:{outline}")
}
