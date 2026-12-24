//! The Wittron SuperCurve, 1998: a great silver pebble around a nearly flat tube, on a stand of smoked glass and silver.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Affine3A, Quat, Vec2, Vec3};

use super::bits::{self, CHROME, DARK, OWN, PAPER, PLAIN, PRINT, RUBBER, ink, screw};
use super::form::{Form, Lay, Ring, at, rounded};
use super::skin::{self, Canvas, Texel, smooth};
use super::{Made, Part, SCREEN, Skin, Tube};

const HOLES: u8 = 1;
const GRAINED: u8 = 2;

const SILVER: u8 = OWN;
const GRILLE: u8 = OWN + 1;
const SHELL: u8 = OWN + 2;
const BLACK: u8 = OWN + 3;
const GLASS: u8 = OWN + 4;
const LIT: u8 = OWN + 5;
const SOFT: u8 = OWN + 6;
const GRAPHITE: u8 = OWN + 7;
const BLUE: u8 = OWN + 8;
const YELLOW: u8 = OWN + 9;
const WHITE: u8 = OWN + 10;
const RED: u8 = OWN + 11;
const EDGE: u8 = OWN + 12;

const CY: f32 = 0.790;
const HALF: Vec2 = Vec2::new(0.392, 0.296);
const FRONT: f32 = 0.215;

pub const PARTS: &[Part] = &[
    Part { name: "body", about: Vec3::ZERO, along: Vec3::Y, slides: 0.0 },
    Part { name: "power button", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.003 },
    Part { name: "front keys", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.002 },
    Part { name: "flap", about: Vec3::new(0.0, CY - 0.258, FRONT + 0.004), along: Vec3::X, slides: 0.0 },
    Part { name: "remote keys", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.0015 },
];

const LABEL: (Vec2, Vec2) = (Vec2::new(0.0, 0.0), Vec2::new(0.5, 0.3125));
const REAR: (Vec2, Vec2) = (Vec2::new(0.0, 0.3125), Vec2::new(0.5, 0.125));
const REMOTE: (Vec2, Vec2) = (Vec2::new(0.6875, 0.0), Vec2::new(0.3125, 1.0));
const REMOTE_SIZE: Vec2 = Vec2::new(0.0600, 0.1920);

/// The remote's keys: where, half as wide as this, their word, and whether they are the blue ones.
fn keys() -> Vec<(Vec2, f32, String, u8)> {
    let mut all = vec![
        (Vec2::new(-0.0165, 0.0740), 0.0048, "POWER".to_owned(), RED),
        (Vec2::new(0.0165, 0.0740), 0.0044, "INPUT".into(), SOFT),
    ];
    for k in 0..12 {
        let word = match k {
            9 => "TEXT".to_owned(),
            10 => "0".into(),
            11 => "JUMP".into(),
            _ => (k + 1).to_string(),
        };
        let (x, y) = ((k % 3) as f32 - 1.0, (k / 3) as f32);
        all.push((Vec2::new(x * 0.0160, 0.0545 - y * 0.0138 - 0.0016 * (1.0 - x * x)), 0.0045, word, SOFT));
    }
    for (x, y, word) in
        [(-0.0165, -0.0085, "MENU"), (0.0165, -0.0085, "MUTE"), (-0.0165, -0.0500, "SWAP"), (0.0165, -0.0500, "PIP")]
    {
        all.push((Vec2::new(x, y), 0.0042, word.into(), BLUE));
    }
    all
}

