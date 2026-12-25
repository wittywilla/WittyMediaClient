//! The Wittyvision, 1955: a walnut console on turned legs, with a cream mask, gold trim, and its name in chrome script on the
//! speaker cloth.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Affine2, Affine3A, Vec2, Vec3};

use super::bits::{
    self, BRASS, CHROME, DARK, FILAMENT, OWN, PAPER, PHENOLIC, PLAIN, PRINT, RUBBER, SPUN, STEEL, VALVE, ink, rod,
    screw,
};
use super::form::{Form, Lay, Ring, at, rounded, through, towards, tube};
use super::skin::{self, Canvas, Cloth, LEAF, SIDE, Texel, WOVEN, Wood, smooth};
use super::{Made, Part, SCREEN, Skin, Tube, letters};

const VENEER: u8 = 1;
const CLOTH: u8 = 2;
const BOARD: u8 = 5;

// Its own skins.
const WALNUT: u8 = OWN;
const LEG: u8 = OWN + 1;
const BAKELITE: u8 = OWN + 2;
const CREAM: u8 = OWN + 3;
const GRILLE: u8 = OWN + 4;
const HARDBOARD: u8 = OWN + 5;
const PLY: u8 = OWN + 6;
const RIBBON: u8 = OWN + 7;
const CORD: u8 = OWN + 8;

pub const PARTS: &[Part] = &[
    Part { name: "body", about: Vec3::ZERO, along: Vec3::Y, slides: 0.0 },
    Part { name: "channel knob", about: Vec3::new(0.235, CY - 0.215, 0.19), along: Vec3::Z, slides: 0.0 },
    Part { name: "fine tuning", about: Vec3::new(0.235, CY - 0.215, 0.19), along: Vec3::Z, slides: 0.0 },
    Part { name: "volume knob", about: Vec3::new(-0.235, CY - 0.215, 0.19), along: Vec3::Z, slides: 0.0 },
    Part { name: "tone ring", about: Vec3::new(-0.235, CY - 0.215, 0.19), along: Vec3::Z, slides: 0.0 },
    Part { name: "left rod", about: ROD_LEFT, along: Vec3::Z, slides: 0.0 },
    Part { name: "left rod, second", about: ROD_LEFT, along: LEFT_WAY, slides: 0.15 },
    Part { name: "left rod, third", about: ROD_LEFT, along: LEFT_WAY, slides: 0.29 },
    Part { name: "left rod, tip", about: ROD_LEFT, along: LEFT_WAY, slides: 0.42 },
    Part { name: "right rod", about: ROD_RIGHT, along: Vec3::Z, slides: 0.0 },
    Part { name: "right rod, second", about: ROD_RIGHT, along: RIGHT_WAY, slides: 0.15 },
    Part { name: "right rod, third", about: ROD_RIGHT, along: RIGHT_WAY, slides: 0.29 },
    Part { name: "right rod, tip", about: ROD_RIGHT, along: RIGHT_WAY, slides: 0.42 },
    Part { name: "button 1", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.003 },
    Part { name: "button 2", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.003 },
    Part { name: "button 3", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.003 },
    Part { name: "button 4", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.003 },
];

/// The cabinet: how high its middle is, and half its size.
const CY: f32 = 0.565;
const HALF: Vec2 = Vec2::new(0.33, 0.31);
const TOP: f32 = CY + HALF.y;
const ROD_LEFT: Vec3 = Vec3::new(-0.020, TOP + 0.030, -0.04);
const ROD_RIGHT: Vec3 = Vec3::new(0.020, TOP + 0.030, -0.04);
const LEFT_WAY: Vec3 = Vec3::new(-0.60, 0.79, -0.10);
const RIGHT_WAY: Vec3 = Vec3::new(0.46, 0.88, -0.06);

fn skins() -> Vec<Skin> {
    let new = Skin::new;
    let leaf = [1.0 / LEAF.x, 1.0 / LEAF.y];
    bits::skins([
        // WALNUT
        Skin {
            coat: 0.7,
            coat_rough: 0.22,
            often: leaf,
            matched: 1.0,
            relief: 0.5,
            worn: 0.35,
            dust: 0.35,
            ..new(VENEER, [1.0; 3], [0.28, 0.75])
        },
        // LEG
        Skin {
            coat: 0.8,
            coat_rough: 0.16,
            often: leaf,
            matched: 1.0,
            relief: 0.6,
            worn: 0.4,
            dust: 0.3,
            ..new(VENEER, [0.72, 0.66, 0.62], [0.30, 0.8])
        },
        // BAKELITE
        Skin { coat: 0.4, coat_rough: 0.12, worn: 0.25, dust: 0.3, ..new(PLAIN, [0.040, 0.020, 0.012], [0.16, 0.44]) },
        // CREAM
        Skin { worn: 0.1, dust: 0.25, coat: 0.25, coat_rough: 0.2, ..new(PLAIN, [0.66, 0.58, 0.43], [0.28, 0.56]) },
        // GRILLE
        Skin { often: [1.0 / WOVEN; 2], sheen: 0.35, relief: 1.0, ..new(CLOTH, [1.0; 3], [0.25, 1.0]) },
        // HARDBOARD
        Skin { often: [5.0; 2], dust: 0.6, ..new(BOARD, [1.0; 3], [0.55, 0.95]) },
        // PLY
        Skin { often: leaf, matched: 1.0, dust: 0.5, ..new(VENEER, [2.6, 3.0, 3.2], [0.6, 0.95]) },
        // RIBBON
        Skin { dust: 0.3, ..new(PLAIN, [0.23, 0.115, 0.055], [0.25, 0.5]) },
        // CORD
        Skin { often: [1.0 / WOVEN; 2], dust: 0.5, sheen: 0.2, ..new(CLOTH, [0.30, 0.22, 0.16], [0.7, 1.0]) },
    ])
}

