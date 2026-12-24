//! The WITTYTRON 2000, 1984: a black box full of the future, with a red number, twelve keys, three stripes, and a flap over
//! what one adjusts, on a rack in black ash.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Affine2, Affine3A, Vec2, Vec3};

use super::bits::{self, CHROME, DARK, OWN, PAPER, PLAIN, PRINT, RUBBER, ink, rod, screw};
use super::form::{Form, Lay, Ring, at, rounded, tube};
use super::skin::{self, Canvas, LEAF, SIDE, Texel, Wood, smooth};
use super::{Made, Part, SCREEN, Skin, Tube};

const ASH: u8 = 1;
const GRAINED: u8 = 2;

const CASE: u8 = OWN;
const GLOSS: u8 = OWN + 1;
const SILVER: u8 = OWN + 2;
const BACK: u8 = OWN + 3;
const RACK: u8 = OWN + 4;
const RED: u8 = OWN + 5;
const AMBER: u8 = OWN + 6;
const YELLOW: u8 = OWN + 7;
const LIT: u8 = OWN + 8;
const KEY: u8 = OWN + 9;
const GREY: u8 = OWN + 10;

const CY: f32 = 0.722;
const HALF: Vec2 = Vec2::new(0.300, 0.232);
const FRONT: f32 = 0.225;
const TOP: f32 = CY + HALF.y;
const ROD_LEFT: Vec3 = Vec3::new(-0.030, TOP + 0.004, -0.018);
const ROD_RIGHT: Vec3 = Vec3::new(0.030, TOP + 0.004, -0.018);
const LEFT_WAY: Vec3 = Vec3::new(-0.52, 0.85, -0.05);
const RIGHT_WAY: Vec3 = Vec3::new(0.80, 0.60, -0.05);

pub const PARTS: &[Part] = &[
    Part { name: "body", about: Vec3::ZERO, along: Vec3::Y, slides: 0.0 },
    Part { name: "power button", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.004 },
    Part { name: "channel keys", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.002 },
    Part { name: "volume keys", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.002 },
    Part { name: "flap", about: Vec3::new(0.0, CY - 0.226, FRONT), along: Vec3::X, slides: 0.0 },
    Part { name: "left rod", about: ROD_LEFT, along: Vec3::Z, slides: 0.0 },
    Part { name: "left rod, second", about: ROD_LEFT, along: LEFT_WAY, slides: 0.15 },
    Part { name: "left rod, third", about: ROD_LEFT, along: LEFT_WAY, slides: 0.29 },
    Part { name: "left rod, tip", about: ROD_LEFT, along: LEFT_WAY, slides: 0.42 },
    Part { name: "right rod", about: ROD_RIGHT, along: Vec3::Z, slides: 0.0 },
    Part { name: "right rod, second", about: ROD_RIGHT, along: RIGHT_WAY, slides: 0.15 },
    Part { name: "right rod, third", about: ROD_RIGHT, along: RIGHT_WAY, slides: 0.29 },
    Part { name: "right rod, tip", about: ROD_RIGHT, along: RIGHT_WAY, slides: 0.42 },
    Part { name: "remote keys", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.0015 },
];

const FASCIA: (Vec2, Vec2) = (Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.125));
const LABEL: (Vec2, Vec2) = (Vec2::new(0.0, 0.125), Vec2::new(0.5, 0.3125));
const REMOTE: (Vec2, Vec2) = (Vec2::new(0.6875, 0.125), Vec2::new(0.28125, 0.875));
const REAR: (Vec2, Vec2) = (Vec2::new(0.0, 0.4375), Vec2::new(0.5, 0.0625));

/// The strip under the picture.
const STRIP: Vec2 = Vec2::new(0.576, 0.072);
const REMOTE_SIZE: Vec2 = Vec2::new(0.0580, 0.1800);