fn art() -> Canvas {
    let silver = Vec3::new(0.40, 0.41, 0.43);
    let dark = Vec3::new(0.022, 0.023, 0.026);
    let mut sheet = Canvas::paint(Vec2::splat(0.19), |uv| Texel {
        colour: silver * (1.0 + 0.03 * skin::layers(uv, (160, 160), 2, 9)),
        rough: 0.45,
        metal: 0.5,
        ..Texel::default()
    });
    let (corner, size) = LABEL;
    sheet.over(corner, size, |_, t| *t = Texel { colour: Vec3::splat(0.70), rough: 0.7, ..Texel::default() });
    for (text, y, high, heavy) in [
        ("WITTRON", 0.15, 0.040, 0.26),
        ("SUPERCURVE 29  MODEL WC-29X98", 0.29, 0.0130, 0.17),
        ("AC 120V  60HZ  125W", 0.37, 0.0130, 0.17),
        ("CAUTION: SUDDEN IRONY MAY OCCUR.", 0.51, 0.0130, 0.17),
        ("KEEP MAGNETS AND CRITICS AWAY", 0.585, 0.0130, 0.17),
        ("FROM THE PICTURE TUBE.", 0.660, 0.0130, 0.17),
        ("MADE WITH WIT.   NO. 98-100-0001", 0.800, 0.0130, 0.17),
    ] {
        sheet.words(text, corner + size * Vec2::new(0.5, y), high, heavy, 0.0, ink(dark, 0.0, 0.0));
    }
    let (corner, size) = REAR;
    sheet.over(corner, size, |_, t| *t = Texel { colour: dark, rough: 0.6, ..Texel::default() });
    for (k, word) in ["VIDEO 1", "VIDEO 2", "S-VIDEO", "AUDIO OUT", "ANT"].iter().enumerate() {
        sheet.words(
            word,
            corner + size * Vec2::new((k as f32 + 0.5) / 5.0, 0.12),
            0.0125,
            0.17,
            0.0,
            ink(Vec3::splat(0.6), 0.0, 0.0),
        );
    }
    let on = |p: Vec2| REMOTE.0 + REMOTE.1 * (Vec2::new(p.x, -p.y) / REMOTE_SIZE + 0.5);
    for (at, half, word, _) in keys() {
        sheet.words(&word, on(at + Vec2::Y * (half + 0.0025)), 0.0105, 0.19, 0.0, ink(dark, 0.0, 0.0));
    }
    for (x, word) in [(-0.0190, "VOL"), (0.0190, "CH")] {
        sheet.words(word, on(Vec2::new(x, -0.0165)), 0.0105, 0.19, 0.0, ink(dark, 0.0, 0.0));
    }
    sheet.words("WITTRON", on(Vec2::new(0.0, -0.0790)), 0.0200, 0.26, 0.0, ink(dark, 0.0, 0.0));
    sheet
}

/// A front pierced with small round holes, 0.048 m of it.
fn holes() -> Canvas {
    Canvas::paint(Vec2::splat(0.048), |uv| {
        // Rows that stand between each other: 16 to 0.048 m, and as many rows.
        let p = uv * 16.0;
        let row = p.y.floor();
        let x = p.x + 0.5 * (row as i32 % 2) as f32;
        let far = Vec2::new(x - x.floor() - 0.5, p.y - row - 0.5).length();
        let hole = smooth(0.335, 0.285, far);
        let fine = skin::layers(uv, (120, 120), 2, 31);
        Texel {
            colour: Vec3::splat(0.95 + 0.05 * fine).lerp(Vec3::splat(0.010), hole),
            rough: 0.5 + 0.1 * fine + 0.4 * hole,
            high: -0.000_50 * smooth(0.40, 0.29, far) + 0.000_003 * fine,
            open: 1.0 - 0.9 * hole,
            metal: 0.0,
        }
    })
}

/// Spark-eroded plastic: a fine even roughness, 0.04 m of it.
fn eroded() -> Canvas {
    Canvas::paint(Vec2::splat(0.04), |uv| {
        let fine = skin::layers(uv, (130, 130), 3, 71);
        Texel {
            colour: Vec3::splat(0.95 + 0.07 * fine),
            rough: 0.6 + 0.12 * fine,
            high: 0.000_022 * fine,
            ..Texel::default()
        }
    })
}