/// Where things are on the art sheet: the corner and the size.
const CHANNELS: (Vec2, Vec2) = (Vec2::new(0.0, 0.0), Vec2::new(0.5, 0.5));
const VOLUME: (Vec2, Vec2) = (Vec2::new(0.5, 0.0), Vec2::new(0.5, 0.5));
const LABEL: (Vec2, Vec2) = (Vec2::new(0.0, 0.5), Vec2::new(0.5, 0.3125));
const STRIP: (Vec2, Vec2) = (Vec2::new(0.0, 0.8125), Vec2::new(0.75, 0.0625));
const REAR: (Vec2, Vec2) = (Vec2::new(0.0, 0.875), Vec2::new(0.75, 0.0625));
const AERIAL: (Vec2, Vec2) = (Vec2::new(0.5, 0.5), Vec2::new(0.25, 0.0625));
const REMOTE: (Vec2, Vec2) = (Vec2::new(0.75, 0.5), Vec2::new(0.25, 0.5));

fn art() -> Canvas {
    let mut sheet = Canvas::paint(Vec2::splat(0.23), |uv| {
        let cloud = skin::layers(uv, (12, 12), 4, 90);
        Texel {
            colour: Vec3::new(0.60, 0.53, 0.40) * (1.0 + 0.04 * cloud),
            rough: 0.35 + 0.2 * cloud,
            ..Texel::default()
        }
    });
    let brown = Vec3::new(0.050, 0.022, 0.012);
    let gold = Vec3::new(0.80, 0.56, 0.24);
    for (corner, size) in [CHANNELS, VOLUME] {
        // Deep brown enamel with a cream ring for the numbers, and gold lines between.
        sheet.over(corner, size, |p, t| {
            let r = p.length();
            let cream = smooth(0.985, 0.975, r) * smooth(0.60, 0.61, r);
            t.colour = brown.lerp(t.colour, cream);
            let line = smooth(0.012, 0.006, (r - 0.60).abs()).max(smooth(0.010, 0.005, (r - 0.965).abs()));
            t.colour = t.colour.lerp(gold, line);
            t.metal = line;
        });
    }
    let on = |(corner, size): (Vec2, Vec2), r: f32, angle: f32| {
        corner + size / 2.0 + Vec2::new(angle.sin(), -angle.cos()) * r * size / 2.0
    };
    for k in 0..12 {
        let angle = TAU * k as f32 / 12.0;
        sheet.words(&(k + 2).to_string(), on(CHANNELS, 0.79, angle), 0.047, 0.17, angle, ink(brown, 0.0, 0.0));
        let half = angle + TAU / 24.0;
        let line = vec![on(CHANNELS, 0.88, half) * SIDE as f32, on(CHANNELS, 0.93, half) * SIDE as f32];
        sheet.lines(&[line], Affine2::IDENTITY, 1.3, ink(brown, 0.0, 0.0));
    }
    for k in 0..=10 {
        let angle = (k as f32 / 10.0 - 0.5) * 1.45 * PI;
        let from = if k % 5 == 0 { 0.74 } else { 0.80 };
        let line = vec![on(VOLUME, from, angle) * SIDE as f32, on(VOLUME, 0.90, angle) * SIDE as f32];
        sheet.lines(&[line], Affine2::IDENTITY, 1.4 + 0.22 * k as f32, ink(brown, 0.0, 0.0));
    }
    let bow = |sheet: &mut Canvas, text: &str, place: (Vec2, Vec2), middle: f32, r: f32, high: f32| {
        let count = text.chars().count() as f32;
        for (k, letter) in text.chars().enumerate() {
            // Along the lower edge, to be read upright.
            let angle = middle - (k as f32 - (count - 1.0) / 2.0) * high * 1.05 / (r * place.1.x / 2.0);
            sheet.words(&letter.to_string(), on(place, r, angle), high, 0.17, angle + PI, ink(brown, 0.0, 0.0));
        }
    };
    bow(&mut sheet, "OFF - VOLUME", VOLUME, PI, 0.79, 0.024);

    // The paper on the back.
    let (corner, size) = LABEL;
    sheet.over(corner, size, |p, t| {
        let old = skin::layers(p * 0.5 + 0.5, (5, 5), 4, 120);
        t.colour = Vec3::new(0.62, 0.54, 0.37) * (1.0 + 0.16 * old);
        t.rough = 0.9;
        let edge = (Vec2::new(1.6, 1.0) - p.abs()).min_element();
        t.colour *= 0.80 + 0.20 * smooth(0.0, 0.12, edge + 0.05 * old);
        let line = smooth(0.012, 0.006, (edge - 0.07).abs());
        t.colour = t.colour.lerp(Vec3::splat(0.03), line * 0.85);
    });
    let black = Vec3::new(0.030, 0.027, 0.024);
    let red = Vec3::new(0.36, 0.035, 0.020);
    let at_label = |x: f32, y: f32| corner + size * Vec2::new(x, y);
    for (text, y, high, heavy, colour) in [
        ("CAUTION", 0.17, 0.034, 0.22, red),
        ("HIGH VOLTAGE AND LOW HUMOR INSIDE.", 0.285, 0.0125, 0.15, black),
        ("DO NOT REMOVE THIS BACK. THE JOKES", 0.355, 0.0125, 0.15, black),
        ("WILL ESCAPE AND NOTHING CAN BE DONE.", 0.425, 0.0125, 0.15, black),
        ("WITTYVISION", 0.565, 0.026, 0.17, black),
        ("MODEL 55-W    CHASSIS HA-HA 21", 0.680, 0.0125, 0.15, black),
        ("117 VOLTS  60 CYCLES  190 WATTS", 0.750, 0.0125, 0.15, black),
        ("SERIAL NO. 000042", 0.840, 0.0125, 0.15, black),
    ] {
        sheet.words(text, at_label(0.5, y), high, heavy, 0.0, ink(colour, 0.0, 0.0));
    }

    // Engraved strips: brass in front, brown behind.
    let strip = |sheet: &mut Canvas,
                 (corner, size): (Vec2, Vec2),
                 back: Vec3,
                 metal: f32,
                 front: Vec3,
                 words: &[&str],
                 y: f32| {
        sheet.over(corner, size, |p, t| {
            let hair = skin::hills(p * Vec2::new(3.0, 60.0), (4000, 4000), 7);
            t.colour = back * (1.0 + 0.05 * hair);
            t.metal = metal;
            t.rough = 0.30 + 0.14 * hair;
        });
        for (k, word) in words.iter().enumerate() {
            let x = (k as f32 + 0.5) / words.len() as f32;
            sheet.words(word, corner + size * Vec2::new(x, y), 0.0125, 0.17, 0.0, ink(front, 0.0, -0.00006));
        }
    };
    strip(&mut sheet, STRIP, Vec3::new(0.58, 0.50, 0.36), 0.0, brown, &["BRIGHT", "CONTRAST", "TONE", "FOCUS"], 0.17);
    let pale = Vec3::new(0.55, 0.50, 0.38);
    strip(&mut sheet, REAR, brown * 0.8, 0.0, pale, &["VERT HOLD", "HORIZ HOLD", "HEIGHT", "WIDTH"], 0.20);
    strip(&mut sheet, AERIAL, brown * 0.8, 0.0, pale, &["ANT 300~"], 0.5);

    // The remote's front: gold lines and what its buttons do.
    let (corner, size) = REMOTE;
    for (k, words) in ["CHANNEL +", "CHANNEL -", "SOUND", "ON - OFF"].into_iter().enumerate() {
        let y = REMOTE_ROWS[k] + 0.0125;
        let y = 0.5 - y / REMOTE_SIZE.y;
        sheet.words(words, corner + size * Vec2::new(0.5, y), 0.0125, 0.17, 0.0, ink(brown, 0.0, 0.0));
    }
    // The name in small, by the same hand.
    let lines: Vec<Vec<Vec2>> = letters::wittyvision()
        .into_iter()
        .map(|(line, _)| line.into_iter().map(|p| Vec2::new(p.x, p.y)).collect())
        .collect();
    let small = 0.0112 * SIDE as f32;
    let middle = (corner + size * Vec2::new(0.5, 0.5 + 0.0510 / REMOTE_SIZE.y)) * SIDE as f32;
    let place = Affine2::from_scale_angle_translation(Vec2::new(small, -small), 0.0, middle)
        * Affine2::from_translation(Vec2::new(-SCRIPT_MIDDLE, -0.5));
    sheet.lines(&lines, place, 1.25, ink(brown, 0.0, 0.0));
    sheet
}

