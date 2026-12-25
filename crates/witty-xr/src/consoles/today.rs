//! Today's `witty.`: a low slab of pale stone under an oak lid, a ring of light, a tray that glides out for discs, a slot
//! for cards, and a round reader on top that knows a boxed game when it is set there.

use glam::Vec3;

use super::kit::{self, *};
use super::{About, Button, CONSOLE_X as X, Control, DOOR, Dock, Door, LYING, Medium, OPEN, POWER, TOP};
use crate::sets::Skin;
use crate::sets::form::{Form, Lay, at};
use crate::sets::skin::Canvas;

const DECK: f32 = TOP + 0.066;
const TRAY: f32 = TOP + 0.0312;
/// How far the tray comes out.
const OUT: f32 = 0.138;
/// It stands a little back, so that the tray stays over the table.
const BACK: f32 = -0.045;
/// The reader's middle.
const PAD: Vec3 = Vec3::new(X + 0.050, DECK, -0.030 + BACK);
const CARD: Vec3 = Vec3::new(X + 0.120, TOP + 0.030, 0.112 + BACK);

const DOCKS: &[Dock] = &[
    // As it lies when the tray is in: it comes out with the tray.
    Dock {
        medium: Medium::Disc,
        at: Vec3::new(X - 0.055, TRAY + 0.004, 0.030 + BACK),
        turn: LYING,
        approach: Vec3::new(0.0, 0.07, 0.0),
        door: true,
    },
    Dock {
        medium: Medium::Card,
        at: Vec3::new(CARD.x, CARD.y, CARD.z - 0.008),
        turn: LYING,
        approach: Vec3::new(0.0, 0.0, 0.060),
        door: false,
    },
    // Standing on the reader, its cover to the person.
    Dock {
        medium: Medium::Box,
        at: Vec3::new(PAD.x, DECK + 0.092, PAD.z),
        turn: glam::Quat::IDENTITY,
        approach: Vec3::new(0.0, 0.06, 0.0),
        door: false,
    },
];

const BUTTONS: &[Button] = &[
    Button {
        control: Control::Power,
        at: Vec3::new(X - 0.160, DECK + 0.004, 0.075 + BACK),
        radius: 0.024,
        travel: Vec3::new(0.0, -0.0022, 0.0),
    },
    Button {
        control: Control::Open,
        at: Vec3::new(X + 0.160, DECK + 0.004, 0.075 + BACK),
        radius: 0.024,
        travel: Vec3::new(0.0, -0.0022, 0.0),
    },
];

pub(super) fn about() -> About {
    About {
        name: "witty.",
        docks: DOCKS,
        door: Door::Tray { out: Vec3::new(0.0, 0.0, OUT) },
        buttons: BUTTONS,
        lamp_hides: Vec3::new(0.0, -0.006, 0.0),
    }
}

pub(super) fn made() -> (Vec<Skin>, Vec<Canvas>, fn(&mut Form)) {
    let stone = Vec3::new(0.66, 0.64, 0.59);
    let ink = Vec3::new(0.04, 0.04, 0.04);
    let colours = Colours {
        body: stone.to_array(),
        second: [0.40, 0.39, 0.36],
        accent: [0.04, 0.04, 0.042],
        extra: [0.75, 0.73, 0.68],
        lamp: [1.0, 0.72, 0.38],
        gloss: 0.12,
        table: [0.50, 0.47, 0.42],
    };
    let plates = [("witty.", stone, ink)];
    (kit::skins(&colours), kit::canvases(&plates, OAK), build)
}

fn build(form: &mut Form) {
    table(form, WOOD, ACCENT);
    cord(form, 0.028, -0.155);
    form.at(at(0.0, 0.0, BACK), body);
}

