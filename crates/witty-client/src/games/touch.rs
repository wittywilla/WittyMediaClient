//! Playing with fingers: which control of the drawn pad each is on, and where the pad's parts are put.

use witty_game::{Pad, Pointer};
use witty_scene::Rect;

use super::keys::{self, DOWN, LEFT, RIGHT, UP};
use super::wire::{Control, Controls, Layout, Placement};

/// How far from its middle a finger still counts, in halves of the control's size.
const NEAR_DPAD: f32 = 1.35;
const NEAR_BUTTON: f32 = 1.18;
const NEAR_STICK: f32 = 1.1;
const DEAD_DPAD: f32 = 0.18;
const DEAD_STICK: f32 = 0.12;
/// How small and how large a control can be made, in parts of the shorter side.
pub const SIZES: (f32, f32) = (0.06, 0.6);

/// The person's layout over the console's own.
pub fn layout(controls: &Controls, portrait: bool) -> Layout {
    let of = |layouts: &super::wire::Layouts| {
        if portrait { layouts.portrait.clone() } else { layouts.landscape.clone() }.unwrap_or_default()
    };
    let mut all = of(&controls.defaults.touch);
    all.extend(of(&controls.saved.touch));
    all
}

/// Where a control is drawn: a wide one is lower than it is wide.
pub fn place(control: &Control, at: &Placement, area: Rect) -> Rect {
    let width = at.size * area.w.min(area.h);
    let height = match control.kind.as_str() {
        "meta" => width * 0.55,
        "shoulder" => width * 0.62,
        _ => width,
    };
    Rect::new(area.x + at.x * area.w - width / 2.0, area.y + at.y * area.h - height / 2.0, width, height)
}

fn shown<'a>(controls: &'a [Control], layout: &'a Layout) -> impl Iterator<Item = (&'a Control, &'a Placement)> {
    controls.iter().filter_map(|control| Some((control, layout.get(&control.key).filter(|at| !at.hidden)?)))
}

/// How far a finger is from a control's middle, in halves of its size.
fn from_middle(at: &Placement, area: Rect, (x, y): (f32, f32)) -> (f32, f32) {
    let half = (at.size * area.w.min(area.h) / 2.0).max(1.0);
    ((x - area.x - at.x * area.w) / half, (y - area.y - at.y * area.h) / half)
}

/// What a finger took hold of when it came down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    /// The stick, wherever the finger goes until it lifts.
    Stick,
    /// The buttons, whichever it is on.
    Buttons,
    /// The game's own touch screen.
    Screen,
}

/// What a finger that comes down here takes hold of. `None` is nothing of the game's.
pub fn grip(controls: &Controls, layout: &Layout, area: Rect, picture: Rect, at: (f32, f32)) -> Option<Grip> {
    for (control, placed) in shown(&controls.controls, layout) {
        let (dx, dy) = from_middle(placed, area, at);
        let far = dx.hypot(dy);
        if control.is_stick() && far <= NEAR_STICK {
            return Some(Grip::Stick);
        }
        if !control.is_stick() && far <= if control.kind == "dpad" { NEAR_DPAD } else { NEAR_BUTTON } {
            return Some(Grip::Buttons);
        }
    }
    let inside = picture.contains(at.0, at.1);
    (inside && (controls.pad.pointer || controls.pad.aim)).then_some(Grip::Screen)
}

/// The ways of a D-pad a finger means: its corners are two at once.
fn ways(dx: f32, dy: f32) -> u16 {
    if dx.hypot(dy) < DEAD_DPAD {
        return 0;
    }
    let (right, down, left, up) = (1 << RIGHT, 1 << DOWN, 1 << LEFT, 1 << UP);
    let eighth = (dy.atan2(dx) / std::f32::consts::FRAC_PI_4).round() as i32;
    [right, right | down, down, down | left, left, left | up, up, up | right][eighth.rem_euclid(8) as usize]
}

/// What the fingers press. Between two buttons that are close, one finger presses both, as on a real pad.
pub fn pad(controls: &Controls, layout: &Layout, area: Rect, fingers: &[(Grip, f32, f32)]) -> Pad {
    let mut out = Pad::default();
    for (grip, x, y) in fingers {
        for (control, placed) in shown(&controls.controls, layout) {
            let (dx, dy) = from_middle(placed, area, (*x, *y));
            match (grip, control.is_stick(), control.kind.as_str()) {
                (Grip::Stick, true, _) => {
                    let (x, y) = keys::round(dx, dy, DEAD_STICK);
                    out.sticks[0] = (x.clamp(-1.0, 1.0) * 32767.0) as i16;
                    out.sticks[1] = (y.clamp(-1.0, 1.0) * 32767.0) as i16;
                }
                (Grip::Buttons, false, "dpad") if dx.hypot(dy) <= NEAR_DPAD => out.buttons |= ways(dx, dy),
                (Grip::Buttons, false, kind) if kind != "dpad" && dx.hypot(dy) <= NEAR_BUTTON && control.id < 16 => {
                    out.buttons |= 1 << control.id;
                }
                _ => {}
            }
        }
    }
    for (at, id) in [12, 13].into_iter().enumerate() {
        out.triggers[at] = if out.buttons >> id & 1 == 1 { 255 } else { 0 };
    }
    out
}