pub(crate) fn made() -> Made {
    let new = Skin::new;
    let silver = [0.41, 0.42, 0.44];
    Made {
        tube: Tube { grey: 0.0, lines: 0.7, deep: 0.012, green: 1.0 },
        skins: bits::skins([
            // SILVER: paint with fine metal in it
            Skin { metal: 0.45, coat: 0.35, coat_rough: 0.22, ..new(PLAIN, silver, [0.34, 0.50]) },
            // GRILLE
            Skin { metal: 0.45, often: [1.0 / 0.048; 2], ..new(HOLES, silver, [0.34, 0.62]) },
            // SHELL
            Skin { often: [25.0; 2], dust: 0.45, ..new(GRAINED, [0.062, 0.064, 0.070], [0.42, 0.80]) },
            // BLACK
            Skin { coat: 0.8, coat_rough: 0.08, ..new(PLAIN, [0.012, 0.012, 0.013], [0.3, 0.5]) },
            // GLASS: smoked
            Skin {
                clear: 0.50,
                coat: 1.0,
                coat_rough: 0.02,
                dust: 0.15,
                ..new(PLAIN, [0.020, 0.023, 0.025], [0.1, 0.2])
            },
            // LIT
            Skin { glow: [0.10, 2.2, 0.16], ..new(PLAIN, [0.02, 0.3, 0.04], [0.3, 0.4]) },
            // SOFT: rubber keys
            Skin { ..new(PLAIN, [0.055, 0.057, 0.064], [0.50, 0.72]) },
            // GRAPHITE
            Skin { metal: 0.4, ..new(PLAIN, [0.10, 0.105, 0.115], [0.32, 0.50]) },
            // BLUE
            Skin { ..new(PLAIN, [0.050, 0.120, 0.270], [0.45, 0.66]) },
            // YELLOW, WHITE, RED
            Skin { ..new(PLAIN, [0.70, 0.45, 0.03], [0.30, 0.5]) },
            Skin { ..new(PLAIN, [0.70, 0.70, 0.68], [0.30, 0.5]) },
            Skin { ..new(PLAIN, [0.55, 0.030, 0.022], [0.30, 0.5]) },
            // EDGE: glass looked into from its side, where all of it is green
            Skin {
                coat: 1.0,
                coat_rough: 0.05,
                glow: [0.010, 0.040, 0.030],
                ..new(PLAIN, [0.040, 0.135, 0.105], [0.15, 0.3])
            },
        ]),
        canvases: vec![art(), holes(), eroded(), skin::plain(3), skin::brushed(5)],
        build,
        remote,
    }
}

/// How far the front bows out.
fn bow(p: Vec3) -> Vec3 {
    let much = 0.050 * smooth(-0.10, FRONT - 0.03, p.z);
    p + Vec3::Z * much * ((1.0 - (p.x / HALF.x).powi(2)) - 0.55)
}

fn build(form: &mut Form) {
    form.at(at(0.0, CY, 0.0), |form| {
        let start = form.threes.len();
        // Bent where it stands: what is made below is about the set's own middle.
        front(form);
        form.bend(start, |p| bow(p - Vec3::Y * CY) + Vec3::Y * CY);
        shell(form);
    });
    stand(form);
    let points = [
        Vec3::new(-0.16, CY - 0.150, -0.270),
        Vec3::new(-0.16, CY - 0.156, -0.300),
        Vec3::new(-0.166, CY - 0.220, -0.330),
        Vec3::new(-0.200, 0.36, -0.325),
        Vec3::new(-0.240, 0.09, -0.315),
        Vec3::new(-0.300, 0.0050, -0.330),
        Vec3::new(-0.410, 0.0032, -0.350),
        Vec3::new(-0.520, 0.0032, -0.310),
        Vec3::new(-0.610, 0.0060, -0.335),
    ];
    bits::cord(form, &points, 0.0032, RUBBER);
    bits::plug(form, Vec3::new(-0.606, 0.0092, -0.334), Vec3::new(-0.95, 0.03, -0.26), RUBBER);
}

