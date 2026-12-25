//! The Wittron Stepper, 1987: two black steps with a band of teal and yellow, a smoked dust flap over the slot, and a red
//! slide for the power. It takes the wide cartridges and the notched ones.

use glam::{Quat, Vec3};

use super::kit::{self, *};
use super::{About, Button, CONSOLE_X as X, Control, DOOR, Dock, Door, Medium, POWER, TOP};
use crate::sets::Skin;
use crate::sets::form::{Form, Lay, at};
use crate::sets::skin::Canvas;

/// The upper step's top.
const DECK: f32 = TOP + 0.086;

const fn dock(medium: Medium, high: f32) -> Dock {
    Dock {
        medium,
        at: Vec3::new(X, DECK + high / 2.0 - 0.030, -0.030),
        turn: Quat::IDENTITY,
        approach: Vec3::new(0.0, 0.085, 0.0),
        door: false,
    }
}

const DOCKS: &[Dock] = &[dock(Medium::CartridgeWide, 0.086), dock(Medium::CartridgeNotched, 0.092)];

const BUTTONS: &[Button] = &[Button {
    control: Control::Power,
    at: Vec3::new(X - 0.110, TOP + 0.064, 0.085),
    radius: 0.028,
    travel: Vec3::new(0.026, 0.0, 0.0),
}];

/// The flap's hinge, along its back edge.
const HINGE: Vec3 = Vec3::new(X, DECK + 0.004, -0.050);

pub(super) fn about() -> About {
    About {
        name: "Wittron Stepper",
        docks: DOCKS,
        door: Door::Flap { about: HINGE, along: Vec3::X, far: -1.75 },
        buttons: BUTTONS,
        lamp_hides: Vec3::new(0.0, -0.012, 0.0),
    }
}

pub(super) fn made() -> (Vec<Skin>, Vec<Canvas>, fn(&mut Form)) {
    let black = Vec3::new(0.016, 0.016, 0.019);
    let white = Vec3::new(0.75, 0.75, 0.72);
    let colours = Colours {
        body: black.to_array(),
        second: [0.008, 0.24, 0.24],
        accent: [0.82, 0.55, 0.02],
        extra: [0.55, 0.015, 0.02],
        lamp: [1.0, 0.03, 0.02],
        gloss: 0.35,
        table: [0.11, 0.11, 0.13],
    };
    let plates =
        [("WITTRON  STEPPER", black, white), ("POWER   >", black, white), ("KNOCK BEFORE ENTERING", black, white)];
    (kit::skins(&colours), kit::canvases(&plates, WALNUT), build)
}

fn build(form: &mut Form) {
    table(form, TABLE, CHROME);
    cord(form, 0.028, -0.13);
    form.skin(RUBBER, Lay::Around);
    for x in [-0.14, 0.14] {
        for z in [-0.09, 0.09] {
            column(form, Vec3::new(X + x, TOP, z), &[(0.014, 0.0), (0.012, 0.009)], 16);
        }
    }
    // The lower step.
    form.skin(BODY, Lay::Grain(0));
    block(form, Vec3::new(X, TOP + 0.034, 0.0), Vec3::new(0.350, 0.050, 0.250), 0.016, 0.006);
    // Stripes round its front.
    for (skin, y) in [(SECOND, 0.040), (ACCENT, 0.030)] {
        form.skin(skin, Lay::Grain(0));
        form.at(at(X, TOP + y, 0.1252), |form| form.slab(Vec3::new(0.320, 0.0065, 0.0012), 0.002, 0.0004));
    }
    plate(form, 0, at(X + 0.085, TOP + 0.0505, 0.1256), 0.110);
    // The upper step, open in the middle for the slot: four walls round it.
    let y = TOP + 0.0725;
    for (middle, size) in [
        (Vec3::new(X, y, 0.0125), Vec3::new(0.262, 0.027, 0.055)),
        (Vec3::new(X, y, -0.070), Vec3::new(0.262, 0.027, 0.052)),
        (Vec3::new(X - 0.105, y, -0.030), Vec3::new(0.052, 0.027, 0.032)),
        (Vec3::new(X + 0.105, y, -0.030), Vec3::new(0.052, 0.027, 0.032)),
    ] {
        form.skin(BODY, Lay::Grain(0));
        block(form, middle, size, 0.006, 0.004);
    }
    form.skin(DARK, Lay::Grain(0));
    block(form, Vec3::new(X, TOP + 0.062, -0.030), Vec3::new(0.160, 0.004, 0.030), 0.002, 0.001);
    // The flap.
    form.part(DOOR, |form| {
        form.skin(SMOKE, Lay::Grain(0));
        block(form, Vec3::new(X, DECK + 0.0035, -0.029), Vec3::new(0.166, 0.005, 0.044), 0.006, 0.002);
        form.skin(SECOND, Lay::Grain(0));
        block(form, Vec3::new(X, DECK + 0.0065, -0.012), Vec3::new(0.060, 0.003, 0.007), 0.003, 0.001);
    });
    form.skin(CHROME, Lay::Around);
    form.bar(&[HINGE - Vec3::X * 0.086, HINGE + Vec3::X * 0.086], 0.0028, 10);
    // Vents at the back of the lower step.
    form.skin(DARK, Lay::Grain(0));
    for k in 0..9 {
        let x = X - 0.160 + 0.0075 * k as f32;
        block(form, Vec3::new(x, TOP + 0.0593, -0.055), Vec3::new(0.0035, 0.001, 0.090), 0.0015, 0.0003);
        block(form, Vec3::new(2.0 * X - x, TOP + 0.0593, -0.055), Vec3::new(0.0035, 0.001, 0.090), 0.0015, 0.0003);
    }
    // The slide, in its track, and the lamp.
    let track = Vec3::new(X - 0.097, TOP + 0.060, 0.085);
    form.skin(DARK, Lay::Grain(0));
    block(form, track, Vec3::new(0.064, 0.0015, 0.018), 0.008, 0.0005);
    form.part(POWER, |form| {
        form.skin(EXTRA, Lay::Grain(0));
        block(form, track + Vec3::new(-0.013, 0.007, 0.0), Vec3::new(0.026, 0.012, 0.022), 0.005, 0.003);
        form.skin(DARK, Lay::Grain(0));
        for k in -1..=1 {
            let x = -0.013 + 0.006 * k as f32;
            block(form, track + Vec3::new(x, 0.0132, 0.0), Vec3::new(0.0022, 0.0016, 0.017), 0.001, 0.0005);
        }
    });
    plate(form, 1, at(X - 0.097, TOP + 0.0595, 0.108) * kit::up(), 0.064);
    plate(form, 2, at(X + 0.035, TOP + 0.0595, 0.085) * kit::up(), 0.150);
    kit::lamp(form, at(X + 0.140, TOP + 0.059, 0.085) * kit::up(), 0.0065);
}
