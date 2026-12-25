//! The WittyMicro Thinker, 1984: a sloped keyboard in deep teal with cream keys, a tape door with a window on the right, and
//! a floppy slot in its front.

use glam::{Affine3A, Quat, Vec3};

use super::kit::{self, *};
use super::{About, Button, CONSOLE_X as X, Control, DOOR, Dock, Door, LYING, Medium, OPEN, POWER, TOP, place};
use crate::sets::Skin;
use crate::sets::form::{Form, Lay, at};
use crate::sets::skin::Canvas;

/// The top of the raised back, and of the floor of the tape well.
const BACK: f32 = TOP + 0.078;
/// The middle of the tape well.
const WELL: Vec3 = Vec3::new(X + 0.085, BACK, -0.055);
const HINGE: Vec3 = Vec3::new(X + 0.085, BACK + 0.008, -0.096);
/// Where the floppy goes in.
const SLOT: Vec3 = Vec3::new(X + 0.100, TOP + 0.047, 0.131);

const DOCKS: &[Dock] = &[
    Dock {
        medium: Medium::Tape,
        at: Vec3::new(WELL.x, BACK - 0.0015, WELL.z),
        turn: LYING,
        approach: Vec3::new(0.0, 0.07, 0.0),
        door: true,
    },
    Dock {
        medium: Medium::Floppy,
        // A third of it stays out, to pull it by.
        at: Vec3::new(SLOT.x, SLOT.y, SLOT.z - 0.020),
        turn: LYING,
        approach: Vec3::new(0.0, 0.0, 0.085),
        door: false,
    },
];

const BUTTONS: &[Button] = &[
    Button {
        control: Control::Power,
        at: Vec3::new(X - 0.158, BACK + 0.008, -0.080),
        radius: 0.022,
        travel: Vec3::new(0.0, -0.005, 0.0),
    },
    Button {
        control: Control::Open,
        at: Vec3::new(X + 0.160, BACK + 0.006, -0.032),
        radius: 0.020,
        travel: Vec3::new(0.0, -0.004, 0.0),
    },
];

pub(super) fn about() -> About {
    About {
        name: "WittyMicro Thinker",
        docks: DOCKS,
        door: Door::Lid { about: HINGE, along: Vec3::X, far: -1.45 },
        buttons: BUTTONS,
        lamp_hides: Vec3::new(0.0, -0.012, 0.0),
    }
}

pub(super) fn made() -> (Vec<Skin>, Vec<Canvas>, fn(&mut Form)) {
    let teal = Vec3::new(0.012, 0.11, 0.12);
    let cream = Vec3::new(0.74, 0.69, 0.54);
    let dark = Vec3::new(0.02, 0.02, 0.022);
    let colours = Colours {
        body: teal.to_array(),
        second: cream.to_array(),
        accent: [0.78, 0.22, 0.02],
        extra: dark.to_array(),
        lamp: [0.15, 1.0, 0.15],
        gloss: 0.25,
        table: [0.55, 0.50, 0.40],
    };
    let plates = [
        ("WITTYMICRO  THINKER", dark, cream),
        ("PRESS PLAY ON NOTHING", teal, cream),
        ("POWER       EJECT", teal, cream),
    ];
    (kit::skins(&colours), kit::canvases(&plates, OAK), build)
}