fn front(form: &mut Form) {
    let turn = form.steps(12, 4);
    let sides = [form.steps(28, 8), form.steps(18, 5)];
    let outer = |inset: f32, z: f32| -> Ring {
        let half = HALF - Vec2::splat(inset);
        let ring = rounded(half - Vec2::new(0.012, 0.018), (0.052 - inset * 0.6).max(0.012), turn, sides, z);
        ring.into_iter()
            .map(|p| {
                let q = Vec2::new(p.x, p.y) / (half - Vec2::new(0.012, 0.018));
                p + Vec3::new(q.x * 0.012 * (1.0 - q.y * q.y).max(0.0), q.y * 0.018 * (1.0 - q.x * q.x).max(0.0), 0.0)
            })
            .collect()
    };
    let half = Vec2::new(0.2850, 0.2140);
    let up = 0.0180;
    let mask = |grow: f32, z: f32| -> Ring {
        rounded(half + grow, 0.020 + grow, turn, sides, z).into_iter().map(|p| p + Vec3::Y * up).collect()
    };
    // The silver front: over its round shoulder, and down to the black mask.
    form.skin(SILVER, Lay::Grain(0));
    let mut rings = vec![
        outer(0.0060, 0.0800),
        outer(0.0020, 0.0806),
        outer(0.0, 0.0820),
        outer(0.0, 0.1200),
        outer(0.0, FRONT - 0.050),
    ];
    let round = form.steps(9, 3);
    for k in 1..=round {
        let angle = FRAC_PI_2 * k as f32 / round as f32;
        rings.push(outer(0.034 * (1.0 - angle.cos()), FRONT - 0.050 + 0.050 * angle.sin()));
    }
    let rim = outer(0.034, 0.0);
    let hole = mask(0.0170, 0.0);
    let blend =
        |t: f32, z: f32| -> Ring { rim.iter().zip(&hole).map(|(a, b)| a.lerp(*b, t).truncate().extend(z)).collect() };
    let steps = form.steps(6, 2);
    for k in 1..=steps {
        let t = k as f32 / steps as f32;
        rings.push(blend(t, FRONT + 0.0030 * (t * PI).sin()));
    }
    rings.extend([mask(0.0162, FRONT - 0.0010), mask(0.0160, FRONT - 0.0060)]);
    form.loft(&rings);
    form.skin(BLACK, Lay::Grain(0));
    form.loft(&[
        mask(0.0162, FRONT - 0.0040),
        mask(0.0140, FRONT - 0.0044),
        mask(0.0070, FRONT - 0.0085),
        mask(0.0030, FRONT - 0.0125),
        mask(0.0008, FRONT - 0.0220),
    ]);
    form.skin(
        SCREEN,
        Lay::Art {
            corner: Vec2::ZERO,
            size: Vec2::ONE,
            from: Vec2::new(0.0, up) - half,
            to: Vec2::new(0.0, up) + half,
        },
    );
    let rows = form.steps(16, 5);
    form.dome(&mask(0.0012, FRONT - 0.0170), rows, |out| 0.0040 * (1.0 - out * out));

    // Speakers beside the tube, their front pierced and swelling a little.
    form.skin(GRILLE, Lay::Grain(0));
    for side in [-1.0_f32, 1.0] {
        let (nx, ny) = (form.steps(8, 3), form.steps(26, 8));
        form.sheet(nx, ny, |u, v| {
            let (x, y) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
            let swell = (1.0 - x.powi(4)) * (1.0 - y.powi(6));
            let wide = 0.0195 * (1.0 - 0.10 * y * y);
            Vec3::new(side * 0.3300 + x * wide, up + y * 0.1950, FRONT - 0.0014 + 0.0065 * swell)
        });
    }
    // Below: the name, the keys, a light, and a flap.
    form.skin(CHROME, Lay::Grain(0));
    bits::badge(form, "WITTRON", Vec3::new(0.0, -0.2300, FRONT + 0.0030), 0.0150, 0.0034, 0.0016, 0.0);
    form.skin(GRAPHITE, Lay::Grain(0));
    bits::badge(form, "SUPERCURVE", Vec3::new(-0.1650, -0.2290, FRONT + 0.0030), 0.0072, 0.0012, 0.0006, 0.22);
    form.part(1, |form| {
        form.at(at(-0.300, -0.2280, FRONT + 0.0010), |form| {
            form.skin(CHROME, Lay::Around);
            form.turned(&[(0.0128, 0.0), (0.0128, 0.0014), (0.0120, 0.0020), (0.0112, 0.0012)], 48);
            form.skin(SILVER, Lay::Around);
            form.turned(&[(0.0110, 0.0), (0.0110, 0.0044), (0.0102, 0.0054), (0.0060, 0.0050), (0.0, 0.0048)], 48);
        });
    });
    form.skin(LIT, Lay::Around);
    form.at(at(-0.272, -0.2280, FRONT + 0.0016), |form| {
        form.turned(&[(0.0019, 0.0), (0.0019, 0.0008), (0.0012, 0.0014), (0.0, 0.0016)], 18)
    });
    form.part(2, |form| {
        for k in 0..5 {
            form.at(at(0.190 + 0.0260 * k as f32, -0.2290 + 0.0006 * k as f32, FRONT + 0.0010), |form| {
                form.skin(SILVER, Lay::Grain(0));
                form.slab_cut(Vec3::new(0.0190, 0.0085, 0.0076), 0.0042, 0.0020, 0.003);
            });
        }
    });
    form.part(3, |form| {
        form.skin(DARK, Lay::Grain(0));
        form.at(at(0.0, -0.2502, FRONT + 0.0022), |form| {
            form.slab_cut(Vec3::new(0.2024, 0.0164, 0.0010), 0.0060, 0.0002, 0.008)
        });
        form.skin(SILVER, Lay::Grain(0));
        form.at(at(0.0, -0.2502, FRONT + 0.0004), |form| {
            form.slab_cut(Vec3::new(0.2010, 0.0150, 0.0080), 0.0060, 0.0024, 0.008)
        });
    });
}