/// The script's middle, in heights of its small letters.
const SCRIPT_MIDDLE: f32 = 6.9;

pub(crate) fn made() -> Made {
    let walnut = Wood {
        light: Vec3::new(0.330, 0.150, 0.060),
        dark: Vec3::new(0.070, 0.024, 0.0100),
        rings: 118.0,
        pores: 0.55,
        drawn: 0.70,
        seed: 11,
    };
    let gold_cloth = Cloth {
        warp: [Vec3::new(0.300, 0.205, 0.110), Vec3::new(0.110, 0.060, 0.030)],
        weft: [Vec3::new(0.360, 0.265, 0.150), Vec3::new(0.200, 0.125, 0.065)],
        shine: Some((8, Vec3::new(0.86, 0.62, 0.28))),
        seed: 50,
    };
    Made {
        tube: Tube { grey: 1.0, lines: 0.8, deep: 0.012, green: 0.0 },
        skins: skins(),
        canvases: vec![
            art(),
            skin::wood(walnut),
            skin::cloth(gold_cloth),
            skin::plain(3),
            skin::brushed(5),
            skin::board(7),
        ],
        build,
        remote,
    }
}

fn build(form: &mut Form) {
    cabinet(form);
    form.at(at(0.0, CY, 0.0), |form| {
        front(form);
        back(form);
    });
    legs(form);
    aerial(form);
    cord(form);
}

fn cabinet(form: &mut Form) {
    let turn = form.steps(8, 3);
    let sides = [form.steps(18, 4), form.steps(18, 4)];
    let ring = |inset: f32, z: f32| rounded(HALF - Vec2::splat(inset), (0.034 - inset).max(0.004), turn, sides, z);
    form.at(at(0.0, CY, 0.0), |form| {
        // One leaf bent all the way round, its seam underneath where nobody looks: the ring begins at a corner on top, so it
        // is turned to begin at the bottom.
        form.skin(WALNUT, Lay::Around);
        let mut rings: Vec<Ring> = vec![
            ring(0.016, -0.180),
            ring(0.016, -0.2015),
            ring(0.0145, -0.203),
            ring(0.002, -0.203),
            ring(0.0006, -0.2024),
            ring(0.0, -0.201),
        ];
        let deep = form.steps(12, 3);
        for k in 1..deep {
            rings.push(ring(0.0, -0.201 + 0.404 * k as f32 / deep as f32));
        }
        // The front edge is a round nose.
        let round = form.steps(6, 2);
        for k in 0..=round {
            let angle = PI * 0.5 * k as f32 / round as f32;
            rings.push(ring(0.009 * (1.0 - angle.cos()), 0.203 + 0.009 * angle.sin()));
        }
        rings.push(ring(0.0165, 0.212));
        rings.push(ring(0.0172, 0.2116));
        rings.push(ring(0.0178, 0.2106));
        rings.push(ring(0.0180, 0.170));
        for ring in &mut rings {
            ring.rotate_left(3 * (turn + 1) + sides[1] - 1 + sides[0] - 1 + sides[0] / 2 - 1);
        }
        form.loft(&rings);
        // A gold line inside the nose.
        form.skin(BRASS, Lay::Around);
        let line = |angle: f32| ring(0.0200 - 0.0028 * angle.cos(), 0.2065 + 0.0028 * angle.sin());
        let n = form.steps(5, 2);
        let mut trim: Vec<Ring> = vec![ring(0.0172, 0.196)];
        trim.extend((0..=n).map(|k| line(PI * k as f32 / n as f32)));
        trim.push(ring(0.0228, 0.176));
        form.loft(&trim);
    });
}