/// The remote's keys: where, how large, their word, and what they are made of.
fn keys() -> Vec<(Vec2, Vec2, String, u8)> {
    let mut all = Vec::new();
    let small = Vec2::new(0.0105, 0.0070);
    all.push((Vec2::new(-0.0160, 0.0660), small, "POWER".into(), RED));
    all.push((Vec2::new(0.0, 0.0660), small, "MUTE".into(), KEY));
    all.push((Vec2::new(0.0160, 0.0660), small, "INPUT".into(), KEY));
    for k in 0..12 {
        let (x, y) = ((k % 3) as f32 - 1.0, (k / 3) as f32);
        let word = match k {
            9 => "-/--".into(),
            10 => "0".into(),
            11 => "LAST".into(),
            _ => (k + 1).to_string(),
        };
        all.push((Vec2::new(x * 0.0160, 0.0420 - y * 0.0150), small, word, GREY));
    }
    for (x, y, word) in
        [(-0.0160, -0.0240, "CH +"), (-0.0160, -0.0390, "CH -"), (0.0160, -0.0240, "VOL +"), (0.0160, -0.0390, "VOL -")]
    {
        all.push((Vec2::new(x, y), Vec2::new(0.0125, 0.0090), word.into(), KEY));
    }
    all
}

fn art() -> Canvas {
    let black = Vec3::new(0.030, 0.030, 0.032);
    let white = Vec3::new(0.62, 0.63, 0.64);
    let mut sheet = Canvas::paint(Vec2::splat(0.576), |uv| Texel {
        colour: black * (1.0 + 0.1 * skin::layers(uv, (30, 30), 3, 9)),
        rough: 0.45,
        ..Texel::default()
    });
    let stripes = [Vec3::new(0.55, 0.030, 0.018), Vec3::new(0.72, 0.17, 0.015), Vec3::new(0.80, 0.42, 0.030)];
    // The strip: words under the keys, and three stripes that run to the badge.
    let on = |x: f32, y: f32| FASCIA.0 + FASCIA.1 * Vec2::new(x / STRIP.x + 0.5, 0.5 - y / STRIP.y);
    for (x, word) in [(-0.268, "POWER"), (0.088, "CHANNEL"), (0.160, "VOLUME")] {
        sheet.words(word, on(x, -0.0215), 0.0082, 0.16, 0.0, ink(white, 0.0, 0.0));
    }
    sheet.words(
        "QUARTZ LOCK  111 CHANNEL PUN SYNTHESIZER",
        on(-0.140, -0.0215),
        0.0080,
        0.15,
        0.0,
        ink(white * 0.8, 0.0, 0.0),
    );
    for (k, stripe) in stripes.into_iter().enumerate() {
        let y = 0.0265 - 0.0032 * k as f32;
        let line = vec![on(-0.283, y) * SIDE as f32, on(0.283, y) * SIDE as f32];
        sheet.lines(&[line], Affine2::IDENTITY, 2.0, ink(stripe, 0.0, 0.0));
    }
    let (corner, size) = LABEL;
    sheet.over(corner, size, |p, t| {
        let hair = skin::hills(p * Vec2::new(3.0, 140.0), (4000, 4000), 5);
        t.colour = Vec3::splat(0.50 + 0.03 * hair);
        t.metal = 0.9;
        t.rough = 0.40 + 0.15 * hair;
    });
    for (text, y, high, heavy) in [
        ("WITTYTRON 2000", 0.16, 0.034, 0.20),
        ("COLOR MONITOR RECEIVER  WT-2000", 0.29, 0.0130, 0.16),
        ("AC 120V  60HZ  88W", 0.37, 0.0130, 0.16),
        ("WARNING: TO PREVENT FIRE OR SHOCK", 0.50, 0.0130, 0.16),
        ("DO NOT EXPOSE THIS SET TO RAIN,", 0.575, 0.0130, 0.16),
        ("MOISTURE, OR DRY HUMOR.", 0.650, 0.0130, 0.16),
        ("THE YEAR 2000 IS NOT INCLUDED.", 0.775, 0.0130, 0.16),
        ("SER. NO. 2000-0084", 0.870, 0.0130, 0.16),
    ] {
        sheet.words(text, corner + size * Vec2::new(0.5, y), high, heavy, 0.0, ink(black, 0.0, 0.0));
    }
    for (k, word) in ["VHF/UHF", "VIDEO IN", "AUDIO IN", "EARPHONE"].iter().enumerate() {
        sheet.words(
            word,
            REAR.0 + REAR.1 * Vec2::new((k as f32 + 0.5) / 4.0, 0.16),
            0.0135,
            0.17,
            0.0,
            ink(white, 0.0, 0.0),
        );
    }
    // The remote.
    let on = |p: Vec2| REMOTE.0 + REMOTE.1 * (Vec2::new(p.x, -p.y) / REMOTE_SIZE + 0.5);
    let edge = 0.0024;
    sheet.over(REMOTE.0, REMOTE.1, |_, t| {
        t.colour = Vec3::new(0.030, 0.030, 0.032);
        t.rough = 0.55;
    });
    for (k, stripe) in stripes.into_iter().enumerate() {
        let y = -0.0600 - 0.0026 * k as f32;
        let line = vec![on(Vec2::new(edge - 0.029, y)) * SIDE as f32, on(Vec2::new(0.029 - edge, y)) * SIDE as f32];
        sheet.lines(&[line], Affine2::IDENTITY, 3.0, ink(stripe, 0.0, 0.0));
    }
    sheet.words("WITTYTRON", on(Vec2::new(0.0, -0.0755)), 0.0220, 0.20, 0.0, ink(Vec3::splat(0.75), 0.0, 0.0));
    for (middle, half, word, _) in keys() {
        sheet.words(&word, on(middle + Vec2::Y * (half.y / 2.0 + 0.0024)), 0.0105, 0.17, 0.0, ink(white, 0.0, 0.0));
    }
    sheet
}