fn body(form: &mut Form) {
    form.skin(RUBBER, Lay::Around);
    for x in [-0.15, 0.15] {
        for z in [-0.07, 0.07] {
            column(form, Vec3::new(X + x, TOP, z), &[(0.016, 0.0), (0.015, 0.006)], 20);
        }
    }
    // The floor, then walls round the tray's mouth, then the oak.
    form.skin(BODY, Lay::Grain(0));
    block(form, Vec3::new(X, TOP + 0.014, 0.0), Vec3::new(0.385, 0.018, 0.220), 0.050, 0.006);
    let y = TOP + 0.036;
    for (middle, size) in [
        (Vec3::new(X - 0.168, y, 0.0), Vec3::new(0.050, 0.028, 0.218)),
        (Vec3::new(X + 0.125, y, 0.0), Vec3::new(0.136, 0.028, 0.218)),
        (Vec3::new(X - 0.052, y, -0.080), Vec3::new(0.200, 0.028, 0.058)),
    ] {
        form.skin(BODY, Lay::Grain(0));
        block(form, middle, size, 0.012, 0.003);
    }
    form.skin(DARK, Lay::Grain(0));
    block(form, Vec3::new(X - 0.043, TOP + 0.0234, 0.028), Vec3::new(0.200, 0.0008, 0.160), 0.004, 0.0003);
    block(form, Vec3::new(X - 0.043, TOP + 0.036, -0.050), Vec3::new(0.200, 0.026, 0.002), 0.001, 0.0005);
    form.skin(WOOD, Lay::Grain(0));
    block(form, Vec3::new(X, TOP + 0.058, 0.0), Vec3::new(0.385, 0.016, 0.220), 0.050, 0.005);
    // The tray, with its front.
    form.part(DOOR, |form| {
        form.at(at(0.0, 0.0, OUT), |form| {
            form.skin(SECOND, Lay::Grain(0));
            block(form, Vec3::new(X - 0.055, TRAY - 0.004, 0.032), Vec3::new(0.146, 0.006, 0.146), 0.020, 0.002);
            form.skin(DARK, Lay::Around);
            column(
                form,
                Vec3::new(X - 0.055, TRAY - 0.001, 0.030),
                &[(0.063, 0.0), (0.061, 0.0012), (0.0, 0.0012)],
                72,
            );
            form.skin(CHROME, Lay::Around);
            column(form, Vec3::new(X - 0.055, TRAY, 0.030), &[(0.0072, 0.0), (0.0060, 0.005), (0.0, 0.0055)], 24);
            form.skin(EXTRA, Lay::Grain(0));
            block(form, Vec3::new(X - 0.043, TOP + 0.036, 0.108), Vec3::new(0.197, 0.026, 0.008), 0.003, 0.002);
            form.skin(DARK, Lay::Grain(0));
            form.at(at(X - 0.055, TOP + 0.030, 0.1124), |form| {
                form.slab(Vec3::new(0.050, 0.004, 0.001), 0.002, 0.0003)
            });
        });
    });
    // The card slot, and the name.
    form.skin(DARK, Lay::Grain(0));
    form.at(at(CARD.x, CARD.y, 0.1095), |form| form.slab(Vec3::new(0.048, 0.007, 0.0015), 0.003, 0.0005));
    plate(form, 0, at(X + 0.132, TOP + 0.043, 0.1096), 0.075);
    // The reader: a ring let into the oak, with three waves in it.
    form.skin(CHROME, Lay::Around);
    column(
        form,
        PAD - Vec3::Z * BACK - Vec3::Y * 0.0012,
        &[(0.052, 0.0), (0.050, 0.0022), (0.046, 0.0022), (0.045, 0.0006)],
        72,
    );
    form.skin(ACCENT, Lay::Around);
    column(form, PAD - Vec3::Z * BACK - Vec3::Y * 0.0008, &[(0.045, 0.0), (0.0, 0.0012)], 72);
    // Its two keys, touch discs with a mark.
    for (part, x) in [(POWER, -0.160), (OPEN, 0.160)] {
        form.part(part, |form| {
            form.skin(EXTRA, Lay::Around);
            form.at(at(X + x, DECK - 0.001, 0.070) * kit::up(), |form| button(form, 0.017, 0.0045));
            form.skin(ACCENT, Lay::Around);
            form.at(at(X + x, DECK + 0.0042, 0.070) * kit::up(), |form| {
                if part == POWER {
                    form.turned(&[(0.0070, 0.0), (0.0062, 0.0006), (0.0050, 0.0002)], 32);
                } else {
                    form.slab(Vec3::new(0.012, 0.0022, 0.001), 0.001, 0.0003);
                }
            });
        });
    }
    kit::lamp(form, at(X - 0.155, TOP + 0.036, 0.1092), 0.0045);
}
