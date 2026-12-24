//! The WittyTone De Luxe, 1974: a wide case in printed walnut on a chrome stand with castors, two big dials beside the
//! picture, and sliders for what never quite looked right.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Affine2, Affine3A, Vec2, Vec3};

use super::bits::{
    self, ART, BRUSHED, CHROME, DARK, OWN, PAPER, PLAIN, PRINT, RUBBER, STEEL, ink, on_ring, rod, screw, tick,
};
use super::form::{Form, Lay, Ring, at, rounded, through, tube};
use super::skin::{self, Canvas, LEAF, SIDE, Texel, Wood, smooth};
use super::{Made, Part, SCREEN, Skin, Tube};

const PRINTED: u8 = 1;

const CASE: u8 = OWN;
const BLACK: u8 = OWN + 1;
const SILVER: u8 = OWN + 2;
const ABS: u8 = OWN + 3;
const LENS: u8 = OWN + 4;
const RIBBON: u8 = OWN + 5;
const ORANGE: u8 = OWN + 6;
const GRAPHITE: u8 = OWN + 7;

/// The case: how high its middle is, half its size, and half how deep it is.
const CY: f32 = 0.695;
const HALF: Vec2 = Vec2::new(0.345, 0.232);
const FRONT: f32 = 0.215;
const TOP: f32 = CY + HALF.y;
/// Where the column with the dials is, from the middle.
const COLUMN: f32 = 0.2475;
const VHF: f32 = 0.135;
const UHF: f32 = 0.008;
const ROD_LEFT: Vec3 = Vec3::new(-0.018, TOP + 0.020, -0.13);
const ROD_RIGHT: Vec3 = Vec3::new(0.018, TOP + 0.020, -0.13);
const LEFT_WAY: Vec3 = Vec3::new(-0.72, 0.68, -0.08);
const RIGHT_WAY: Vec3 = Vec3::new(0.60, 0.79, -0.04);

pub const PARTS: &[Part] = &[
    Part { name: "body", about: Vec3::ZERO, along: Vec3::Y, slides: 0.0 },
    Part { name: "channel knob", about: Vec3::new(COLUMN, CY + VHF, FRONT), along: Vec3::Z, slides: 0.0 },
    Part { name: "UHF knob", about: Vec3::new(COLUMN, CY + UHF, FRONT), along: Vec3::Z, slides: 0.0 },
    Part { name: "volume slider", about: Vec3::ZERO, along: Vec3::X, slides: 0.05 },
    Part { name: "tint slider", about: Vec3::ZERO, along: Vec3::X, slides: 0.05 },
    Part { name: "left rod", about: ROD_LEFT, along: Vec3::Z, slides: 0.0 },
    Part { name: "left rod, second", about: ROD_LEFT, along: LEFT_WAY, slides: 0.15 },
    Part { name: "left rod, third", about: ROD_LEFT, along: LEFT_WAY, slides: 0.29 },
    Part { name: "left rod, tip", about: ROD_LEFT, along: LEFT_WAY, slides: 0.42 },
    Part { name: "right rod", about: ROD_RIGHT, along: Vec3::Z, slides: 0.0 },
    Part { name: "right rod, second", about: ROD_RIGHT, along: RIGHT_WAY, slides: 0.15 },
    Part { name: "right rod, third", about: ROD_RIGHT, along: RIGHT_WAY, slides: 0.29 },
    Part { name: "right rod, tip", about: ROD_RIGHT, along: RIGHT_WAY, slides: 0.42 },
    Part { name: "color slider", about: Vec3::ZERO, along: Vec3::X, slides: 0.05 },
    Part { name: "power button", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.004 },
    Part { name: "button 1", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.003 },
    Part { name: "button 2", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.003 },
    Part { name: "button 3", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.003 },
];

// The art sheet.
const DIAL_V: (Vec2, Vec2) = (Vec2::new(0.0, 0.0), Vec2::new(0.5, 0.5));
const DIAL_U: (Vec2, Vec2) = (Vec2::new(0.5, 0.0), Vec2::new(0.5, 0.5));
const LABEL: (Vec2, Vec2) = (Vec2::new(0.0, 0.5), Vec2::new(0.5, 0.3125));
const SLIDES: (Vec2, Vec2) = (Vec2::new(0.5, 0.5), Vec2::new(0.3125, 0.3125));
const REMOTE: (Vec2, Vec2) = (Vec2::new(0.8125, 0.5), Vec2::new(0.1875, 0.5));
const REAR: (Vec2, Vec2) = (Vec2::new(0.0, 0.8125), Vec2::new(0.75, 0.0625));