/// Moulded plastic with the fine leather grain every case then had, 0.05 m of it.
fn grained(seed: u32) -> Canvas {
    Canvas::paint(Vec2::splat(0.05), move |uv| {
        let bent = uv * 46.0
            + Vec2::new(skin::hills(uv * 46.0, (46, 46), seed), skin::hills(uv * 46.0, (46, 46), seed + 1)) * 0.35;
        // How near the edge between two pebbles is.
        let (mut one, mut two) = (9.0_f32, 9.0_f32);
        let cell = bent.floor();
        for k in 0..9 {
            let c = cell + Vec2::new((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0);
            let (x, y) = ((c.x as i32).rem_euclid(46), (c.y as i32).rem_euclid(46));
            let p = c + Vec2::new(skin::chance(x, y, seed + 2), skin::chance(x, y, seed + 3));
            let far = p.distance(bent);
            if far < one {
                (one, two) = (far, one);
            } else {
                two = two.min(far);
            }
        }
        let pebble = smooth(0.0, 0.32, two - one);
        let fine = skin::layers(uv, (200, 200), 2, seed + 5);
        Texel {
            colour: Vec3::splat(0.90 + 0.08 * pebble),
            rough: 0.62 - 0.16 * pebble + 0.10 * fine,
            high: 0.000_045 * pebble + 0.000_006 * fine,
            open: 0.75 + 0.25 * pebble,
            ..Texel::default()
        }
    })
}

pub(crate) fn made() -> Made {
    let ash =
        Wood { light: Vec3::splat(0.030), dark: Vec3::splat(0.0055), rings: 170.0, pores: 0.70, drawn: 0.70, seed: 41 };
    let new = Skin::new;
    Made {
        tube: Tube { grey: 0.0, lines: 1.0, deep: 0.010, green: 1.0 },
        skins: bits::skins([
            // CASE
            Skin { often: [20.0; 2], relief: 1.5, dust: 0.25, ..new(GRAINED, [0.062, 0.062, 0.066], [0.26, 0.62]) },
            // GLOSS
            Skin { coat: 1.0, coat_rough: 0.05, ..new(PLAIN, [0.022, 0.022, 0.024], [0.3, 0.5]) },
            // SILVER
            Skin { metal: 0.85, ..new(PLAIN, [0.50, 0.505, 0.52], [0.26, 0.48]) },
            // BACK
            Skin { often: [20.0; 2], dust: 0.5, ..new(GRAINED, [0.045, 0.045, 0.047], [0.40, 0.80]) },
            // RACK
            Skin {
                often: [1.0 / LEAF.x, 1.0 / LEAF.y],
                matched: 1.0,
                relief: 1.6,
                dust: 0.35,
                ..new(ASH, [1.8; 3], [0.28, 0.58])
            },
            // RED
            Skin { ..new(PLAIN, [0.46, 0.020, 0.014], [0.25, 0.45]) },
            // AMBER
            Skin { ..new(PLAIN, [0.62, 0.150, 0.014], [0.25, 0.45]) },
            // YELLOW
            Skin { ..new(PLAIN, [0.70, 0.36, 0.024], [0.25, 0.45]) },
            // LIT
            Skin { glow: [2.6, 0.07, 0.035], ..new(PLAIN, [0.30, 0.01, 0.01], [0.3, 0.4]) },
            // KEY
            Skin { ..new(PLAIN, [0.155, 0.157, 0.165], [0.28, 0.50]) },
            // GREY
            Skin { ..new(PLAIN, [0.230, 0.232, 0.235], [0.35, 0.58]) },
        ]),
        canvases: vec![art(), skin::wood(ash), grained(60), skin::plain(3), skin::brushed(5)],
        build,
        remote,
    }
}

fn build(form: &mut Form) {
    form.at(at(0.0, CY, 0.0), |form| {
        case(form);
        picture(form);
        fascia(form);
        side(form);
    });
    rack(form);
    for x in [-0.030, 0.030] {
        form.skin(GLOSS, Lay::Grain(0));
        form.at(at(x, TOP + 0.0010, -0.018) * Affine3A::from_rotation_x(-FRAC_PI_2), |form| {
            form.slab(Vec3::new(0.0260, 0.0260, 0.0060), 0.0060, 0.0014);
        });
    }
    rod(form, ROD_LEFT, LEFT_WAY, 5);
    rod(form, ROD_RIGHT, RIGHT_WAY, 9);
    let points = [
        Vec3::new(0.150, CY - 0.130, -0.225),
        Vec3::new(0.150, CY - 0.134, -0.255),
        Vec3::new(0.158, CY - 0.190, -0.285),
        Vec3::new(0.190, 0.36, -0.292),
        Vec3::new(0.225, 0.10, -0.290),
        Vec3::new(0.270, 0.0055, -0.300),
        Vec3::new(0.370, 0.0032, -0.330),
        Vec3::new(0.470, 0.0032, -0.300),
        Vec3::new(0.560, 0.0060, -0.325),
    ];
    bits::cord(form, &points, 0.0030, RUBBER);
    bits::plug(form, Vec3::new(0.556, 0.0092, -0.3235), Vec3::new(0.95, 0.03, -0.28), RUBBER);
}

fn case(form: &mut Form) {
    let turn = form.steps(5, 2);
    let sides = [form.steps(16, 4), form.steps(13, 4)];
    let ring =
        |inset: f32, z: f32| rounded(HALF - Vec2::splat(inset), (0.010 - inset * 0.5).max(0.002), turn, sides, z);
    form.skin(CASE, Lay::Grain(0));
    // The front frame, a seam, and the shell behind it.
    form.loft(&[
        ring(0.0040, 0.1490),
        ring(0.0010, 0.1492),
        ring(0.0, 0.1502),
        ring(0.0, 0.185),
        ring(0.0, FRONT - 0.0030),
        ring(0.0010, FRONT - 0.0010),
        ring(0.0030, FRONT),
        ring(0.0080, FRONT),
        ring(0.0088, FRONT - 0.0008),
        ring(0.0092, FRONT - 0.020),
    ]);
    form.skin(BACK, Lay::Grain(0));
    let mut shell: Vec<Ring> = vec![ring(0.0040, 0.1490), ring(0.0012, 0.1470), ring(0.0008, 0.1460)];
    shell.extend([
        ring(0.0008, 0.10),
        ring(0.0008, 0.05),
        ring(0.0008, 0.0),
        ring(0.0008, -0.0400),
        ring(0.0030, -0.0440),
    ]);
    shell.reverse();
    form.loft(&shell);
    // Behind, it grows narrower in one step and a slope.
    let slope = |t: f32, z: f32| -> Ring {
        let half = (HALF - 0.012).lerp(Vec2::new(0.170, 0.130), t);
        rounded(half, 0.014, turn, sides, z).into_iter().map(|p| p - Vec3::Y * 0.028 * t).collect()
    };
    let steps = form.steps(6, 2);
    let mut rings: Vec<Ring> =
        (0..=steps).map(|k| k as f32 / steps as f32).map(|t| slope(t, -0.0440 - 0.150 * t)).collect();
    rings.insert(0, ring(0.0030, -0.0440));
    rings.extend([slope(1.02, -0.1980), slope(1.04, -0.2250), slope(1.06, -0.2268), slope(1.10, -0.2275)]);
    rings.reverse();
    form.loft(&rings);
    let mut end = rings[0].clone();
    end.reverse();
    form.fill(&end, 4);
    // Slots over the slope's top, seen from above and behind: ribs that stand on it.
    let way = Vec3::new(0.0, -0.118, -0.150).normalize();
    for k in 0..26 {
        let x = (k as f32 - 12.5) * 0.0125;
        let middle = Vec3::new(x, 0.220 - 0.059, -0.0440 - 0.075);
        let place = Affine3A::from_rotation_translation(glam::Quat::from_rotation_arc(Vec3::Y, -way), middle);
        form.at(place, |form| {
            form.skin(DARK, Lay::Grain(1));
            form.slab(Vec3::new(0.0052, 0.120, 0.0030), 0.0020, 0.0004);
            form.skin(BACK, Lay::Grain(1));
            form.at(at(0.00625, 0.0, 0.0), |form| form.slab(Vec3::new(0.0052, 0.128, 0.0090), 0.0020, 0.0012));
        });
    }
}

fn picture(form: &mut Form) {
    let turn = form.steps(10, 4);
    let side = form.steps(20, 6);
    let outer = |inset: f32, z: f32| rounded(Vec2::new(0.2905, 0.1800) - inset, 0.003, turn, [side, side], z);
    let half = Vec2::new(0.2140, 0.1620);
    let glass = |grow: f32, z: f32| tube(half + grow, 0.026 + grow, Vec2::new(0.005, 0.004), turn, side, z);
    form.at(at(-0.0, 0.0435, 0.0), |form| {
        form.skin(GLOSS, Lay::Grain(0));
        let blend = |t: f32, z: f32| -> Ring {
            outer(0.0012, 0.0)
                .iter()
                .zip(&glass(0.0035, 0.0))
                .map(|(a, b)| a.lerp(*b, t).truncate().extend(z))
                .collect()
        };
        let mut rings = vec![
            outer(0.0, FRONT - 0.0200),
            outer(0.0, FRONT - 0.0022),
            outer(0.0012, FRONT - 0.0010),
            blend(0.55, FRONT - 0.0010),
            blend(0.58, FRONT - 0.0016),
        ];
        let steps = form.steps(7, 3);
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            rings.push(blend(0.58 + 0.42 * t, FRONT - 0.0016 - 0.0200 * t));
        }
        rings.push(glass(0.0010, FRONT - 0.030));
        form.loft(&rings);
        form.skin(SCREEN, Lay::Art { corner: Vec2::ZERO, size: Vec2::ONE, from: -half, to: half });
        let rows = form.steps(18, 6);
        form.dome(&glass(0.0012, FRONT - 0.0270), rows, |out| 0.0165 * (1.0 - out * out));
        // Speakers to both sides, as upright ribs.
        for side in [-1.0_f32, 1.0] {
            form.at(at(side * 0.2530, 0.0, FRONT - 0.0010), |form| {
                form.skin(DARK, Lay::Grain(1));
                form.slab(Vec3::new(0.0480, 0.3000, 0.0006), 0.0020, 0.0001);
                form.skin(CASE, Lay::Grain(1));
                for k in 0..10 {
                    form.at(at((k as f32 - 4.5) * 0.0050, 0.0, 0.0010), |form| {
                        form.slab_cut(Vec3::new(0.0030, 0.3020, 0.0042), 0.0008, 0.0008, 0.15);
                    });
                }
            });
        }
    });
}

