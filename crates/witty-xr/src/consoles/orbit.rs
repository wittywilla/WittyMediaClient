//! The Witty Orbit 77: a round pod of cream and orange on a walnut ring, a cartridge slot in the raised crown, a fat lever
//! for the power and two knobs that do nothing but feel good.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec3};

use super::kit::{self, *};
use super::{About, Button, CONSOLE_X as X, Control, Dock, Door, Medium, POWER, TOP};
use crate::sets::Skin;
use crate::sets::form::{Form, Lay, at, towards};
use crate::sets::skin::Canvas;

/// The crown's top.
const CROWN: f32 = TOP + 0.108;
const R: f32 = 0.165;

const DOCKS: &[Dock] = &[Dock {
    medium: Medium::Cartridge,
    at: Vec3::new(X, CROWN + 0.028, 0.0),
    turn: Quat::IDENTITY,
    approach: Vec3::new(0.0, 0.09, 0.0),
    door: false,
}];

const BUTTONS: &[Button] = &[Button {
    control: Control::Power,
    at: Vec3::new(X + 0.075, TOP + 0.085, 0.105),
    radius: 0.028,
    travel: Vec3::new(0.0, -0.004, 0.018),
}];

pub(super) fn about() -> About {
    About {
        name: "Witty Orbit 77",
        docks: DOCKS,
        door: Door::None,
        buttons: BUTTONS,
        lamp_hides: Vec3::new(0.0, -0.01, -0.01),
    }
}

pub(super) fn made() -> (Vec<Skin>, Vec<Canvas>, fn(&mut Form)) {
    let cream = Vec3::new(0.72, 0.62, 0.42);
    let brown = Vec3::new(0.09, 0.04, 0.02);
    let colours = Colours {
        body: cream.to_array(),
        second: [0.70, 0.16, 0.015],
        accent: brown.to_array(),
        extra: [0.80, 0.42, 0.04],
        lamp: [1.0, 0.45, 0.05],
        gloss: 0.8,
        table: [0.62, 0.55, 0.42],
    };
    let plates = [("WITTY ORBIT 77", brown, cream), ("POWER - ON", cream, brown), ("WARP        WOBBLE", cream, brown)];
    (kit::skins(&colours), kit::canvases(&plates, WALNUT), build)
}

fn build(form: &mut Form) {
    table(form, WOOD, CHROME);
    cord(form, 0.03, -0.14);
    let middle = Vec3::new(X, TOP, 0.0);
    // Three feet, a walnut ring, the orange belt and the cream dome.
    form.skin(RUBBER, Lay::Around);
    for k in 0..3 {
        let a = FRAC_PI_2 + k as f32 * 2.0944;
        column(form, middle + Vec3::new(a.cos() * 0.11, 0.0, -a.sin() * 0.11), &[(0.018, 0.0), (0.014, 0.012)], 20);
    }
    form.skin(WOOD, Lay::Around);
    column(form, middle, &[(0.10, 0.010), (R - 0.012, 0.012), (R, 0.022), (R, 0.040), (R - 0.006, 0.046)], 96);
    form.skin(CHROME, Lay::Around);
    column(form, middle, &[(R - 0.008, 0.045), (R - 0.003, 0.049), (R - 0.008, 0.053)], 96);
    form.skin(SECOND, Lay::Around);
    column(form, middle, &[(R - 0.010, 0.052), (R - 0.006, 0.060), (R - 0.012, 0.070)], 96);
    form.skin(BODY, Lay::Around);
    column(
        form,
        middle,
        &[(R - 0.012, 0.070), (R - 0.022, 0.080), (R - 0.045, 0.088), (0.085, 0.093), (0.078, 0.094)],
        96,
    );
    // The top of the dome, a walnut inlay, and in it the crown: a long raised slot.
    form.skin(WOOD, Lay::Grain(1));
    column(form, middle, &[(0.080, 0.0935), (0.076, 0.0952), (0.0, 0.0958)], 72);
    let slot = Vec3::new(X, CROWN - 0.016, 0.0);
    form.skin(EXTRA, Lay::Around);
    block(form, slot, Vec3::new(0.150, 0.030, 0.066), 0.030, 0.008);
    form.skin(CHROME, Lay::Around);
    block(form, slot + Vec3::Y * 0.0155, Vec3::new(0.118, 0.003, 0.036), 0.010, 0.001);
    form.skin(DARK, Lay::Grain(0));
    block(form, slot + Vec3::Y * 0.0170, Vec3::new(0.106, 0.001, 0.025), 0.003, 0.0004);
    // The name, on a sloping brow at the front.
    let brow = towards(Vec3::new(X, TOP + 0.0875, 0.118), Vec3::new(0.0, 0.94, 0.34));
    form.at(brow, |form| {
        form.skin(CHROME, Lay::Grain(0));
        form.slab(Vec3::new(0.090, 0.017, 0.006), 0.003, 0.001);
    });
    plate(form, 0, brow * at(0.0, 0.0, 0.0032), 0.086);
    // The power lever in its gate.
    let lever = Vec3::new(X + 0.075, TOP + 0.082, 0.098);
    form.skin(CHROME, Lay::Grain(0));
    block(form, lever, Vec3::new(0.022, 0.008, 0.044), 0.008, 0.002);
    form.skin(DARK, Lay::Grain(0));
    block(form, lever + Vec3::Y * 0.0045, Vec3::new(0.007, 0.001, 0.032), 0.003, 0.0003);
    form.part(POWER, |form| {
        let foot = lever + Vec3::new(0.0, 0.002, -0.009);
        let head = foot + Vec3::new(0.0, 0.032, -0.006);
        form.skin(CHROME, Lay::Around);
        form.bar(&[foot, head], 0.0035, 12);
        form.skin(SECOND, Lay::Around);
        form.at(at(head.x, head.y + 0.004, head.z), |form| {
            let line: Vec<(f32, f32)> =
                (0..=12).map(|k| (k as f32 / 12.0 * PI).sin_cos()).map(|(s, c)| (0.0095 * s, -0.0095 * c)).collect();
            form.turned(&line, 28);
        });
    });
    // Two knobs on the left.
    for (k, x) in [-0.103, -0.074].into_iter().enumerate() {
        let knob = towards(
            Vec3::new(X + x, TOP + 0.082, 0.100 + k as f32 * 0.012),
            Vec3::new(x * 2.0, 0.85, 0.45).normalize(),
        );
        form.at(knob, |form| {
            form.skin(ACCENT, Lay::Around);
            form.fluted(&[(0.016, 0.0), (0.015, 0.012), (0.013, 0.014), (0.0, 0.014)], 96, |n, a| {
                if n < 2 { 1.0 + 0.04 * (a * 24.0).cos() } else { 1.0 }
            });
            form.skin(CHROME, Lay::Around);
            form.at(at(0.0, 0.0, 0.0138), |form| button(form, 0.008, 0.0016));
        });
    }
    kit::lamp(form, towards(Vec3::new(X + 0.030, TOP + 0.089, 0.108), Vec3::new(0.15, 0.93, 0.33)), 0.006);
}