fn art() -> Canvas {
    let black = Vec3::new(0.012, 0.011, 0.010);
    let white = Vec3::new(0.80, 0.78, 0.72);
    let mut sheet = Canvas::paint(Vec2::splat(0.23), |uv| Texel {
        colour: black * (1.0 + 0.2 * skin::layers(uv, (20, 20), 3, 9)),
        rough: 0.5,
        ..Texel::default()
    });
    // Black dials with a silver ring at the edge and white numbers.
    for ring in [DIAL_V, DIAL_U] {
        sheet.over(ring.0, ring.1, |p, t| {
            let r = p.length();
            let silver = smooth(0.90, 0.91, r) * smooth(1.0, 0.99, r);
            t.colour = t.colour.lerp(Vec3::splat(0.62), silver);
            t.metal = silver;
            t.rough = 0.35;
        });
    }
    for k in 0..12 {
        let angle = TAU * k as f32 / 13.0;
        sheet.words(&(k + 2).to_string(), on_ring(DIAL_V, 0.745, angle), 0.046, 0.17, angle, ink(white, 0.0, 0.0));
    }
    let angle = TAU * 12.0 / 13.0;
    sheet.words("U", on_ring(DIAL_V, 0.745, angle), 0.046, 0.17, angle, ink(Vec3::new(0.85, 0.28, 0.05), 0.0, 0.0));
    for k in 0..36 {
        let angle = TAU * k as f32 / 36.0;
        if k % 4 == 0 {
            sheet.words(
                &(14 + k * 2 - k / 6).to_string(),
                on_ring(DIAL_U, 0.73, angle),
                0.036,
                0.17,
                angle,
                ink(white, 0.0, 0.0),
            );
        }
        tick(&mut sheet, DIAL_U, angle, (if k % 4 == 0 { 0.82 } else { 0.85 }, 0.89), 1.0, ink(white, 0.0, 0.0));
    }

    // Brushed silver round the sliders.
    let (corner, size) = SLIDES;
    sheet.over(corner, size, |p, t| {
        let hair = skin::hills(p * Vec2::new(4.0, 170.0), (4000, 4000), 3);
        t.colour = Vec3::splat(0.60 + 0.04 * hair);
        t.metal = 1.0;
        t.rough = 0.42 + 0.2 * hair;
    });
    for (k, word) in ["VOLUME", "COLOR", "TINT"].iter().enumerate() {
        let y = SLIDE_ROWS[k] + 0.0125;
        sheet.words(word, corner + size * Vec2::new(0.5, 0.5 - y / 0.120), 0.0150, 0.16, 0.0, ink(black, 0.0, 0.0));
    }

    let (corner, size) = LABEL;
    sheet.over(corner, size, |p, t| {
        let old = skin::layers(p * 0.5 + 0.5, (5, 5), 4, 121);
        t.colour = Vec3::new(0.68, 0.66, 0.58) * (1.0 + 0.10 * old);
        t.rough = 0.9;
        let edge = (Vec2::new(1.6, 1.0) - p.abs()).min_element();
        t.colour = t.colour.lerp(Vec3::splat(0.03), smooth(0.012, 0.006, (edge - 0.07).abs()) * 0.8);
    });
    for (text, y, high, heavy) in [
        ("WITTYTONE DE LUXE", 0.17, 0.028, 0.19),
        ("COLOR TELEVISION RECEIVER", 0.285, 0.0125, 0.15),
        ("MODEL WT-74    120V  60HZ  210W", 0.360, 0.0125, 0.15),
        ("CAUTION: SHOCKING PUNS INSIDE.", 0.485, 0.0125, 0.17),
        ("NO SERVICEABLE JOKES. REFER ALL", 0.555, 0.0125, 0.15),
        ("GROANING TO QUALIFIED PERSONNEL.", 0.625, 0.0125, 0.15),
        ("THIS SET COMPLIES WITH COMMON", 0.745, 0.0125, 0.15),
        ("SENSE WHERE APPLICABLE.  NO. 0074", 0.815, 0.0125, 0.15),
    ] {
        sheet.words(text, corner + size * Vec2::new(0.5, y), high, heavy, 0.0, ink(Vec3::splat(0.03), 0.0, 0.0));
    }
    let (corner, size) = REAR;
    for (k, word) in ["VHF 300~", "UHF 300~", "V HOLD", "H HOLD"].iter().enumerate() {
        let at = corner + size * Vec2::new((k as f32 + 0.5) / 4.0, 0.2);
        sheet.words(word, at, 0.0135, 0.17, 0.0, ink(white * 0.8, 0.0, 0.0));
    }
    // The remote's front: brushed, with its words.
    let (corner, size) = REMOTE;
    sheet.over(corner, size, |p, t| {
        let hair = skin::hills(p * Vec2::new(230.0, 4.0), (4000, 4000), 3);
        t.colour = Vec3::splat(0.60 + 0.04 * hair);
        t.metal = 1.0;
        t.rough = 0.42 + 0.2 * hair;
    });
    for (k, word) in ["CH UP", "CH DOWN", "VOL ON"].iter().enumerate() {
        let y = REMOTE_ROWS[k] + 0.0158;
        sheet.words(
            word,
            corner + size * Vec2::new(0.5, 0.5 - y / REMOTE_SIZE.y),
            0.0125,
            0.17,
            0.0,
            ink(black, 0.0, 0.0),
        );
    }
    sheet.words(
        "WITTYTONE",
        corner + size * Vec2::new(0.5, 0.5 - 0.055 / REMOTE_SIZE.y),
        0.0150,
        0.24,
        0.0,
        ink(black, 0.0, 0.0),
    );
    let line = |y: f32| {
        vec![(corner + size * Vec2::new(0.12, y)) * SIDE as f32, (corner + size * Vec2::new(0.88, y)) * SIDE as f32]
    };
    sheet.lines(&[line(0.125)], Affine2::IDENTITY, 1.2, ink(Vec3::new(0.70, 0.20, 0.03), 0.0, 0.0));
    sheet
}