fn fascia(form: &mut Form) {
    form.at(at(0.0, -0.1790, FRONT - 0.0030), |form| {
        let half = STRIP / 2.0;
        // The dark behind the joints around it.
        form.skin(DARK, Lay::Grain(0));
        form.at(at(0.0, 0.0, -0.0100), |form| form.slab(Vec3::new(0.584, 0.100, 0.0020), 0.0020, 0.0002));
        form.skin(PRINT, Lay::Art { corner: FASCIA.0, size: FASCIA.1, from: -half, to: half });
        form.slab_cut(Vec3::new(STRIP.x, STRIP.y, 0.0070), 0.0020, 0.0008, 0.012);
        form.part(1, |form| {
            form.skin(RED, Lay::Grain(0));
            form.at(at(-0.268, -0.0020, 0.0050), |form| {
                form.slab_cut(Vec3::new(0.0170, 0.0170, 0.0080), 0.0014, 0.0012, 0.004)
            });
        });
        form.skin(SILVER, Lay::Grain(0));
        bits::badge(form, "WITTYTRON", Vec3::new(-0.183, 0.0000, 0.0034), 0.0135, 0.0027, 0.0016, 0.0);
        bits::badge(form, "2000", Vec3::new(-0.076, 0.0000, 0.0034), 0.0135, 0.0014, 0.0012, 0.30);
        // The channel in red light, behind a dark window.
        form.at(at(0.018, -0.0010, 0.0036), |form| {
            form.skin(SILVER, Lay::Grain(0));
            form.slab(Vec3::new(0.0500, 0.0300, 0.0012), 0.0022, 0.0004);
            form.skin(GLOSS, Lay::Grain(0));
            form.slab(Vec3::new(0.0470, 0.0270, 0.0022), 0.0014, 0.0003);
            form.skin(LIT, Lay::Grain(0));
            // Seven bars to a number: 0 and 7.
            for (x, bars) in [(-0.0095, 0b111_1110_u8), (0.0095, 0b111_0000)] {
                let (w, h) = (0.0105, 0.0088);
                let bar = [
                    (0.0, h, true),
                    (w / 2.0, h / 2.0, false),
                    (w / 2.0, -h / 2.0, false),
                    (0.0, -h, true),
                    (-w / 2.0, -h / 2.0, false),
                    (-w / 2.0, h / 2.0, false),
                    (0.0, 0.0, true),
                ];
                for (k, (dx, dy, lies)) in bar.into_iter().enumerate() {
                    if bars & (0b100_0000 >> k) == 0 {
                        continue;
                    }
                    let size = if lies {
                        Vec3::new(w - 0.0022, 0.0015, 0.0003)
                    } else {
                        Vec3::new(0.0015, h - 0.0010, 0.0003)
                    };
                    form.at(at(x + dx + dy * 0.12, dy, 0.0011), |form| form.slab(size, 0.0004, 0.0001));
                }
            }
        });
        for (part, x) in [(2, 0.088), (3, 0.160)] {
            form.part(part, |form| {
                for side in [-1.0_f32, 1.0] {
                    form.at(at(x + side * 0.0145, -0.0020, 0.0048), |form| {
                        form.skin(KEY, Lay::Grain(0));
                        form.slab_cut(Vec3::new(0.0260, 0.0170, 0.0060), 0.0014, 0.0014, 0.004);
                        form.skin(SILVER, Lay::Grain(0));
                        let mark = |form: &mut Form, size: Vec3| {
                            form.at(at(0.0, 0.0, 0.0031), |form| form.slab(size, 0.0002, 0.0001))
                        };
                        mark(form, Vec3::new(0.0060, 0.0010, 0.0003));
                        if side > 0.0 {
                            mark(form, Vec3::new(0.0010, 0.0060, 0.0003));
                        }
                    });
                }
            });
        }
        // Where the remote is heard.
        form.skin(GLOSS, Lay::Around);
        form.at(at(0.250, -0.0010, 0.0034), |form| {
            form.turned(&[(0.0130, 0.0), (0.0128, 0.0012), (0.0110, 0.0022), (0.0060, 0.0032), (0.0, 0.0036)], 40)
        });
    });
    form.part(4, |form| {
        form.skin(CASE, Lay::Grain(0));
        form.at(at(0.0, -0.2205, FRONT - 0.0035), |form| {
            form.slab_cut(Vec3::new(0.5700, 0.0095, 0.0080), 0.0012, 0.0008, 0.02)
        });
    });
}

