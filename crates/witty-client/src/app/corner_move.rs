//! Moving the small player: by the grip at its corner, or with the arrows while its Move button is on.

use witty_scene::{Access, Role};
use witty_screens::FrameCorner;

use super::*;

const GRIP: &str = "corner/grip";
/// How large the grip is, in points: enough for a finger.
const SIDE: f32 = 32.0;

impl Client {
    /// The corner as the frame is to show it: where it was put stays where it was put.
    pub(super) fn corner_want(&self) -> Option<FrameCorner> {
        let mut want = self.corner.as_ref().map(CornerView::corner)?;
        match self.chrome.as_ref().and_then(Chrome::corner).filter(|have| have.to == want.to) {
            Some(have) => (want.place, want.moving) = (have.place, have.moving),
            None => want.place = self.corner_place,
        }
        Some(want)
    }

    fn corner_moving(&self) -> bool {
        self.chrome.as_ref().and_then(Chrome::corner).is_some_and(|corner| corner.moving)
    }

    /// The grip, over the page beside the view's corner: the view itself is drawn over anything inside it.
    pub(super) fn corner_grip(scene: &mut Scene, view: Rect, theme: &Theme) {
        let at = Rect::new(view.x, (view.y - SIDE).max(0.0), SIDE, SIDE);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: 6.0, border: None };
        let grip = scene.push(GRIP, at, None, paint);
        grip.action = Some(Action::App(GRIP));
        // It is only dragged. A screen reader and the keys have the Move button, which does the same.
        let mut access = Access::new(Role::Button, "Move the small player");
        access.hidden = true;
        grip.access = Some(access);
        let mark = Rect::new(at.x + 6.0, at.y + 6.0, SIDE - 12.0, SIDE - 12.0);
        scene.push(
            "",
            mark,
            None,
            Paint::Icon {
                name: "outline:M12 2l4 4h-3v5h5V8l4 4-4 4v-3h-5v5h3l-4 4-4-4h3v-5H6v3l-4-4 4-4v3h5V6H8z".into(),
                color: theme.text,
            },
        );
    }

    pub(super) fn corner_grabs(id: NodeId) -> bool {
        id == NodeId::of(GRIP)
    }

    pub(super) fn corner_held(&mut self, id: NodeId, x: f32, y: f32, done: bool, ask: &mut Ask) -> bool {
        if !Self::corner_grabs(id) {
            return false;
        }
        if let Some((from_x, from_y)) = self.corner_from.replace((x, y))
            && self.chrome.as_mut().is_some_and(|chrome| chrome.drag_corner(x - from_x, y - from_y))
        {
            ask.refresh();
        }
        if done {
            self.corner_from = None;
            self.corner_placed();
        }
        true
    }

    /// Keeps where it was put for the next thing that plays there.
    fn corner_placed(&mut self) {
        self.corner_place = self.chrome.as_ref().and_then(Chrome::corner).and_then(|corner| corner.place);
    }

    /// Whether the arrows move the corner now, and so move no focus.
    pub(super) fn corner_keeps(&self) -> bool {
        self.corner_moving()
    }

    pub(super) fn corner_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        if !self.corner_moving() {
            return false;
        }
        let Some(chrome) = &mut self.chrome else { return false };
        let used = match event {
            Event::Back => chrome.settle_corner(),
            Event::Left => chrome.nudge_corner(Direction::Left),
            Event::Right => chrome.nudge_corner(Direction::Right),
            Event::Up => chrome.nudge_corner(Direction::Up),
            Event::Down => chrome.nudge_corner(Direction::Down),
            _ => false,
        };
        if used {
            self.corner_placed();
            ask.refresh();
        }
        used
    }
}