const SLIDE_ROWS: [f32; 3] = [0.031, -0.005, -0.041];

pub(crate) fn made() -> Made {
    let printed = Wood {
        light: Vec3::new(0.300, 0.150, 0.066),
        dark: Vec3::new(0.072, 0.031, 0.015),
        rings: 96.0,
        pores: 0.65,
        drawn: 0.80,
        seed: 29,
    };
    let new = Skin::new;
    Made {
        tube: Tube { grey: 0.0, lines: 1.0, deep: 0.011, green: 0.0 },
        skins: bits::skins([
            // CASE: a printed film, a little too smooth and even
            Skin {
                often: [1.0 / LEAF.x, 1.0 / LEAF.y],
                matched: 1.0,
                relief: 0.25,
                coat: 0.45,
                coat_rough: 0.30,
                worn: 0.35,
                dust: 0.3,
                ..new(PRINTED, [1.0; 3], [0.45, 0.7])
            },
            // BLACK
            Skin { dust: 0.2, ..new(PLAIN, [0.013, 0.0125, 0.012], [0.22, 0.48]) },
            // SILVER
            Skin { metal: 1.0, often: [7.0; 2], ..new(BRUSHED, [0.70, 0.69, 0.67], [0.18, 0.46]) },
            // ABS
            Skin { dust: 0.4, relief: 3.0, ..new(PLAIN, [0.022, 0.018, 0.015], [0.42, 0.68]) },
            // LENS
            Skin {
                coat: 1.0,
                coat_rough: 0.03,
                glow: [0.50, 0.27, 0.09],
                ..new(PLAIN, [0.35, 0.22, 0.10], [0.3, 0.5])
            },
            // RIBBON
            Skin { dust: 0.3, ..new(PLAIN, [0.23, 0.115, 0.055], [0.25, 0.5]) },
            // ORANGE
            Skin { ..new(PLAIN, [0.62, 0.150, 0.022], [0.25, 0.45]) },
            // GRAPHITE
            Skin { dust: 0.2, ..new(PLAIN, [0.045, 0.043, 0.042], [0.30, 0.52]) },
        ]),
        canvases: vec![art(), skin::wood(printed), skin::board(21), skin::plain(3), skin::brushed(5)],
        build,
        remote,
    }
}

fn build(form: &mut Form) {
    form.at(at(0.0, CY, 0.0), |form| {
        case(form);
        picture(form);
        column(form);
        back(form);
    });
    stand(form);
    aerial(form);
    let points = [
        Vec3::new(-0.20, CY - 0.150, -0.235),
        Vec3::new(-0.20, CY - 0.155, -0.262),
        Vec3::new(-0.205, CY - 0.200, -0.285),
        Vec3::new(-0.225, 0.30, -0.290),
        Vec3::new(-0.245, 0.06, -0.292),
        Vec3::new(-0.290, 0.0045, -0.315),
        Vec3::new(-0.380, 0.0034, -0.325),
        Vec3::new(-0.470, 0.0034, -0.290),
        Vec3::new(-0.560, 0.0060, -0.310),
    ];
    bits::cord(form, &points, 0.0032, RUBBER);
    bits::plug(form, Vec3::new(-0.556, 0.0092, -0.309), Vec3::new(-0.97, 0.03, -0.22), RUBBER);
}