/// A knob of bakelite with flutes and a spun brass cap, on z = 0.
fn knob(form: &mut Form, r: f32, high: f32, flutes: u32) {
    form.skin(BAKELITE, Lay::Around);
    let around = flutes * 8;
    let line = [
        (r * 1.05, 0.0),
        (r * 1.05, 0.0022),
        (r * 1.03, 0.0032),
        (r * 0.99, 0.0040),
        (r * 0.97, 0.0070),
        (r * 0.93, high * 0.80),
        (r * 0.915, high * 0.92),
        (r * 0.885, high * 0.98),
        (r * 0.84, high),
        (r * 0.735, high),
        (r * 0.72, high * 0.985),
        (r * 0.715, high * 0.90),
    ];
    form.fluted(&line, around, |n, angle| {
        let deep = [0.0, 0.0, 0.0, 0.02, 0.055, 0.055, 0.05, 0.03, 0.0, 0.0, 0.0, 0.0][n];
        let wave = (angle * flutes as f32).cos();
        1.0 - deep * (0.5 - 0.5 * wave).powf(1.6)
    });
    form.skin(SPUN, Lay::Around);
    let cap = r * 0.715;
    form.turned(
        &[
            (cap, high * 0.90),
            (cap, high * 0.955),
            (cap * 0.97, high * 0.975),
            (cap * 0.80, high * 0.965),
            (cap * 0.4, high * 0.945),
            (cap * 0.10, high * 0.94),
            (0.0, high * 0.94),
        ],
        48,
    );
    // The mark on its edge.
    form.skin(CREAM, Lay::Grain(1));
    form.at(at(0.0, r * 0.80, high * 1.0), |form| form.slab(Vec3::new(0.0016, r * 0.11, 0.0007), 0.0004, 0.0002));
}

fn front(form: &mut Form) {
    let turn = form.steps(12, 4);
    let side = form.steps(22, 6);
    // The mask, from its flat rim down to the tube.
    let middle = Vec2::new(0.0, 0.0775);
    let outer = |inset: f32, z: f32| rounded(Vec2::new(0.3085, 0.2115) - inset, 0.014, turn, [side, side], z);
    let tube_half = Vec2::new(0.250, 0.1865);
    let glass = |grow: f32, z: f32| tube(tube_half + grow, 0.052 + grow, Vec2::new(0.011, 0.009), turn, side, z);
    let blend = |a: &Ring, b: &Ring, t: f32, z: f32| -> Ring {
        a.iter().zip(b).map(|(a, b)| a.lerp(*b, t).truncate().extend(z)).collect()
    };
    form.at(at(middle.x, middle.y, 0.0), |form| {
        form.skin(CREAM, Lay::Grain(0));
        let mut rings = vec![outer(0.0, 0.180), outer(0.0, 0.1945), outer(0.0006, 0.1957), outer(0.0018, 0.1962)];
        let (rim, hole) = (outer(0.0018, 0.0), glass(0.0065, 0.0));
        let steps = form.steps(14, 4);
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            let deep = 0.0195 * smooth(0.10, 1.05, t).powf(1.25);
            rings.push(blend(&rim, &hole, t, 0.1962 - deep));
        }
        form.loft(&rings);
        // Gold around the tube.
        form.skin(BRASS, Lay::Around);
        let n = form.steps(5, 2);
        let mut trim: Vec<Ring> = (0..=n)
            .map(|k| {
                let angle = PI * k as f32 / n as f32;
                glass(0.0040 + 0.0030 * angle.cos(), 0.1770 + 0.0030 * angle.sin())
            })
            .collect();
        trim.push(glass(0.0010, 0.166));
        form.loft(&trim);
        // The glass, a piece of a ball.
        form.skin(SCREEN, Lay::Art { corner: Vec2::ZERO, size: Vec2::ONE, from: -tube_half, to: tube_half });
        let rows = form.steps(18, 6);
        let edge = glass(0.0012, 0.1705);
        form.dome(&edge, rows, |out| 0.026 * (1.0 - out * out));
    });

    // The bar under the mask.
    form.skin(BRASS, Lay::Grain(0));
    form.at(at(0.0, -0.1385, 0.1935), |form| form.slab(Vec3::new(0.6165, 0.0085, 0.012), 0.0025, 0.0032));

    // The speaker cloth, drawn over its board.
    form.skin(GRILLE, Lay::Grain(0));
    let (nx, ny) = (form.steps(64, 10), form.steps(16, 4));
    form.sheet(nx, ny, |u, v| {
        let (x, y) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
        let soft = (1.0 - x.powi(8)) * (1.0 - y.powi(6));
        Vec3::new(x * 0.3085, -0.2165 + y * 0.0745, 0.1835 + 0.0045 * soft)
    });

    for (side, art, knob_part, ring_part) in [(1.0, CHANNELS, 1, 2), (-1.0, VOLUME, 3, 4)] {
        form.at(at(0.235 * side, -0.215, 0.1875), |form| {
            let r = 0.0565;
            form.skin(PRINT, Lay::Art { corner: art.0, size: art.1, from: Vec2::splat(-r), to: Vec2::splat(r) });
            form.turned(&[(r, 0.0030), (r * 0.80, 0.0044), (r * 0.60, 0.0052), (0.012, 0.0056)], 72);
            form.skin(BRASS, Lay::Around);
            form.turned(
                &[
                    (r + 0.0030, -0.003),
                    (r + 0.0032, 0.0020),
                    (r + 0.0024, 0.0042),
                    (r + 0.0008, 0.0050),
                    (r - 0.0004, 0.0042),
                    (r - 0.0008, 0.0028),
                ],
                72,
            );
            form.part(ring_part, |form| {
                form.at(at(0.0, 0.0, 0.0056), |form| {
                    form.skin(SPUN, Lay::Around);
                    let r = 0.0325;
                    form.fluted(
                        &[
                            (r * 0.97, 0.0),
                            (r, 0.0010),
                            (r, 0.0058),
                            (r * 0.97, 0.0070),
                            (r * 0.90, 0.0074),
                            (r * 0.70, 0.0074),
                        ],
                        216,
                        |n, angle| {
                            if n == 1 || n == 2 { 1.0 - 0.016 * (0.5 + 0.5 * (angle * 54.0).cos()) } else { 1.0 }
                        },
                    );
                });
            });
            form.part(knob_part, |form| {
                form.at(at(0.0, 0.0, 0.0138), |form| knob(form, 0.0238, 0.0235, 18));
            });
        });
    }

    // The small controls on their strip.
    form.at(at(0.0, -0.2725, 0.1878), |form| {
        form.skin(
            PRINT,
            Lay::Art { corner: STRIP.0, size: STRIP.1, from: Vec2::new(-0.108, -0.009), to: Vec2::new(0.108, 0.009) },
        );
        form.slab_cut(Vec3::new(0.216, 0.018, 0.0024), 0.004, 0.0006, 0.009);
        for k in 0..4 {
            form.at(at(-0.081 + 0.054 * k as f32, -0.0022, 0.0012), |form| {
                form.skin(BAKELITE, Lay::Around);
                let r = 0.0052;
                form.fluted(
                    &[(r, 0.0), (r, 0.0060), (r * 0.94, 0.0068), (r * 0.80, 0.0072), (0.0, 0.0074)],
                    72,
                    |n, angle| if n < 2 { 1.0 - 0.07 * (0.5 + 0.5 * (angle * 12.0).cos()) } else { 1.0 },
                );
            });
        }
        for x in [-0.1035, 0.1035] {
            screw(form, x, 0.0, 0.0010, 0.0017, x * 7.0);
        }
    });

    script(form, Vec3::new(0.0, -0.2005, 0.1935), 0.0226);
}