fn shell(form: &mut Form) {
    let turn = form.steps(9, 3);
    let sides = [form.steps(18, 5), form.steps(12, 4)];
    // Graphite behind the silver, round like a stone.
    let ring = |half: Vec2, corner: f32, up: f32, z: f32| -> Ring {
        rounded(half, corner, turn, sides, z).into_iter().map(|p| p + Vec3::Y * up).collect()
    };
    form.skin(SHELL, Lay::Grain(0));
    let mut rings = vec![
        ring(HALF - 0.0140, 0.048, 0.0, 0.0880),
        ring(HALF - 0.0120, 0.050, 0.0, 0.0780),
        ring(HALF - 0.0110, 0.050, 0.0, 0.0600),
    ];
    let steps = form.steps(14, 5);
    for k in 1..=steps {
        let t = k as f32 / steps as f32;
        // Out of a wide shoulder into the neck's box.
        let much = smooth(0.0, 1.0, t).powf(1.15);
        let half = (HALF - 0.0110).lerp(Vec2::new(0.1750, 0.1350), much);
        rings.push(ring(half, 0.050 - 0.012 * much, -0.0350 * much, 0.0600 - 0.290 * t));
    }
    rings.extend([
        ring(Vec2::new(0.1720, 0.1320), 0.037, -0.0355, -0.2700),
        ring(Vec2::new(0.1690, 0.1290), 0.035, -0.0355, -0.2745),
        ring(Vec2::new(0.1640, 0.1240), 0.032, -0.0355, -0.2760),
    ]);
    rings.reverse();
    form.loft(&rings);
    let mut end = rings[0].clone();
    end.reverse();
    form.fill(&end, 5);
    // Slots over the shoulder, each let into it.
    for row in 0..3 {
        let z = -0.0300 - 0.036 * row as f32;
        let t = (0.0600 - z) / 0.290;
        let much = smooth(0.0, 1.0, t).powf(1.15);
        let next = smooth(0.0, 1.0, t + 0.01).powf(1.15);
        let high = |much: f32| -0.0350 * much + (HALF.y - 0.0110) + (0.1350 - HALF.y + 0.0110) * much;
        let slope = (high(next) - high(much)) / (0.01 * 0.290);
        let way = Vec3::new(0.0, slope, -1.0).normalize();
        let wide = (HALF.x - 0.0110) + (0.1750 - HALF.x + 0.0110) * much - 0.070;
        let count = (wide * 2.0 / 0.0130) as i32;
        for k in 0..count {
            let x = (k as f32 - (count - 1) as f32 / 2.0) * 0.0130;
            // Its long side down the slope, its front outwards.
            let turn = Quat::from_mat3(&glam::Mat3::from_cols(Vec3::X, way, Vec3::X.cross(way)));
            let place = Affine3A::from_rotation_translation(turn, Vec3::new(x, high(much) + 0.0002, z));
            form.at(place, |form| {
                form.skin(DARK, Lay::Grain(1));
                form.slab(Vec3::new(0.0062, 0.0270, 0.0010), 0.0030, 0.0002);
            });
        }
    }
    // The flat end: the paper, sockets, screws.
    form.at(at(0.0, -0.0355, -0.2760) * Affine3A::from_rotation_y(PI), |form| {
        form.skin(
            PAPER,
            Lay::Art { corner: LABEL.0, size: LABEL.1, from: Vec2::new(-0.060, -0.0375), to: Vec2::new(0.060, 0.0375) },
        );
        form.at(at(-0.070, 0.066, 0.0003), |form| form.slab_cut(Vec3::new(0.120, 0.075, 0.0006), 0.0015, 0.0001, 0.02));
        let half = Vec2::new(0.120, 0.030);
        form.at(at(0.0, -0.050, 0.0004), |form| {
            form.skin(PRINT, Lay::Art { corner: REAR.0, size: REAR.1, from: -half, to: half });
            form.slab_cut(Vec3::new(0.240, 0.060, 0.0016), 0.0030, 0.0004, 0.01);
            for column in 0..5 {
                let x = -0.096 + 0.048 * column as f32;
                let inner: &[u8] =
                    [&[YELLOW, WHITE, RED][..], &[YELLOW, WHITE, RED], &[BLACK], &[WHITE, RED], &[]][column];
                for (k, &skin) in inner.iter().enumerate() {
                    form.at(at(x, 0.0120 - 0.0145 * k as f32, 0.0008), |form| {
                        form.skin(skin, Lay::Around);
                        form.turned(&[(0.0062, 0.0), (0.0062, 0.0024), (0.0054, 0.0030), (0.0044, 0.0030)], 24);
                        form.skin(CHROME, Lay::Around);
                        form.turned(
                            &[(0.0044, 0.0020), (0.0044, 0.0086), (0.0040, 0.0090), (0.0034, 0.0086), (0.0034, 0.0020)],
                            24,
                        );
                        form.skin(DARK, Lay::Around);
                        form.turned(&[(0.0035, 0.0040), (0.0, 0.0040)], 16);
                    });
                }
                if column == 4 {
                    form.skin(CHROME, Lay::Around);
                    form.at(at(x, 0.0050, 0.0008), |form| {
                        form.turned(&[(0.0080, 0.0), (0.0080, 0.0020), (0.0048, 0.0024)], 6);
                        form.fluted(
                            &[
                                (0.0047, 0.0020),
                                (0.0047, 0.0110),
                                (0.0042, 0.0114),
                                (0.0036, 0.0110),
                                (0.0036, 0.0050),
                                (0.0, 0.0050),
                            ],
                            40,
                            |n, angle| {
                                if n < 2 { 1.0 - 0.03 * (angle * 20.0).cos().abs() } else { 1.0 }
                            },
                        );
                    });
                }
            }
        });
        for (k, (x, y)) in [(-0.150, 0.110), (0.150, 0.110), (-0.150, -0.110), (0.150, -0.110)].into_iter().enumerate()
        {
            screw(form, x, y, 0.0, 0.0036, k as f32 * 1.7);
        }
        form.skin(RUBBER, Lay::Around);
        form.at(at(0.160, -0.1145, -0.0040), |form| {
            form.turned(&[(0.0085, 0.0), (0.0085, 0.0060), (0.0062, 0.0070), (0.0052, 0.0300), (0.0036, 0.0310)], 20);
        });
    });
    form.skin(BLACK, Lay::Grain(0));
    // What it stands on.
    form.at(at(0.0, -HALF.y - 0.0010, 0.060) * Affine3A::from_rotation_x(FRAC_PI_2), |form| {
        form.slab_cut(Vec3::new(0.560, 0.230, 0.0240), 0.040, 0.0060, 0.05)
    });
}