fn case(form: &mut Form) {
    let turn = form.steps(4, 2);
    let sides = [form.steps(18, 4), form.steps(14, 4)];
    let ring = |inset: f32, z: f32| rounded(HALF - Vec2::splat(inset), (0.009 - inset).max(0.002), turn, sides, z);
    form.skin(CASE, Lay::Around);
    let mut rings: Vec<Ring> = vec![
        ring(0.012, -0.170),
        ring(0.012, -0.1845),
        ring(0.0112, -0.1855),
        ring(0.0018, -0.1855),
        ring(0.0, -0.1840),
    ];
    let deep = form.steps(11, 3);
    for k in 1..=deep {
        rings.push(ring(0.0, -0.1840 + (FRONT + 0.1840 - 0.0015) * k as f32 / deep as f32));
    }
    rings.extend([ring(0.0005, FRONT - 0.0004), ring(0.0016, FRONT)]);
    for ring in &mut rings {
        ring.rotate_left(3 * (turn + 1) + sides[1] - 1 + sides[0] - 1 + sides[0] / 2 - 1);
    }
    form.loft(&rings);
    // A bright angle all round the front.
    form.skin(CHROME, Lay::Around);
    form.loft(&[
        ring(0.0014, FRONT - 0.002),
        ring(0.0014, FRONT + 0.0022),
        ring(0.0022, FRONT + 0.0032),
        ring(0.0062, FRONT + 0.0032),
        ring(0.0072, FRONT + 0.0022),
        ring(0.0074, FRONT - 0.006),
    ]);
}

fn picture(form: &mut Form) {
    let turn = form.steps(10, 4);
    let side = form.steps(20, 6);
    let middle = at(-0.0845, 0.0, 0.0);
    let outer = |inset: f32, z: f32| rounded(Vec2::new(0.2535, 0.2245) - inset, 0.004, turn, [side, side], z);
    let half = Vec2::new(0.2330, 0.1790);
    let glass = |grow: f32, z: f32| tube(half + grow, 0.040 + grow, Vec2::new(0.008, 0.006), turn, side, z);
    form.at(middle, |form| {
        // A black mask that falls in steps to the tube.
        form.skin(BLACK, Lay::Grain(0));
        let blend = |t: f32, z: f32| -> Ring {
            outer(0.001, 0.0).iter().zip(&glass(0.004, 0.0)).map(|(a, b)| a.lerp(*b, t).truncate().extend(z)).collect()
        };
        let mut rings = vec![outer(0.0, FRONT - 0.010), outer(0.0, FRONT - 0.0012), outer(0.001, FRONT - 0.0004)];
        rings.extend([
            blend(0.12, FRONT - 0.0004),
            blend(0.16, FRONT - 0.0012),
            blend(0.19, FRONT - 0.0050),
            blend(0.24, FRONT - 0.0060),
        ]);
        let steps = form.steps(9, 3);
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            rings.push(blend(0.24 + 0.76 * t, FRONT - 0.0060 - 0.0230 * t.powf(1.4)));
        }
        rings.push(glass(0.0010, FRONT - 0.034));
        form.loft(&rings);
        // A thin silver line in its step.
        form.skin(CHROME, Lay::Around);
        form.loft(&[
            blend(0.185, FRONT - 0.0056),
            blend(0.185, FRONT - 0.0034),
            blend(0.195, FRONT - 0.0028),
            blend(0.212, FRONT - 0.0034),
            blend(0.214, FRONT - 0.0056),
        ]);
        form.skin(SCREEN, Lay::Art { corner: Vec2::ZERO, size: Vec2::ONE, from: -half, to: half });
        let rows = form.steps(18, 6);
        form.dome(&glass(0.0012, FRONT - 0.0325), rows, |out| 0.022 * (1.0 - out * out));
        // The name, under the picture.
        form.skin(CHROME, Lay::Grain(0));
        bits::badge(form, "WITTYTONE", Vec3::new(-0.030, -0.2078, FRONT - 0.0006), 0.0098, 0.0020, 0.0016, 0.18);
        bits::badge(form, "DE LUXE", Vec3::new(0.052, -0.2086, FRONT - 0.0006), 0.0060, 0.0010, 0.0010, 0.18);
    });
}