/// The name, bent from one bright bar.
fn script(form: &mut Form, middle: Vec3, high: f32) {
    let place =
        at(middle.x, middle.y, middle.z) * Affine3A::from_scale(Vec3::splat(high)) * at(-SCRIPT_MIDDLE, -0.35, 0.0);
    form.at(place, |form| {
        form.skin(CHROME, Lay::Around);
        let n = form.steps(10, 8);
        for (mut line, pen) in letters::wittyvision() {
            if form.fine < 0.7 {
                // Round still, but in half as many steps.
                let last = line.len() - 1;
                let mut k = 0;
                line.retain(|_| {
                    k += 1;
                    (k - 1) % 2 == 0 || k - 1 == last
                });
            }
            // Broad where the pen comes down, thin where it goes up.
            let heavy: Vec<f32> = (0..line.len())
                .map(|k| {
                    let way = (line[(k + 1).min(line.len() - 1)] - line[k.saturating_sub(1)]).normalize_or_zero();
                    let ends = (k.min(line.len() - 1 - k) as f32 / if form.fine < 0.7 { 4.5 } else { 9.0 }).min(1.0);
                    if pen {
                        (0.122 + 0.062 * smooth(0.1, -0.9, way.y)) * (0.35 + 0.65 * ends)
                    } else {
                        0.125 * (0.55 + 0.45 * ends)
                    }
                })
                .collect();
            let section: Vec<Vec2> = (0..n)
                .map(|k| {
                    let p = Vec2::from_angle(TAU * k as f32 / n as f32);
                    Vec2::new(p.x, p.y * if p.y > 0.0 { 1.05 } else { 0.5 })
                })
                .collect();
            let last = (line.len() - 1) as f32;
            form.drawn(&line, &section, |t| heavy[(t * last).round() as usize], Some(Vec3::Z));
        }
        // It stands on pins.
        for (x, y) in [(0.75, 0.10), (5.05, 0.10), (9.0, 0.10), (13.2, 0.10)] {
            form.at(at(x, y, -0.42), |form| form.turned(&[(0.05, 0.0), (0.05, 0.42)], 8));
        }
    });
}