fn stand(form: &mut Form) {
    let top = CY - HALF.y - 0.0130;
    // Three curved leaves of smoked glass between four silver pillars.
    for (y, wide, deep) in [(top, 0.800, 0.470), (0.290, 0.760, 0.440), (0.060, 0.760, 0.440)] {
        form.skin(GLASS, Lay::Grain(0));
        form.at(at(0.0, y - 0.0040, -0.010) * Affine3A::from_rotation_x(-FRAC_PI_2), |form| {
            form.slab_cut(Vec3::new(wide, deep, 0.0078), 0.060, 0.0016, 0.06);
            form.skin(EDGE, Lay::Around);
            let turn = form.steps(10, 4);
            let ring = |grow: f32, z: f32| rounded(Vec2::new(wide, deep) / 2.0 + grow, 0.060 + grow, turn, [8, 5], z);
            form.loft(&[
                ring(-0.0016, -0.0040),
                ring(0.0, -0.0028),
                ring(0.0004, 0.0),
                ring(0.0, 0.0028),
                ring(-0.0016, 0.0040),
            ]);
        });
    }
    let up = Affine3A::from_rotation_x(-FRAC_PI_2);
    for (x, z) in [(-0.325, 0.140), (0.325, 0.140), (-0.325, -0.165), (0.325, -0.165)] {
        form.at(at(x, 0.0, z) * up, |form| {
            form.skin(SILVER, Lay::Around);
            form.turned(&[(0.0220, 0.0120), (0.0225, 0.0130), (0.0225, 0.0500), (0.0215, 0.0516), (0.0, 0.0516)], 32);
            form.turned(&[(0.0225, 0.0602), (0.0225, 0.2810), (0.0215, 0.2818), (0.0, 0.2818)], 32);
            form.turned(&[(0.0225, 0.2902), (0.0225, top - 0.0092), (0.0215, top - 0.0082), (0.0, top - 0.0082)], 32);
            form.skin(CHROME, Lay::Around);
            for y in [0.0602, 0.2902, top] {
                form.turned(&[(0.0170, y - 0.0002), (0.0168, y + 0.0016), (0.0150, y + 0.0030), (0.0, y + 0.0034)], 32);
            }
            form.skin(RUBBER, Lay::Around);
            form.turned(&[(0.0, 0.0), (0.0190, 0.0), (0.0200, 0.0014), (0.0200, 0.0124)], 28);
        });
    }
}