fn dial(form: &mut Form, art: (Vec2, Vec2), r: f32, part: u8) {
    form.skin(PRINT, Lay::Art { corner: art.0, size: art.1, from: Vec2::splat(-r), to: Vec2::splat(r) });
    form.turned(&[(r, 0.0), (r, 0.0030), (r * 0.985, 0.0040), (r * 0.55, 0.0046), (0.010, 0.0046)], 72);
    form.part(part, |form| {
        // A broad skirt, ribbed, with a bar across to take hold of.
        form.skin(BLACK, Lay::Around);
        let s = r * 0.52;
        form.fluted(
            &[(s, 0.0050), (s, 0.0110), (s * 0.96, 0.0122), (s * 0.90, 0.0126), (s * 0.86, 0.0124)],
            240,
            |n, angle| if n < 3 { 1.0 - 0.030 * (0.5 + 0.5 * (angle * 40.0).cos()) } else { 1.0 },
        );
        form.skin(SILVER, Lay::Around);
        form.turned(&[(s * 0.86, 0.0118), (s * 0.84, 0.0130), (s * 0.80, 0.0132), (0.0, 0.0132)], 56);
        form.skin(BLACK, Lay::Grain(1));
        form.at(at(0.0, 0.0, 0.0200), |form| {
            form.slab_cut(Vec3::new(s * 0.44, s * 1.72, 0.0170), s * 0.18, 0.0022, 0.008)
        });
        form.skin(ORANGE, Lay::Grain(1));
        form.at(at(0.0, s * 0.52, 0.0286), |form| form.slab(Vec3::new(0.0018, s * 0.52, 0.0008), 0.0006, 0.0002));
    });
}

fn column(form: &mut Form) {
    // Graphite panel, let in a little.
    form.skin(GRAPHITE, Lay::Grain(0));
    form.at(at(COLUMN + 0.0025, 0.0, FRONT - 0.0080), |form| {
        form.slab_cut(Vec3::new(0.1690, 0.4490, 0.0120), 0.003, 0.0012, 0.016)
    });
    let face = FRONT - 0.0020;
    form.at(at(COLUMN, VHF, face), |form| dial(form, DIAL_V, 0.0560, 1));
    form.at(at(COLUMN, UHF, face), |form| dial(form, DIAL_U, 0.0560, 2));
    // A small lit window over each dial, for its number.
    for y in [VHF, UHF] {
        form.at(at(COLUMN, y + 0.0605, face), |form| {
            form.skin(CHROME, Lay::Grain(0));
            form.slab(Vec3::new(0.0135, 0.0060, 0.0030), 0.0028, 0.0008);
            form.skin(LENS, Lay::Grain(0));
            form.slab(Vec3::new(0.0105, 0.0032, 0.0040), 0.0015, 0.0006);
        });
    }
    form.at(at(COLUMN, -0.1130, face), |form| {
        let half = Vec2::new(0.060, 0.060);
        form.skin(PRINT, Lay::Art { corner: SLIDES.0, size: SLIDES.1, from: -half, to: half });
        form.slab_cut(Vec3::new(half.x * 2.0, half.y * 2.0, 0.0024), 0.002, 0.0005, 0.012);
        for (k, y) in SLIDE_ROWS.into_iter().enumerate() {
            form.at(at(0.0, y, 0.0012), |form| {
                form.skin(DARK, Lay::Grain(0));
                form.slab(Vec3::new(0.090, 0.0030, 0.0004), 0.0014, 0.0001);
                form.part([3, 13, 4][k], |form| {
                    form.at(at([-0.018, 0.006, 0.014][k], 0.0, 0.0052), |form| {
                        form.skin(BLACK, Lay::Grain(1));
                        form.slab_cut(Vec3::new(0.0100, 0.0125, 0.0100), 0.0012, 0.0010, 0.003);
                        form.skin(ORANGE, Lay::Grain(1));
                        form.at(at(0.0, 0.0, 0.0050), |form| {
                            form.slab(Vec3::new(0.0012, 0.0122, 0.0006), 0.0002, 0.0002)
                        });
                    });
                });
            });
        }
    });
    // Slots for the sound, and the switch.
    form.at(at(COLUMN - 0.0100, -0.1990, face + 0.0001), |form| {
        form.skin(DARK, Lay::Grain(0));
        for k in 0..5 {
            form.at(at(0.0, 0.0140 - 0.0062 * k as f32, 0.0), |form| {
                form.slab(Vec3::new(0.0960, 0.0030, 0.0006), 0.0014, 0.0002)
            });
        }
        form.skin(GRAPHITE, Lay::Grain(0));
        for k in 0..6 {
            form.at(at(0.0, 0.0171 - 0.0062 * k as f32, 0.0006), |form| {
                form.slab(Vec3::new(0.0980, 0.0022, 0.0030), 0.0010, 0.0008)
            });
        }
    });
    form.part(14, |form| {
        form.skin(CHROME, Lay::Grain(0));
        form.at(at(COLUMN + 0.0590, -0.1990, face + 0.0030), |form| {
            form.slab_cut(Vec3::new(0.0170, 0.0220, 0.0090), 0.0020, 0.0016, 0.004)
        });
    });
}