fn back(form: &mut Form) {
    let (wide, tall) = (0.626, 0.586);
    let turned = Affine3A::from_rotation_y(PI);
    form.at(at(0.0, 0.0, -0.194) * turned, |form| {
        form.skin(HARDBOARD, Lay::Grain(0));
        form.pierced(Vec2::new(wide, tall), 14, 42, 0.0032, |x, y| {
            let row = [3, 4, 5, 6, 7, 32, 33, 34, 35, 36, 37].contains(&y);
            // None where the strip and the cord are; seen from behind.
            let taken = (y == 5 && (4..10).contains(&x)) || ((1..9).contains(&y) && (1..3).contains(&x));
            (row && !taken && (1..13).contains(&x)).then_some(Vec2::new(0.0150, 0.0026))
        });
        for (k, (x, y)) in [
            (-0.300, 0.280),
            (-0.10, 0.280),
            (0.10, 0.280),
            (0.300, 0.280),
            (-0.300, 0.0),
            (0.300, 0.0),
            (-0.300, -0.280),
            (-0.10, -0.280),
            (0.10, -0.280),
            (0.300, -0.280),
        ]
        .into_iter()
        .enumerate()
        {
            screw(form, x, y, 0.0, 0.0040, k as f32 * 1.9);
        }
        // The cup over the tube's neck.
        form.skin(BAKELITE, Lay::Around);
        let (turn, side) = (form.steps(10, 4), form.steps(6, 2));
        let shape = |half: Vec2, corner: f32, z: f32| rounded(half, corner, turn, [side, side], z);
        let big = Vec2::new(0.150, 0.112);
        let mut cup = vec![
            shape(big + 0.014, 0.062, 0.0),
            shape(big + 0.014, 0.062, 0.0018),
            shape(big + 0.0132, 0.0612, 0.0026),
            shape(big + 0.004, 0.053, 0.0028),
        ];
        for k in 0..=4 {
            let angle = FRAC_PI_2 * k as f32 / 4.0;
            cup.push(shape(big - 0.004 * angle.sin() + 0.0, 0.050, 0.0068 - 0.004 * angle.cos()));
        }
        cup.push(shape(big - 0.010, 0.050, 0.026));
        for (t, z) in [(0.18, 0.034), (0.42, 0.045), (0.70, 0.058), (0.90, 0.070), (0.98, 0.080)] {
            let half = (big - 0.010).lerp(Vec2::splat(0.046), t);
            cup.push(shape(half, 0.050 - 0.004 * t, z));
        }
        cup.push(shape(Vec2::splat(0.044), 0.044, 0.096));
        for k in 1..=5 {
            let angle = FRAC_PI_2 * k as f32 / 5.0;
            let r = 0.044 - 0.008 * (1.0 - angle.cos());
            cup.push(shape(Vec2::splat(r), r, 0.096 + 0.008 * angle.sin()));
        }
        form.loft(&cup);
        let last = cup.len() - 1;
        form.dome(&cup[last], 3, |out| -0.0015 * smooth(0.8, 0.6, out));
        for (k, (x, y)) in [(-0.138, 0.100), (0.138, 0.100), (-0.138, -0.100), (0.138, -0.100)].into_iter().enumerate()
        {
            screw(form, x * 1.06, y * 1.07, 0.0022, 0.0030, k as f32 * 2.3);
        }
        // The paper, a little askew.
        form.at(at(0.232, 0.012, 0.0004) * Affine3A::from_rotation_z(0.018), |form| {
            form.skin(
                PAPER,
                Lay::Art {
                    corner: LABEL.0,
                    size: LABEL.1,
                    from: Vec2::new(-0.060, -0.0375),
                    to: Vec2::new(0.060, 0.0375),
                },
            );
            form.slab_cut(Vec3::new(0.120, 0.075, 0.0004), 0.002, 0.0001, 0.02);
        });
        // What the repairman turns.
        form.at(at(0.0, -0.215, 0.0), |form| {
            form.skin(
                PRINT,
                Lay::Art { corner: REAR.0, size: REAR.1, from: Vec2::new(-0.108, -0.009), to: Vec2::new(0.108, 0.009) },
            );
            form.slab_cut(Vec3::new(0.216, 0.018, 0.0030), 0.002, 0.0006, 0.009);
            for k in 0..4 {
                form.at(at(-0.081 + 0.054 * k as f32, -0.0020, 0.0015), |form| {
                    form.skin(PHENOLIC, Lay::Around);
                    form.fluted(&[(0.0044, 0.0), (0.0044, 0.0085), (0.0038, 0.0092), (0.0, 0.0092)], 60, |n, angle| {
                        if n < 2 { 1.0 - 0.08 * (0.5 + 0.5 * (angle * 15.0).cos()) } else { 1.0 }
                    });
                    form.skin(DARK, Lay::Grain(0));
                    form.at(at(0.0, 0.0, 0.0090), |form| form.slab(Vec3::new(0.0066, 0.0010, 0.0008), 0.0002, 0.0001));
                });
            }
        });
        // Where the aerial comes in.
        form.at(at(-0.215, 0.030, 0.0), |form| {
            form.skin(
                PRINT,
                Lay::Art {
                    corner: AERIAL.0,
                    size: AERIAL.1,
                    from: Vec2::new(-0.034, -0.0085),
                    to: Vec2::new(0.034, 0.0085),
                },
            );
            form.at(at(0.0, -0.0235, 0.0), |form| form.slab(Vec3::new(0.068, 0.017, 0.0016), 0.002, 0.0004));
            form.skin(PHENOLIC, Lay::Grain(0));
            form.slab_cut(Vec3::new(0.068, 0.026, 0.0080), 0.003, 0.0010, 0.007);
            for x in [-0.019, 0.019] {
                screw(form, x, 0.0, 0.0040, 0.0044, 0.5 + x * 30.0);
            }
        });
        // The hole for the cord.
        form.skin(RUBBER, Lay::Around);
        form.at(at(-0.225, -0.205, 0.0), |form| {
            form.turned(
                &[(0.0100, 0.0), (0.0100, 0.0018), (0.0088, 0.0034), (0.0062, 0.0038), (0.0046, 0.0026), (0.0042, 0.0)],
                24,
            );
        });
    });
    // What is seen through the slots: a black inside, a steel tray, and the valves' glow.
    form.skin(DARK, Lay::Grain(0));
    form.sheet(2, 2, |u, v| Vec3::new((0.5 - u) * 0.63, (v - 0.5) * 0.59, -0.095));
    for (x, wide) in [(-0.3125, 1.0), (0.3125, -1.0)] {
        form.sheet(1, 2, |u, v| Vec3::new(x, (v - 0.5) * 0.59, -0.095 - 0.1 * if wide > 0.0 { u } else { 1.0 - u }));
    }
    for (y, up) in [(-0.29, true), (0.29, false)] {
        form.sheet(2, 1, |u, v| Vec3::new((u - 0.5) * 0.63, y, -0.195 + 0.1 * if up { 1.0 - v } else { v }));
    }
    form.skin(STEEL, Lay::Grain(0));
    form.at(at(0.0, -0.185, -0.145), |form| form.slab(Vec3::new(0.58, 0.004, 0.090), 0.002, 0.001));
    let lie = Affine3A::from_rotation_x(-FRAC_PI_2);
    for (k, x) in [-0.24_f32, -0.165, -0.085, 0.02, 0.105, 0.175, 0.245].into_iter().enumerate() {
        let (high, r) = [
            (0.062, 0.0105),
            (0.085, 0.017),
            (0.055, 0.0100),
            (0.090, 0.019),
            (0.060, 0.0105),
            (0.056, 0.0105),
            (0.078, 0.015),
        ][k];
        for (base, more) in [(-0.183, 1.0), (0.120, 0.9)] {
            if base > 0.0 && k % 2 == 0 {
                continue;
            }
            form.at(at(x, base, -0.150) * lie, |form| {
                form.skin(PHENOLIC, Lay::Around);
                form.turned(&[(r * 1.1, 0.0), (r * 1.1, 0.012), (r * 0.9, 0.013)], 14);
                form.skin(VALVE, Lay::Around);
                let high = high * more;
                form.turned(
                    &[
                        (r * 0.85, 0.012),
                        (r, 0.020),
                        (r, high * 0.80),
                        (r * 0.80, high * 0.92),
                        (r * 0.35, high * 0.98),
                        (r * 0.12, high * 1.03),
                        (0.0, high * 1.04),
                    ],
                    14,
                );
                form.skin(FILAMENT, Lay::Around);
                form.turned(&[(r * 1.01, 0.021), (r * 1.015, 0.024), (r * 1.015, 0.030), (r * 1.01, 0.033)], 14);
                form.turned(&[(r * 1.01, high * 0.70), (r * 1.012, high * 0.715), (r * 1.01, high * 0.73)], 14);
            });
        }
    }
}

