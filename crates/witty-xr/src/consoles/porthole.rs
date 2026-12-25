//! The Porthole, 1996: a squat disc player in midnight blue with a brass-yellow collar. Its square lid, with a round window
//! over the disc, opens like a book to the left.

use glam::{Vec2, Vec3};

use super::kit::{self, *};
use super::{About, Button, CONSOLE_X as X, Control, DOOR, Dock, Door, LYING, Medium, OPEN, POWER, TOP};
use crate::sets::Skin;
use crate::sets::form::{Form, Lay, at};
use crate::sets::skin::Canvas;

const DECK: f32 = TOP + 0.068;
/// The disc's middle, a little back of the case's.
const HUB: Vec3 = Vec3::new(X - 0.012, DECK + 0.006, -0.022);
const HINGE: Vec3 = Vec3::new(X - 0.090, DECK + 0.012, -0.022);

const DOCKS: &[Dock] =
    &[Dock { medium: Medium::Disc, at: HUB, turn: LYING, approach: Vec3::new(0.0, 0.075, 0.0), door: true }];

const BUTTONS: &[Button] = &[
    Button {
        control: Control::Power,
        at: Vec3::new(X - 0.090, TOP + 0.074, 0.095),
        radius: 0.024,
        travel: Vec3::new(0.0, -0.004, 0.0),
    },
    Button {
        control: Control::Open,
        at: Vec3::new(X + 0.070, TOP + 0.074, 0.095),
        radius: 0.024,
        travel: Vec3::new(0.0, -0.004, 0.0),
    },
];

pub(super) fn about() -> About {
    About {
        name: "Porthole CD",
        docks: DOCKS,
        door: Door::Lid { about: HINGE, along: Vec3::Z, far: 1.95 },
        buttons: BUTTONS,
        lamp_hides: Vec3::new(0.0, -0.012, 0.0),
    }
}

pub(super) fn made() -> (Vec<Skin>, Vec<Canvas>, fn(&mut Form)) {
    let blue = Vec3::new(0.016, 0.028, 0.16);
    let yellow = Vec3::new(0.85, 0.55, 0.03);
    let silver = Vec3::new(0.55, 0.56, 0.60);
    let colours = Colours {
        body: blue.to_array(),
        second: [0.42, 0.44, 0.50],
        accent: yellow.to_array(),
        extra: [0.025, 0.04, 0.22],
        lamp: [0.1, 0.55, 1.0],
        gloss: 1.0,
        table: [0.34, 0.35, 0.38],
    };
    let plates = [("PORTHOLE  CD", blue, silver), ("POWER", blue, silver), ("OPEN", blue, silver)];
    (kit::skins(&colours), kit::canvases(&plates, OAK), build)
}

/// A square plate with a round hole, `deep` thick, about the hub: the hole's edge is joined to the square's.
fn pierced_lid(form: &mut Form, middle: Vec3, half: Vec2, hole: f32, deep: f32) {
    let around = form.steps(72, 24);
    let ring = |grow: f32, y: f32, round: bool| -> Vec<Vec3> {
        (0..around)
            .map(|k| {
                let a = std::f32::consts::TAU * k as f32 / around as f32;
                let way = Vec2::from_angle(a);
                let out = if round {
                    way * (hole + grow)
                } else {
                    // Out to the square, its corners rounded as a squircle's are.
                    let far = ((way.x / half.x).powi(8) + (way.y / half.y).powi(8)).powf(-0.125);
                    way * (far + grow)
                };
                Vec3::new(HUB.x + out.x, y, HUB.z - out.y)
            })
            .map(|p| p + Vec3::new(middle.x - HUB.x, middle.y, middle.z - HUB.z))
            .collect()
    };
    let h = deep / 2.0;
    form.loft(&[
        ring(0.004, -h, true),
        ring(-0.004, -h, false),
        ring(0.0, -h + 0.004, false),
        ring(0.0, h - 0.004, false),
        ring(-0.004, h, false),
        ring(0.012, h + 0.002, true),
        ring(0.003, h - 0.0005, true),
        ring(0.0, h - 0.004, true),
        ring(0.0, -h + 0.002, true),
        ring(0.004, -h, true),
    ]);
}