fn back(form: &mut Form) {
    form.at(at(0.0, 0.0, -0.1780) * Affine3A::from_rotation_y(PI), |form| {
        // A moulded back, ribbed with slots, that steps out over the tube.
        form.skin(ABS, Lay::Grain(0));
        form.pierced(Vec2::new(0.664, 0.438), 20, 40, 0.0060, |x, y| {
            let row = (3..9).contains(&y) || (31..37).contains(&y);
            (row && (2..18).contains(&x)).then_some(Vec2::new(0.0125, 0.0026))
        });
        let (turn, side) = (form.steps(7, 3), form.steps(10, 3));
        let shape = |half: Vec2, corner: f32, z: f32, up: f32| -> Ring {
            rounded(half, corner, turn, [side, side], z).into_iter().map(|p| p + Vec3::Y * up).collect()
        };
        let mut hump =
            vec![shape(Vec2::new(0.252, 0.112), 0.022, 0.0, 0.0), shape(Vec2::new(0.250, 0.110), 0.022, 0.0040, 0.0)];
        for (t, z) in [(0.03, 0.030), (0.08, 0.055), (0.16, 0.062), (0.50, 0.066)] {
            hump.push(shape(Vec2::new(0.250, 0.110).lerp(Vec2::new(0.075, 0.070), t), 0.022, z, 0.0));
        }
        hump.extend([
            shape(Vec2::new(0.084, 0.076), 0.030, 0.0675, 0.0),
            shape(Vec2::new(0.080, 0.072), 0.030, 0.0720, 0.0),
            shape(Vec2::new(0.074, 0.066), 0.030, 0.1150, 0.0),
            shape(Vec2::new(0.071, 0.063), 0.029, 0.1195, 0.0),
            shape(Vec2::new(0.066, 0.058), 0.027, 0.1210, 0.0),
        ]);
        form.loft(&hump);
        let last = hump.len() - 1;
        form.fill(&hump[last], 3);
        for (k, (x, y)) in [
            (-0.319, 0.205),
            (0.0, 0.205),
            (0.319, 0.205),
            (-0.319, 0.0),
            (0.319, 0.0),
            (-0.319, -0.205),
            (0.0, -0.205),
            (0.319, -0.205),
        ]
        .into_iter()
        .enumerate()
        {
            screw(form, x, y, 0.0, 0.0036, k as f32 * 2.1);
        }
        form.skin(
            PAPER,
            Lay::Art {
                corner: LABEL.0,
                size: LABEL.1,
                from: Vec2::new(-0.058, -0.03625),
                to: Vec2::new(0.058, 0.03625),
            },
        );
        form.at(at(-0.156, 0.026, 0.0664) * Affine3A::from_rotation_y(-0.045), |form| {
            form.slab_cut(Vec3::new(0.116, 0.0725, 0.0006), 0.002, 0.0001, 0.02)
        });
        // Terminals and the two holds.
        form.at(at(0.0, -0.1880, 0.0), |form| {
            let half = Vec2::new(0.120, 0.010);
            form.skin(PRINT, Lay::Art { corner: REAR.0, size: REAR.1, from: -half, to: half });
            form.slab_cut(Vec3::new(0.240, 0.020, 0.0040), 0.0015, 0.0006, 0.01);
            for x in [-0.099, -0.081, -0.039, -0.021] {
                screw(form, x, -0.0035, 0.0020, 0.0034, x * 90.0);
            }
            for x in [0.030, 0.090] {
                form.skin(BLACK, Lay::Around);
                form.at(at(x, -0.0035, 0.0020), |form| {
                    form.fluted(&[(0.0045, 0.0), (0.0045, 0.0090), (0.0038, 0.0098), (0.0, 0.0098)], 60, |n, angle| {
                        if n < 2 { 1.0 - 0.07 * (0.5 + 0.5 * (angle * 15.0).cos()) } else { 1.0 }
                    });
                });
            }
        });
        form.skin(RUBBER, Lay::Around);
        form.at(at(0.200, -0.150, 0.0), |form| {
            form.turned(
                &[
                    (0.0088, 0.0),
                    (0.0088, 0.0040),
                    (0.0064, 0.0050),
                    (0.0058, 0.0560),
                    (0.0040, 0.0575),
                    (0.0034, 0.0560),
                ],
                24,
            );
        });
        // The wire of the aerial.
    });
    // Black inside.
    form.skin(DARK, Lay::Grain(0));
    form.sheet(1, 1, |u, v| Vec3::new((0.5 - u) * 0.66, (v - 0.5) * 0.43, -0.120));
}