/// Its remote: long and round, narrower in its middle, with soft keys and a wheel for the menus.
fn remote(form: &mut Form) {
    let half = REMOTE_SIZE / 2.0;
    let (turn, side) = (form.steps(10, 4), form.steps(16, 5));
    let shape = |inset: f32, z: f32| -> Ring {
        rounded(half - inset, 0.0240 - inset, turn, [3, side], z)
            .into_iter()
            .map(|p| Vec3::new(p.x * (1.0 - 0.13 * (-(p.y + 0.030).powi(2) / 0.0016).exp()), p.y, p.z))
            .collect()
    };
    form.skin(GRAPHITE, Lay::Grain(1));
    let mut under: Vec<Ring> = (0..=7)
        .map(|k| {
            let angle = FRAC_PI_2 * k as f32 / 7.0;
            shape(0.0150 * (1.0 - angle.sin()), -0.0120 + 0.0130 * (1.0 - angle.cos()))
        })
        .collect();
    under.push(shape(0.0, 0.0040));
    under.push(shape(0.0006, 0.0046));
    form.loft(&under);
    let mut low = under[0].clone();
    low.reverse();
    form.fill(&low, 4);
    form.skin(PRINT, Lay::Art { corner: REMOTE.0, size: REMOTE.1, from: -half, to: half });
    form.loft(&[shape(0.0005, 0.0040), shape(0.0008, 0.0066), shape(0.0020, 0.0084), shape(0.0046, 0.0096)]);
    let raised = |out: f32| 0.0016 * (1.0 - out * out);
    form.cushion(&shape(0.0046, 0.0096), form.steps(14, 4), raised);
    form.part(4, |form| {
        for (middle, r, _, skin) in keys() {
            let out = (middle / half).length().min(1.0);
            form.at(at(middle.x, middle.y, 0.0094 + raised(out)), |form| {
                form.skin(skin, Lay::Around);
                form.turned(&[(r, 0.0), (r, 0.0016), (r * 0.90, 0.0024), (r * 0.6, 0.0027), (0.0, 0.0028)], 24);
            });
        }
        // The wheel, and two rockers beside it.
        form.at(at(0.0, -0.0290, 0.0106), |form| {
            form.skin(GRAPHITE, Lay::Around);
            form.turned(&[(0.0128, 0.0), (0.0128, 0.0018), (0.0116, 0.0028), (0.0080, 0.0020), (0.0060, 0.0012)], 44);
            form.skin(BLUE, Lay::Around);
            form.turned(&[(0.0056, 0.0), (0.0056, 0.0020), (0.0048, 0.0028), (0.0, 0.0030)], 28);
        });
        form.skin(SOFT, Lay::Grain(1));
        for x in [-0.0190, 0.0190] {
            form.at(at(x, -0.0290, 0.0100), |form| {
                form.slab_cut(Vec3::new(0.0076, 0.0200, 0.0060), 0.0037, 0.0018, 0.003)
            });
        }
    });
    form.skin(BLACK, Lay::Grain(0));
    form.at(at(0.0, half.y - 0.0010, 0.0010), |form| form.slab(Vec3::new(0.0260, 0.0040, 0.0100), 0.0040, 0.0016));
}