/// A finger on the game's own touch screen, from the picture as it is seen, `turns` quarters with the clock from how the
/// game made it. Off the picture it stays at its edge.
pub fn pointer(picture: Rect, (x, y): (f32, f32), pressed: bool, turns: u8) -> Pointer {
    let part = |at: f32, from: f32, long: f32| {
        let share = if long > 0.0 { ((at - from) / long).clamp(0.0, 1.0) } else { 0.5 };
        share * 2.0 - 1.0
    };
    let (x, y) = (part(x, picture.x, picture.w), part(y, picture.y, picture.h));
    let (x, y) = match turns % 4 {
        1 => (y, -x),
        2 => (-x, -y),
        3 => (-y, x),
        _ => (x, y),
    };
    Pointer { pressed, x: (x * 32767.0) as i16, y: (y * 32767.0) as i16 }
}

/// A controller's touchpad standing in for the game's own touch screen: the whole pad is the whole screen, and a click
/// is a press. `x` and `y` are -1 to 1, down above zero.
pub fn touchpad(([x, y], pressed): ([f32; 2], bool)) -> Pointer {
    let whole = |at: f32| (at.clamp(-1.0, 1.0) * 32767.0) as i16;
    Pointer { pressed, x: whole(x), y: whole(y) }
}

/// Moves a control by points, and keeps its middle on the screen.
pub fn moved(at: &mut Placement, dx: f32, dy: f32, area: Rect) {
    at.x = (at.x + dx / area.w.max(1.0)).clamp(0.02, 0.98);
    at.y = (at.y + dy / area.h.max(1.0)).clamp(0.02, 0.98);
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 500.0 };
    const PICTURE: Rect = Rect { x: 300.0, y: 0.0, w: 400.0, h: 300.0 };

    fn made() -> (Controls, Layout) {
        let control =
            |key: &str, id, kind: &str| Control { key: key.into(), id, kind: kind.into(), ..Control::default() };
        let controls = Controls {
            controls: vec![
                control("dpad", 4, "dpad"),
                control("a", 8, "face"),
                control("b", 0, "face"),
                control("ls", 0, "stick"),
            ],
            ..Controls::default()
        };
        let at = |x, y, size| Placement { x, y, size, opacity: 1.0, hidden: false };
        let layout = [
            ("dpad".to_owned(), at(0.15, 0.7, 0.4)),
            ("a".to_owned(), at(0.9, 0.6, 0.2)),
            ("b".to_owned(), at(0.83, 0.74, 0.2)),
            ("ls".to_owned(), at(0.5, 0.8, 0.2)),
        ];
        (controls, layout.into())
    }

    #[test]
    fn a_finger_presses_what_it_is_on_and_two_presses_together_work() {
        let (controls, layout) = made();
        let press = |fingers: &[(f32, f32)]| {
            let fingers: Vec<_> = fingers.iter().map(|(x, y)| (Grip::Buttons, *x, *y)).collect();
            pad(&controls, &layout, AREA, &fingers).buttons
        };
        assert_eq!(press(&[(900.0, 300.0)]), 1 << 8);
        assert_eq!(press(&[(900.0, 300.0), (830.0, 370.0)]), 1 << 8 | 1);
        assert_eq!(press(&[(230.0, 350.0)]), 1 << RIGHT);
        assert_eq!(press(&[(210.0, 410.0)]), 1 << RIGHT | 1 << DOWN);
        assert_eq!(press(&[(150.0, 350.0)]), 0);
    }

    #[test]
    fn a_stick_is_held_wherever_the_finger_goes() {
        let (controls, layout) = made();
        assert_eq!(grip(&controls, &layout, AREA, PICTURE, (500.0, 400.0)), Some(Grip::Stick));
        let far = pad(&controls, &layout, AREA, &[(Grip::Stick, 900.0, 400.0)]);
        assert_eq!((far.sticks[0], far.sticks[1], far.buttons), (32767, 0, 0));
    }

    #[test]
    fn a_finger_on_the_picture_is_the_games_only_when_it_has_a_touch_screen() {
        let (mut controls, layout) = made();
        assert_eq!(grip(&controls, &layout, AREA, PICTURE, (400.0, 100.0)), None);
        controls.pad.pointer = true;
        assert_eq!(grip(&controls, &layout, AREA, PICTURE, (400.0, 100.0)), Some(Grip::Screen));
        assert_eq!(pointer(PICTURE, (300.0, 900.0), true, 0), Pointer { pressed: true, x: -32767, y: 32767 });
        // Turned with the clock, the seen top right is the game's own top left.
        assert_eq!(pointer(PICTURE, (700.0, 0.0), true, 1), Pointer { pressed: true, x: -32767, y: -32767 });
    }

    #[test]
    fn a_touchpad_is_the_whole_of_the_games_screen() {
        assert_eq!(touchpad(([-1.0, 1.0], true)), Pointer { pressed: true, x: -32767, y: 32767 });
        assert_eq!(touchpad(([0.0, 2.0], false)), Pointer { pressed: false, x: 0, y: 32767 });
    }
}