fn side(form: &mut Form) {
    // The label and the sockets, on the flat end behind.
    form.at(at(0.0, -0.028, -0.2275) * Affine3A::from_rotation_y(PI), |form| {
        form.skin(
            PAPER,
            Lay::Art { corner: LABEL.0, size: LABEL.1, from: Vec2::new(-0.060, -0.0375), to: Vec2::new(0.060, 0.0375) },
        );
        form.at(at(-0.070, 0.062, 0.0003), |form| form.slab_cut(Vec3::new(0.120, 0.075, 0.0006), 0.0015, 0.0001, 0.02));
        form.at(at(0.055, -0.045, 0.0), |form| {
            let half = Vec2::new(0.080, 0.010);
            form.skin(PRINT, Lay::Art { corner: REAR.0, size: REAR.1, from: -half, to: half });
            form.slab_cut(Vec3::new(0.160, 0.020, 0.0016), 0.0010, 0.0003, 0.01);
        });
        for (k, x) in [-0.005, 0.035, 0.075, 0.115].into_iter().enumerate() {
            form.at(at(x, -0.066, 0.0), |form| {
                form.skin(CHROME, Lay::Around);
                form.turned(
                    &[
                        (0.0068, 0.0),
                        (0.0068, 0.0016),
                        (0.0050, 0.0022),
                        (0.0046, 0.0022),
                        (0.0046, 0.0080),
                        (0.0042, 0.0084),
                        (0.0036, 0.0080),
                        (0.0036, 0.0010),
                    ],
                    26,
                );
                form.skin([RUBBER, YELLOW, RED, RUBBER][k], Lay::Around);
                form.turned(&[(0.0037, 0.0050), (0.0010, 0.0050), (0.0010, 0.0010)], 18);
            });
        }
        for (k, (x, y)) in [(-0.150, 0.108), (0.150, 0.108), (-0.150, -0.108), (0.150, -0.108)].into_iter().enumerate()
        {
            screw(form, x, y, 0.0, 0.0034, k as f32 * 1.7);
        }
    });
    form.skin(RUBBER, Lay::Around);
    form.at(at(0.150, -0.130, -0.2250) * Affine3A::from_rotation_y(PI), |form| {
        form.turned(&[(0.0080, 0.0), (0.0080, 0.0040), (0.0060, 0.0050), (0.0050, 0.0280), (0.0034, 0.0290)], 20);
    });
    form.skin(RUBBER, Lay::Around);
    for (x, z) in [(-0.25, 0.18), (0.25, 0.18), (-0.25, 0.0), (0.25, 0.0)] {
        form.at(at(x, -HALF.y, z) * Affine3A::from_rotation_x(FRAC_PI_2), |form| {
            form.turned(&[(0.013, -0.001), (0.0125, 0.0050), (0.0110, 0.0060), (0.0, 0.0060)], 20);
        });
    }
}