fn build(form: &mut Form) {
    table(form, TABLE, CHROME);
    cord(form, 0.03, -0.13);
    form.skin(RUBBER, Lay::Around);
    for x in [-0.16, 0.16] {
        for z in [-0.09, 0.10] {
            column(form, Vec3::new(X + x, TOP, z), &[(0.012, 0.0), (0.010, 0.008)], 16);
        }
    }
    // The tray under all, and the raised back with its tape well.
    form.skin(BODY, Lay::Grain(0));
    block(form, Vec3::new(X, TOP + 0.022, 0.012), Vec3::new(0.370, 0.030, 0.245), 0.018, 0.005);
    let y = TOP + 0.052;
    for (middle, size) in [
        (Vec3::new(X - 0.067, y, -0.055), Vec3::new(0.175, 0.052, 0.111)),
        (Vec3::new(X + 0.163, y, -0.055), Vec3::new(0.044, 0.052, 0.111)),
        (Vec3::new(WELL.x, y, -0.102), Vec3::new(0.125, 0.052, 0.018)),
        (Vec3::new(WELL.x, y, -0.008), Vec3::new(0.125, 0.052, 0.018)),
    ] {
        form.skin(BODY, Lay::Grain(0));
        block(form, middle, size, 0.004, 0.003);
    }
    form.skin(EXTRA, Lay::Grain(0));
    block(form, Vec3::new(WELL.x, TOP + 0.055, WELL.z), Vec3::new(0.118, 0.030, 0.076), 0.003, 0.001);
    // Its two spindles.
    form.skin(CHROME, Lay::Around);
    for x in [-0.022, 0.022] {
        column(form, Vec3::new(WELL.x + x, TOP + 0.069, WELL.z), &[(0.005, 0.0), (0.004, 0.006), (0.0, 0.0065)], 12);
    }
    // The tape door: a frame with a window, on a hinge at the back.
    form.part(DOOR, |form| {
        let y = BACK + 0.009;
        for (middle, size) in [
            (Vec3::new(WELL.x, y, -0.088), Vec3::new(0.122, 0.008, 0.016)),
            (Vec3::new(WELL.x, y, -0.014), Vec3::new(0.122, 0.008, 0.022)),
            (Vec3::new(WELL.x - 0.0525, y, -0.0525), Vec3::new(0.017, 0.008, 0.055)),
            (Vec3::new(WELL.x + 0.0525, y, -0.0525), Vec3::new(0.017, 0.008, 0.055)),
        ] {
            form.skin(SECOND, Lay::Grain(0));
            block(form, middle, size, 0.003, 0.002);
        }
        form.skin(SMOKE, Lay::Grain(0));
        block(form, Vec3::new(WELL.x, y, -0.0525), Vec3::new(0.090, 0.003, 0.056), 0.002, 0.0008);
    });
    // Keys: four rows on a sunken dark bed, and a space bar.
    form.skin(EXTRA, Lay::Grain(0));
    block(form, Vec3::new(X - 0.030, TOP + 0.038, 0.055), Vec3::new(0.262, 0.004, 0.104), 0.006, 0.0015);
    let pitch = 0.0212;
    for row in 0..4 {
        let z = 0.018 + 0.0215 * row as f32;
        let high = 0.052 - 0.0026 * row as f32;
        for k in 0..11 {
            let x = X - 0.030 - pitch * 5.0 + pitch * k as f32 + 0.003 * (row as f32 - 1.5);
            let skin = if (k == 10 && row > 0) || (k == 0 && row == 0) { ACCENT } else { SECOND };
            form.skin(skin, Lay::Grain(0));
            block(form, Vec3::new(x, TOP + high - 0.006, z), Vec3::new(0.0174, 0.012, 0.0174), 0.0035, 0.0028);
        }
    }
    form.skin(SECOND, Lay::Grain(0));
    block(form, Vec3::new(X - 0.030, TOP + 0.038, 0.106), Vec3::new(0.120, 0.010, 0.0150), 0.004, 0.0028);
    // The floppy drive: a bulge on the right front with its slot.
    form.skin(EXTRA, Lay::Grain(0));
    block(form, Vec3::new(SLOT.x + 0.004, SLOT.y + 0.001, 0.070), Vec3::new(0.114, 0.028, 0.124), 0.006, 0.004);
    form.skin(DARK, Lay::Grain(0));
    form.at(at(SLOT.x, SLOT.y, 0.1328), |form| form.slab(Vec3::new(0.100, 0.007, 0.0015), 0.003, 0.0005));
    plate(form, 0, place(Vec3::new(X - 0.072, BACK + 0.0004, -0.035), Quat::IDENTITY) * kit::up(), 0.160);
    plate(form, 1, at(X - 0.075, TOP + 0.022, 0.1348), 0.150);
    form.skin(ACCENT, Lay::Grain(0));
    form.at(at(SLOT.x, TOP + 0.0575, 0.1325), |form| form.slab(Vec3::new(0.100, 0.0045, 0.0012), 0.002, 0.0004));
    // Vents.
    form.skin(DARK, Lay::Grain(0));
    for k in 0..12 {
        let x = X - 0.130 + 0.010 * k as f32;
        block(form, Vec3::new(x, BACK, -0.080), Vec3::new(0.0038, 0.0012, 0.042), 0.0018, 0.0004);
    }
    // Power key, eject key, lamp.
    form.part(POWER, |form| {
        form.skin(ACCENT, Lay::Grain(0));
        block(form, Vec3::new(X - 0.152, BACK + 0.006, -0.080), Vec3::new(0.016, 0.014, 0.026), 0.004, 0.002);
    });
    form.part(OPEN, |form| {
        form.skin(SECOND, Lay::Grain(0));
        block(form, Vec3::new(X + 0.166, BACK + 0.004, -0.032), Vec3::new(0.020, 0.012, 0.022), 0.004, 0.002);
    });
    kit::lamp(form, Affine3A::from_translation(Vec3::new(X - 0.152, BACK, -0.040)) * kit::up(), 0.005);
}