fn stand(form: &mut Form) {
    let under = CY - HALF.y;
    // The case's own underside, on four feet.
    form.skin(ABS, Lay::Grain(0));
    form.at(at(0.0, under + 0.0020, 0.010), |form| form.slab_cut(Vec3::new(0.660, 0.0060, 0.370), 0.003, 0.0010, 0.05));
    form.skin(RUBBER, Lay::Around);
    let down = Affine3A::from_rotation_x(FRAC_PI_2);
    for (x, z) in [(-0.27, 0.15), (0.27, 0.15), (-0.27, -0.13), (0.27, -0.13)] {
        form.at(at(x, under, z) * down, |form| {
            form.turned(&[(0.013, 0.0), (0.012, 0.0060), (0.0105, 0.0070), (0.0, 0.0070)], 20)
        });
    }
    // Two frames of bent chrome tube with a shelf between them.
    let top = under - 0.0085;
    form.skin(CHROME, Lay::Across);
    for x in [-0.295_f32, 0.295] {
        let bend = |a: Vec3, b: Vec3, c: Vec3| -> Vec<Vec3> {
            (0..=8).map(|k| k as f32 / 8.0).map(|t| a.lerp(b, t).lerp(b.lerp(c, t), t)).collect()
        };
        let (front, rear) = (0.205, -0.185);
        let mut path = vec![Vec3::new(x, 0.052, front), Vec3::new(x, 0.25, front)];
        path.extend(bend(
            Vec3::new(x, top - 0.045, front),
            Vec3::new(x, top - 0.0095, front),
            Vec3::new(x, top - 0.0095, front - 0.038),
        ));
        path.extend(bend(
            Vec3::new(x, top - 0.0095, rear + 0.038),
            Vec3::new(x, top - 0.0095, rear),
            Vec3::new(x, top - 0.045, rear),
        ));
        path.extend([Vec3::new(x, 0.25, rear), Vec3::new(x, 0.052, rear)]);
        form.bar(&path, 0.0095, 18);
    }
    for (y, z) in [(0.150, 0.205), (0.150, -0.185), (top - 0.0095, 0.110), (top - 0.0095, -0.100)] {
        form.bar(&[Vec3::new(-0.295, y, z), Vec3::new(0.0, y, z), Vec3::new(0.295, y, z)], 0.0065, 14);
    }
    form.skin(CASE, Lay::Grain(0));
    form.at(at(0.0, 0.1640, 0.010) * Affine3A::from_rotation_x(-FRAC_PI_2), |form| {
        form.slab_cut(Vec3::new(0.560, 0.400, 0.0150), 0.004, 0.0012, 0.045);
    });
    // Castors.
    for (x, z) in [(-0.295, 0.205), (0.295, 0.205), (-0.295, -0.185), (0.295, -0.185)] {
        form.at(at(x, 0.0, z), |form| {
            let up = Affine3A::from_rotation_x(-FRAC_PI_2);
            form.skin(CHROME, Lay::Around);
            form.at(up, |form| {
                form.turned(
                    &[
                        (0.0045, 0.038),
                        (0.0045, 0.050),
                        (0.0125, 0.0505),
                        (0.0130, 0.0520),
                        (0.0125, 0.0600),
                        (0.0096, 0.0610),
                    ],
                    22,
                )
            });
            // The hood over its wheels.
            form.skin(BLACK, Lay::Around);
            let across = Affine3A::from_rotation_y(FRAC_PI_2) * Affine3A::from_rotation_z(0.0);
            form.at(at(0.0, 0.0205, -0.010) * across, |form| {
                for side in [-1.0_f32, 1.0] {
                    let (a, b) = if side < 0.0 { (-0.0165, -0.0025) } else { (0.0025, 0.0165) };
                    form.turned(
                        &[
                            (0.0, a),
                            (0.0165, a),
                            (0.0195, a + 0.0020),
                            (0.0200, a + 0.0050),
                            (0.0200, b - 0.0050),
                            (0.0195, b - 0.0020),
                            (0.0165, b),
                            (0.0, b),
                        ],
                        32,
                    );
                }
            });
            form.skin(CHROME, Lay::Around);
            form.at(at(0.0, 0.0205, -0.010) * across, |form| {
                form.turned(
                    &[
                        (0.0, -0.0180),
                        (0.0050, -0.0178),
                        (0.0056, -0.0165),
                        (0.0056, 0.0165),
                        (0.0050, 0.0178),
                        (0.0, 0.0180),
                    ],
                    16,
                )
            });
        });
    }
}

