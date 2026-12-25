//! The Wittycade: a table arcade cabinet in plum with a sunflower side stripe, a ball-topped stick, three fat buttons, and
//! a lit header that takes a game's marquee from above.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Affine3A, Quat, Vec2, Vec3};

use super::kit::{self, *};
use super::{About, Button, CONSOLE_X as X, Control, Dock, Door, Medium, POWER, TOP};
use crate::sets::Skin;
use crate::sets::form::{Form, Lay, at, towards};
use crate::sets::skin::Canvas;

/// The marquee's middle when it is in: behind the header's glass.
const HEADER: Vec3 = Vec3::new(X, TOP + 0.365, 0.040);

const DOCKS: &[Dock] = &[Dock {
    medium: Medium::Marquee,
    at: HEADER,
    turn: Quat::IDENTITY,
    approach: Vec3::new(0.0, 0.095, 0.0),
    door: false,
}];

const BUTTONS: &[Button] = &[Button {
    control: Control::Power,
    at: Vec3::new(X, TOP + 0.055, 0.135),
    radius: 0.024,
    travel: Vec3::new(0.0, 0.0, -0.004),
}];

pub(super) fn about() -> About {
    About {
        name: "Wittycade",
        docks: DOCKS,
        door: Door::None,
        buttons: BUTTONS,
        lamp_hides: Vec3::new(0.0, 0.0, -0.01),
    }
}

pub(super) fn made() -> (Vec<Skin>, Vec<Canvas>, fn(&mut Form)) {
    let plum = Vec3::new(0.12, 0.012, 0.085);
    let sun = Vec3::new(0.90, 0.55, 0.02);
    let night = Vec3::new(0.008, 0.01, 0.03);
    let pale = Vec3::new(0.70, 0.72, 0.75);
    let colours = Colours {
        body: plum.to_array(),
        second: sun.to_array(),
        accent: [0.02, 0.30, 0.40],
        extra: [0.65, 0.02, 0.02],
        lamp: [1.0, 0.75, 0.30],
        gloss: 0.6,
        table: [0.075, 0.06, 0.07],
    };
    let plates = [("WITTYCADE", plum, sun), ("WAITING FOR A HERO", night, pale), ("COINS NOT REQUIRED", plum, pale)];
    (kit::skins(&colours), kit::canvases(&plates, WALNUT), build)
}

/// The side's outline, as (towards the front, up).
const SIDE_LINE: [(f32, f32); 8] = [
    (-0.100, 0.0),
    (0.110, 0.0),
    (0.128, 0.110),
    (0.062, 0.140),
    (0.022, 0.300),
    (0.062, 0.318),
    (0.062, 0.412),
    (-0.100, 0.412),
];

/// A plate of the side's outline, `deep` thick, about `x`.
fn side(form: &mut Form, x: f32, deep: f32, skin: u8, grow: f32) {
    let outline: Vec<Vec2> = SIDE_LINE.iter().map(|&(z, y)| Vec2::new(-z, y)).rev().collect();
    let outline = kit::inset(&outline, grow);
    form.skin(skin, Lay::Grain(0));
    form.at(at(x, TOP + 0.004, 0.0) * Affine3A::from_rotation_y(FRAC_PI_2), |form| {
        extrude(form, &outline, deep, 0.0022);
    });
}