fn legs(form: &mut Form) {
    // The bottom, as who drops something sees it.
    let under = CY - HALF.y;
    form.skin(PLY, Lay::Grain(0));
    form.at(at(0.0, under - 0.0030, 0.0) * Affine3A::from_rotation_x(FRAC_PI_2), |form| {
        form.slab_cut(Vec3::new(0.600, 0.350, 0.0070), 0.004, 0.0008, 0.05);
        for (k, (x, y)) in [(-0.285, 0.16), (0.285, 0.16), (-0.285, -0.16), (0.285, -0.16), (0.0, 0.16), (0.0, -0.16)]
            .into_iter()
            .enumerate()
        {
            screw(form, x, y, 0.0032, 0.0034, k as f32);
        }
    });
    for (x, z) in [(-0.245_f32, 0.125_f32), (0.245, 0.125), (-0.245, -0.125), (0.245, -0.125)] {
        let top = Vec3::new(x, under - 0.0070, z);
        let foot = Vec3::new(x + x.signum() * 0.050, 0.0, z + z.signum() * 0.040);
        // The plate it is screwed to.
        form.skin(STEEL, Lay::Grain(0));
        form.at(at(x, under - 0.0082, z) * Affine3A::from_rotation_x(FRAC_PI_2), |form| {
            form.slab(Vec3::new(0.066, 0.066, 0.0030), 0.008, 0.0008);
            for (k, (a, b)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
                screw(form, a * 0.0255, b * 0.0255, 0.0015, 0.0030, k as f32 * 1.3 + x * 5.0);
            }
        });
        let long = top.distance(foot);
        // From the foot up, so that it is seen from outside.
        form.at(towards(foot, top - foot), |form| {
            form.skin(LEG, Lay::Across);
            let wood: Vec<(f32, f32)> = {
                let n = 9;
                let mut line = vec![(0.0118, 0.046)];
                line.extend((1..=n).map(|k| {
                    let t = k as f32 / n as f32;
                    (0.0118 + 0.0095 * t.powf(1.15), 0.046 + (long - 0.052) * t)
                }));
                line.extend([(0.0203, long - 0.0035), (0.0185, long - 0.0015)]);
                line
            };
            form.turned(&wood, 32);
            form.skin(SPUN, Lay::Around);
            form.turned(
                &[
                    (0.0086, 0.0065),
                    (0.0094, 0.0070),
                    (0.0097, 0.0085),
                    (0.0120, 0.0455),
                    (0.0122, 0.0470),
                    (0.0121, 0.0485),
                    (0.0116, 0.0490),
                ],
                32,
            );
            form.skin(RUBBER, Lay::Around);
            form.turned(&[(0.0, -0.0006), (0.0080, -0.0004), (0.0094, 0.0012), (0.0094, 0.0055), (0.0086, 0.0068)], 24);
        });
    }
}