fn rack(form: &mut Form) {
    let top = CY - HALF.y - 0.0060;
    let board = |form: &mut Form, y: f32, wide: f32| {
        form.skin(RACK, Lay::Grain(0));
        form.at(at(0.0, y - 0.0100, -0.010) * Affine3A::from_rotation_x(-FRAC_PI_2), |form| {
            form.slab_cut(Vec3::new(wide, 0.440, 0.0200), 0.0020, 0.0008, 0.04);
        });
    };
    board(form, top, 0.700);
    board(form, top - 0.170, 0.660);
    board(form, 0.085, 0.660);
    for x in [-0.340, 0.340] {
        form.skin(RACK, Lay::Grain(1));
        form.at(at(x, (top - 0.020 + 0.030) / 2.0, -0.010) * Affine3A::from_rotation_y(FRAC_PI_2), |form| {
            form.slab_cut(Vec3::new(0.440, top - 0.050, 0.0200), 0.0020, 0.0008, 0.05);
        });
        form.skin(RUBBER, Lay::Around);
        for z in [-0.18, 0.16] {
            form.at(at(x, 0.0, z) * Affine3A::from_rotation_x(-FRAC_PI_2), |form| {
                form.turned(
                    &[
                        (0.0, 0.0),
                        (0.0130, 0.0),
                        (0.0140, 0.0020),
                        (0.0140, 0.0240),
                        (0.0060, 0.0260),
                        (0.0060, 0.0320),
                    ],
                    24,
                );
            });
        }
    }
    // The rack's back, for the lower half alone.
    form.skin(RACK, Lay::Grain(0));
    form.at(at(0.0, 0.175, -0.224), |form| form.slab_cut(Vec3::new(0.662, 0.220, 0.0040), 0.001, 0.0004, 0.06));
}