fn build(form: &mut Form) {
    table(form, TABLE, CHROME);
    cord(form, 0.04, -0.095);
    let half = 0.125;
    for x in [-half, half] {
        side(form, X + x, 0.012, BODY, 0.0);
        // The stripe on its outer face.
        form.skin(SECOND, Lay::Around);
        let face = X + x + 0.0064 * x.signum();
        for (rise, thick) in [(0.0, 0.0065), (0.022, 0.0030)] {
            let line = [
                Vec3::new(face, TOP + 0.030 + rise, -0.085),
                Vec3::new(face, TOP + 0.030 + rise, 0.000),
                Vec3::new(face, TOP + 0.190 + rise, -0.050),
                Vec3::new(face, TOP + 0.385 + rise * 0.6, -0.050),
            ];
            form.bar(&line, thick * 0.5, 8);
        }
    }
    let wide = 2.0 * half - 0.010;
    // Back, lower front, control deck, header's floor and top.
    form.skin(BODY, Lay::Grain(0));
    block(form, Vec3::new(X, TOP + 0.206, -0.092), Vec3::new(wide, 0.404, 0.012), 0.002, 0.002);
    block(form, Vec3::new(X, TOP + 0.058, 0.108), Vec3::new(wide, 0.100, 0.014), 0.002, 0.002);
    block(form, Vec3::new(X, TOP + 0.303, 0.000), Vec3::new(wide, 0.012, 0.110), 0.002, 0.002);
    // The deck slopes down to the front.
    let deck = towards(Vec3::new(X, TOP + 0.130, 0.090), Vec3::new(0.0, 0.91, 0.41));
    form.at(deck, |form| {
        form.skin(ACCENT, Lay::Grain(0));
        form.slab(Vec3::new(wide, 0.080, 0.010), 0.002, 0.002);
        // The stick.
        form.at(at(-0.062, 0.0, 0.005), |form| {
            form.skin(DARK, Lay::Around);
            form.turned(&[(0.022, 0.0), (0.018, 0.004), (0.006, 0.006)], 32);
            form.skin(CHROME, Lay::Around);
            form.turned(&[(0.0045, 0.004), (0.0045, 0.038)], 16);
            form.skin(EXTRA, Lay::Around);
            let ball: Vec<(f32, f32)> = (0..=12)
                .map(|k| (k as f32 / 12.0 * PI).sin_cos())
                .map(|(s, c)| (0.0135 * s, 0.047 - 0.0135 * c))
                .collect();
            form.turned(&ball, 32);
        });
        for (x, y, skin) in [(0.020, -0.008, SECOND), (0.052, 0.008, EXTRA), (0.086, 0.010, SECOND)] {
            form.at(at(x, y, 0.005), |form| {
                form.skin(CHROME, Lay::Around);
                form.turned(&[(0.0145, 0.0), (0.0135, 0.003), (0.0115, 0.0025)], 32);
                form.skin(skin, Lay::Around);
                button(form, 0.0108, 0.0065);
            });
        }
    });
    // The dark glass leaning back over the deck: the game is on the television.
    let glass = towards(Vec3::new(X, TOP + 0.222, 0.036), Vec3::new(0.0, 0.245, 0.97));
    form.at(glass, |form| {
        form.skin(DARK, Lay::Grain(0));
        form.slab(Vec3::new(wide, 0.162, 0.008), 0.001, 0.001);
        form.skin(SMOKE, Lay::Grain(0));
        form.at(at(0.0, 0.0, 0.0052), |form| form.slab(Vec3::new(0.190, 0.130, 0.002), 0.014, 0.0008));
        sticker_on(form, at(0.0, 0.0, 0.0045), 1, 0.180);
    });
    // The header: a frame at the front, open above, so that the marquee drops in.
    for x in [-0.110, 0.110] {
        form.skin(BODY, Lay::Grain(0));
        block(form, Vec3::new(X + x, TOP + 0.362, 0.050), Vec3::new(0.020, 0.108, 0.022), 0.004, 0.002);
    }
    form.skin(CHROME, Lay::Grain(0));
    for y in [0.322, 0.404] {
        form.at(at(X, TOP + y, 0.0580), |form| form.slab(Vec3::new(wide, 0.006, 0.006), 0.002, 0.001));
    }
    form.skin(BODY, Lay::Grain(0));
    block(form, Vec3::new(X, TOP + 0.412, -0.040), Vec3::new(wide, 0.012, 0.118), 0.002, 0.002);
    // The lit wall behind the marquee.
    form.skin(LAMP, Lay::Grain(0));
    form.at(at(X, HEADER.y, 0.020), |form| form.slab(Vec3::new(0.200, 0.070, 0.004), 0.002, 0.001));
    form.part(super::LIT, |form| {
        form.skin(GLOW, Lay::Grain(0));
        form.at(at(X, HEADER.y, 0.0228), |form| form.slab(Vec3::new(0.196, 0.066, 0.001), 0.001, 0.0003));
    });
    // The start button on the front, the coin plate and the name.
    form.skin(METAL, Lay::Grain(0));
    form.at(at(X, TOP + 0.056, 0.1165), |form| form.slab(Vec3::new(0.070, 0.066, 0.004), 0.008, 0.0015));
    for (x, y) in [(-0.027, 0.025), (0.027, 0.025), (-0.027, -0.025), (0.027, -0.025)] {
        screw(form, X + x, TOP + 0.056 + y, 0.1186, 0.0035);
    }
    form.part(POWER, |form| {
        form.skin(SECOND, Lay::Around);
        form.at(at(X, TOP + 0.056, 0.118), |form| button(form, 0.016, 0.012));
    });
    plate(form, 2, at(X, TOP + 0.014, 0.1156), 0.120);
    plate(form, 0, at(X, TOP + 0.303, 0.0556), 0.090);
}

fn sticker_on(form: &mut Form, place: Affine3A, row: u8, long: f32) {
    plate(form, row, place * at(0.0, 0.0, 0.0022), long);
}
