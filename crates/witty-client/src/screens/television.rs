//! What a television shows in place of a page it doesn't offer: where to open it instead.

use witty_scene::{Access, NodeId, Paint, Rect, Role, Scene, TextMeasure, TextStyle, Theme};
use witty_shell::Viewport;

use super::reaching::{buttons, form, heading, paragraph};

/// Leaves TV mode, on a computer that is in it.
pub const LEAVE: &str = "tv/leave";
/// Goes back to the page before.
pub const BACK: &str = "tv/back";
/// The code's side, in points of a television 1080 high.
const CODE: f32 = 300.0;

pub struct Card<'a> {
    pub title: &'a str,
    /// The page's address on the server.
    pub address: &'a str,
    /// This is a computer in TV mode, which can leave it.
    pub computer: bool,
    /// Where to change it instead.
    pub note: &'a str,
}

pub fn card(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, card: &Card<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "OnAComputer", 28.0);
    let size = form.size;
    heading(&mut form, theme, card.title);
    if card.computer {
        paragraph(&mut form, theme, "body", card.note);
        buttons(&mut form, theme, &[(LEAVE, "Leave TV mode", true, true), (BACK, "Back", false, true)]);
        form.scene.default_focus = Some(NodeId::of(LEAVE));
        return form.scene;
    }
    paragraph(&mut form, theme, "body", card.note);
    let side = CODE.min(form.width);
    let rect = Rect::new(form.x + (form.width - side) / 2.0, form.y, side, side);
    let node = form.scene.push("page-code", rect, None, Paint::Code { text: card.address.to_owned() });
    node.access = Some(Access::new(Role::Image, format!("A QR code with this page's address, {}", card.address)));
    form.y += side + size * 0.8;
    let style = TextStyle::new(size, theme.text).centered().lines(2);
    form.line("address", card.address, style, Role::Text);
    form.y += size * 0.6;
    paragraph(&mut form, theme, "applies", "What you change there applies on this TV too.");
    buttons(&mut form, theme, &[(BACK, "Back", true, true)]);
    form.scene.default_focus = Some(NodeId::of(BACK));
    form.scene
}