fn remote(form: &mut Form) {
    let half = REMOTE_SIZE / 2.0;
    form.skin(CASE, Lay::Grain(1));
    form.at(at(0.0, 0.0, -0.0010), |form| {
        form.slab_cut(Vec3::new(REMOTE_SIZE.x + 0.0030, REMOTE_SIZE.y + 0.0030, 0.0200), 0.0050, 0.0024, 0.01)
    });
    form.skin(PRINT, Lay::Art { corner: REMOTE.0, size: REMOTE.1, from: -half, to: half });
    form.at(at(0.0, 0.0, 0.0088), |form| {
        form.slab_cut(Vec3::new(REMOTE_SIZE.x - 0.0020, REMOTE_SIZE.y - 0.0020, 0.0012), 0.0030, 0.0003, 0.006)
    });
    form.part(13, |form| {
        for (middle, size, _, skin) in keys() {
            form.skin(skin, Lay::Grain(0));
            form.at(at(middle.x, middle.y - 0.0010, 0.0108), |form| {
                form.slab_cut(Vec3::new(size.x, size.y, 0.0034), 0.0010, 0.0009, 0.004)
            });
        }
    });
    form.skin(GLOSS, Lay::Grain(0));
    form.at(at(0.0, half.y + 0.0010, 0.0010), |form| form.slab(Vec3::new(0.0400, 0.0040, 0.0120), 0.0020, 0.0010));
    // The lid over its batteries.
    form.skin(CASE, Lay::Grain(1));
    form.at(at(0.0, -0.040, -0.0110), |form| form.slab_cut(Vec3::new(0.0440, 0.0720, 0.0012), 0.0020, 0.0005, 0.01));
    for k in 0..5 {
        form.at(at(0.0, -0.0120 - 0.0022 * k as f32, -0.0118), |form| {
            form.slab(Vec3::new(0.0180, 0.0010, 0.0010), 0.0004, 0.0003)
        });
    }
    let _ = AMBER;
}