fn aerial(form: &mut Form) {
    // A black block let into the case's back edge, with the two balls.
    form.skin(BLACK, Lay::Grain(0));
    form.at(at(0.0, TOP + 0.0060, -0.13) * Affine3A::from_rotation_x(-FRAC_PI_2), |form| {
        form.slab_cut(Vec3::new(0.096, 0.052, 0.0150), 0.010, 0.0040, 0.008);
        form.skin(CHROME, Lay::Around);
        for x in [-0.018, 0.018] {
            form.at(at(x, 0.0, 0.0068), |form| {
                form.turned(&[(0.0118, 0.0), (0.0118, 0.0020), (0.0106, 0.0036), (0.0086, 0.0042)], 28)
            });
        }
    });
    rod(form, ROD_LEFT, LEFT_WAY, 5);
    rod(form, ROD_RIGHT, RIGHT_WAY, 9);
    let wire = through(
        &[
            Vec3::new(0.030, TOP + 0.0040, -0.150),
            Vec3::new(0.052, TOP + 0.0030, -0.176),
            Vec3::new(0.110, TOP + 0.0020, -0.1880),
            Vec3::new(0.150, TOP - 0.0080, -0.1960),
            Vec3::new(0.230, TOP - 0.0700, -0.1900),
            Vec3::new(0.278, CY + 0.0600, -0.1880),
            Vec3::new(0.285, CY - 0.0500, -0.1870),
            Vec3::new(0.230, CY - 0.1400, -0.1880),
            Vec3::new(0.140, CY - 0.1650, -0.1920),
            Vec3::new(0.092, CY - 0.1860, -0.1880),
        ],
        form.steps(7, 3),
    );
    form.skin(RIBBON, Lay::Around);
    let flat = [
        (0.0050, -0.0008),
        (0.0055, 0.0),
        (0.0050, 0.0008),
        (0.0038, 0.0004),
        (-0.0038, 0.0004),
        (-0.0050, 0.0008),
        (-0.0055, 0.0),
        (-0.0050, -0.0008),
        (-0.0038, -0.0004),
        (0.0038, -0.0004),
    ]
    .map(Vec2::from);
    form.drawn(&wire, &flat, |_| 1.0, Some(Vec3::new(0.0, 0.75, -0.66)));
}

const REMOTE_SIZE: Vec2 = Vec2::new(0.052, 0.138);
const REMOTE_ROWS: [f32; 3] = [0.018, -0.018, -0.053];

/// Its remote: a black block with a brushed face, three keys that click, one of them orange.
fn remote(form: &mut Form) {
    let half = REMOTE_SIZE / 2.0;
    form.skin(BLACK, Lay::Grain(1));
    form.slab_cut(Vec3::new(REMOTE_SIZE.x, REMOTE_SIZE.y, 0.0260), 0.0050, 0.0022, 0.008);
    form.skin(PRINT, Lay::Art { corner: REMOTE.0, size: REMOTE.1, from: -half, to: half });
    form.at(at(0.0, 0.0, 0.0130), |form| form.slab_cut(Vec3::new(0.0460, 0.1320, 0.0014), 0.0030, 0.0004, 0.006));
    for (k, y) in REMOTE_ROWS.into_iter().enumerate() {
        form.part(15 + k as u8, |form| {
            form.skin(if k == 2 { ORANGE } else { BLACK }, Lay::Grain(0));
            form.at(at(0.0, y, 0.0160), |form| form.slab_cut(Vec3::new(0.0320, 0.0180, 0.0080), 0.0022, 0.0016, 0.004));
            form.skin(SILVER, Lay::Grain(0));
            form.at(at(0.0, y, 0.0201), |form| form.slab(Vec3::new(0.0180, 0.0012, 0.0006), 0.0005, 0.0002));
        });
    }
    form.skin(STEEL, Lay::Grain(0));
    form.at(at(0.0, half.y, 0.0), |form| form.slab(Vec3::new(0.0360, 0.0016, 0.0130), 0.0030, 0.0006));
    form.skin(DARK, Lay::Grain(0));
    for k in 0..7 {
        form.at(at(-0.0150 + 0.005 * k as f32, half.y + 0.0006, 0.0), |form| {
            form.slab(Vec3::new(0.0022, 0.0012, 0.0090), 0.0010, 0.0003)
        });
    }
    let _ = ART;
}