fn aerial(form: &mut Form) {
    let up = Affine3A::from_rotation_x(-FRAC_PI_2);
    form.at(at(0.0, TOP, -0.04) * up, |form| {
        // Felt, a heavy foot, a gold line, and a dome.
        form.skin(RUBBER, Lay::Grain(0));
        form.at(at(0.0, 0.0, 0.0008), |form| form.slab(Vec3::new(0.128, 0.076, 0.0018), 0.036, 0.0004));
        let (turn, side) = (form.steps(10, 4), form.steps(5, 2));
        let shape =
            |inset: f32, z: f32| rounded(Vec2::new(0.067, 0.041) - inset, 0.0405 - inset, turn, [side, side], z);
        form.skin(BAKELITE, Lay::Around);
        form.loft(&[
            shape(0.0010, 0.0016),
            shape(0.0, 0.0026),
            shape(0.0, 0.0070),
            shape(0.0008, 0.0084),
            shape(0.0026, 0.0088),
        ]);
        form.skin(BRASS, Lay::Around);
        form.loft(&[shape(0.0020, 0.0086), shape(0.0018, 0.0098), shape(0.0026, 0.0108), shape(0.0042, 0.0110)]);
        form.skin(BAKELITE, Lay::Around);
        let mut dome = vec![shape(0.0036, 0.0106)];
        let n = form.steps(9, 4);
        for k in 0..=n {
            let angle = FRAC_PI_2 * k as f32 / n as f32;
            dome.push(shape(0.0044 + 0.022 * (1.0 - angle.cos()), 0.0112 + 0.0145 * angle.sin()));
        }
        form.loft(&dome);
        let last = dome.len() - 1;
        form.fill(&dome[last], 2);
        // The sockets.
        form.skin(BRASS, Lay::Around);
        for x in [-0.020, 0.020] {
            form.at(at(x, 0.0, 0.0245), |form| {
                form.turned(
                    &[(0.0115, 0.0), (0.0115, 0.0024), (0.0105, 0.0036), (0.0090, 0.0040), (0.0080, 0.0030)],
                    28,
                );
            });
        }
    });
    rod(form, ROD_LEFT, LEFT_WAY, 5);
    rod(form, ROD_RIGHT, RIGHT_WAY, 9);
    // The flat twin wire, over the edge and down the back.
    let path = through(
        &[
            Vec3::new(0.012, TOP + 0.0052, -0.074),
            Vec3::new(0.030, TOP + 0.0025, -0.105),
            Vec3::new(0.075, TOP + 0.0016, -0.155),
            Vec3::new(0.110, TOP + 0.0030, -0.194),
            Vec3::new(0.122, TOP - 0.0060, -0.2095),
            Vec3::new(0.134, TOP - 0.0600, -0.2085),
            Vec3::new(0.158, TOP - 0.1500, -0.2040),
            Vec3::new(0.200, TOP - 0.2150, -0.2120),
            Vec3::new(0.214, TOP - 0.2560, -0.2080),
            Vec3::new(0.215, TOP - 0.2740, -0.2040),
        ],
        form.steps(6, 3),
    );
    form.skin(RIBBON, Lay::Around);
    let flat: Vec<Vec2> = {
        // Two wires with a thin web between them.
        let mut line: Vec<Vec2> = Vec::new();
        for (x, from) in [(0.0040, -2.4), (-0.0040, 0.74)] {
            line.extend((0..7).map(|k| Vec2::new(x, 0.0) + Vec2::from_angle(from + 4.8 * k as f32 / 6.0) * 0.0011));
        }
        line
    };
    form.drawn(&path, &flat, |_| 1.0, Some(Vec3::new(0.0, 0.75, -0.66)));
}

fn cord(form: &mut Form) {
    let hole = Vec3::new(0.225, CY - 0.205, -0.194);
    let points = [
        hole + Vec3::new(0.0, 0.0, 0.010),
        hole + Vec3::new(0.0, -0.001, -0.012),
        hole + Vec3::new(0.004, -0.022, -0.030),
        Vec3::new(0.236, 0.200, -0.238),
        Vec3::new(0.243, 0.070, -0.250),
        Vec3::new(0.262, 0.012, -0.268),
        Vec3::new(0.310, 0.0036, -0.292),
        Vec3::new(0.385, 0.0034, -0.300),
        Vec3::new(0.455, 0.0034, -0.262),
        Vec3::new(0.520, 0.0034, -0.262),
        Vec3::new(0.575, 0.0036, -0.305),
        Vec3::new(0.622, 0.0080, -0.340),
    ];
    bits::cord(form, &points, 0.0033, CORD);
    // Its plug, lying on its side.
    bits::plug(form, Vec3::new(0.618, 0.0092, -0.3365), Vec3::new(0.80, 0.04, -0.60), BAKELITE);
}

/// The remote: a clicker, as wide and tall as this, with four keys at these heights.
const REMOTE_SIZE: Vec2 = Vec2::new(0.056, 0.124);
const REMOTE_ROWS: [f32; 4] = [0.0390, 0.0150, -0.0090, -0.0330];

/// The clicker that goes with it: cream over walnut, four spring keys. It lies about its middle, its keys towards +z and its
/// front end towards +y.
fn remote(form: &mut Form) {
    let half = REMOTE_SIZE / 2.0;
    let (turn, side) = (form.steps(9, 4), form.steps(8, 3));
    let shape = |inset: f32, z: f32| rounded(half - inset, 0.016 - inset.min(0.012), turn, [side, side], z);
    form.skin(WALNUT, Lay::Grain(1));
    let mut shell: Vec<Ring> = (0..=6)
        .map(|k| {
            let angle = FRAC_PI_2 * k as f32 / 6.0;
            shape(0.0075 * (1.0 - angle.sin()), -0.0130 + 0.0090 * (1.0 - angle.cos()))
        })
        .collect();
    let mut under = shell[0].clone();
    shell.extend([shape(0.0, 0.0040), shape(0.0004, 0.0048)]);
    form.loft(&shell);
    under.reverse();
    form.fill(&under, 2);
    form.skin(BRASS, Lay::Around);
    form.loft(&[
        shape(0.0006, 0.0044),
        shape(-0.0005, 0.0050),
        shape(-0.0005, 0.0062),
        shape(0.0006, 0.0068),
        shape(0.0016, 0.0068),
    ]);
    form.skin(PRINT, Lay::Art { corner: REMOTE.0, size: REMOTE.1, from: -half, to: half });
    let face = shape(0.0012, 0.0070);
    form.cushion(&face, form.steps(12, 4), |out| 0.0022 * (1.0 - out * out));
    for (k, y) in REMOTE_ROWS.into_iter().enumerate() {
        form.at(at(0.0, y, 0.0080), |form| {
            form.skin(BRASS, Lay::Around);
            form.slab(Vec3::new(0.0330, 0.0125, 0.0020), 0.0060, 0.0008);
            form.part(13 + k as u8, |form| {
                form.skin(BAKELITE, Lay::Grain(0));
                form.at(at(0.0, 0.0, 0.0030), |form| {
                    form.slab_cut(Vec3::new(0.0300, 0.0098, 0.0060), 0.0048, 0.0014, 0.003)
                });
            });
        });
    }
    // The end the click comes out of.
    form.skin(DARK, Lay::Grain(0));
    for k in 0..6 {
        form.at(at(-0.0125 + 0.005 * k as f32, half.y - 0.0004, -0.0020), |form| {
            form.slab(Vec3::new(0.0024, 0.0016, 0.0070), 0.0010, 0.0003);
        });
    }
}