fn build(form: &mut Form) {
    table(form, TABLE, CHROME);
    cord(form, 0.03, -0.13);
    form.skin(RUBBER, Lay::Around);
    for x in [-0.12, 0.12] {
        for z in [-0.09, 0.09] {
            column(form, Vec3::new(X + x, TOP, z), &[(0.016, 0.0), (0.014, 0.010)], 16);
        }
    }
    // The case: a waist of yellow between two blue halves.
    form.skin(BODY, Lay::Grain(0));
    block(form, Vec3::new(X, TOP + 0.026, 0.0), Vec3::new(0.300, 0.034, 0.262), 0.055, 0.012);
    form.skin(ACCENT, Lay::Grain(0));
    block(form, Vec3::new(X, TOP + 0.043, 0.0), Vec3::new(0.290, 0.008, 0.252), 0.050, 0.002);
    form.skin(BODY, Lay::Grain(0));
    block(form, Vec3::new(X, TOP + 0.056, 0.0), Vec3::new(0.300, 0.022, 0.262), 0.055, 0.008);
    // The dish the disc lies in.
    form.skin(SECOND, Lay::Around);
    column(
        form,
        Vec3::new(HUB.x, DECK - 0.002, HUB.z),
        &[(0.072, 0.0), (0.070, 0.004), (0.066, 0.002), (0.0, 0.0022)],
        72,
    );
    form.skin(DARK, Lay::Around);
    column(form, Vec3::new(HUB.x, DECK + 0.001, HUB.z), &[(0.020, 0.0), (0.018, 0.0035), (0.0, 0.0035)], 36);
    form.skin(CHROME, Lay::Around);
    column(
        form,
        Vec3::new(HUB.x, DECK + 0.003, HUB.z),
        &[(0.0072, 0.0), (0.0068, 0.006), (0.0040, 0.008), (0.0, 0.0085)],
        24,
    );
    // The lid.
    let lid = Vec3::new(HUB.x, DECK + 0.020, HUB.z);
    form.part(DOOR, |form| {
        form.skin(EXTRA, Lay::Grain(0));
        pierced_lid(form, lid, Vec2::new(0.078, 0.078), 0.050, 0.014);
        form.skin(SMOKE, Lay::Around);
        column(form, lid + Vec3::Y * 0.002, &[(0.052, 0.0), (0.040, 0.0035), (0.0, 0.0050)], 64);
        form.skin(CHROME, Lay::Grain(0));
        block(form, lid + Vec3::new(0.074, 0.004, 0.0), Vec3::new(0.006, 0.008, 0.040), 0.003, 0.0015);
    });
    form.skin(CHROME, Lay::Around);
    form.bar(&[HINGE + Vec3::Z * -0.055, HINGE + Vec3::Z * 0.055], 0.0050, 14);
    // Two round keys on the front deck, the lamp between, and the name down the right side.
    for (part, x, skin) in [(POWER, -0.090, ACCENT), (OPEN, 0.070, SECOND)] {
        form.skin(DARK, Lay::Around);
        column(form, Vec3::new(X + x, DECK - 0.001, 0.095), &[(0.022, 0.0), (0.019, 0.0016), (0.0, 0.0016)], 36);
        form.part(part, |form| {
            form.skin(skin, Lay::Around);
            form.at(at(X + x, DECK, 0.095) * kit::up(), |form| button(form, 0.0165, 0.009));
        });
    }
    plate(form, 1, at(X - 0.040, DECK + 0.0003, 0.108) * kit::up(), 0.048);
    plate(form, 2, at(X + 0.116, DECK + 0.0003, 0.108) * kit::up(), 0.048);
    plate(form, 0, at(X, TOP + 0.028, 0.1314), 0.130);
    kit::lamp(form, at(X - 0.006, DECK, 0.102) * kit::up(), 0.0055);
    form.skin(DARK, Lay::Grain(0));
    for k in 0..10 {
        let z = -0.070 + 0.010 * k as f32;
        block(form, Vec3::new(X + 0.118, DECK, z), Vec3::new(0.038, 0.001, 0.0035), 0.0015, 0.0003);
    }
}
