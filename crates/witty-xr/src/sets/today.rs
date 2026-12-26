//! "witty.", today: a sheet of black glass on an easel of oak, with nothing on it but its name.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Affine3A, Vec2, Vec3};

use super::bits::{self, CHROME, DARK, OWN, PAPER, PLAIN, PRINT, RUBBER, STEEL, ink, screw};
use super::form::{Form, Lay, Ring, at, rounded, towards};
use super::skin::{self, Canvas, LEAF, Texel, WOVEN, Wood, smooth};
use super::{Made, Part, SCREEN, Skin, Tube};

const OAK_SHEET: u8 = 1;
const LINED: u8 = 2;
const WEAVE: u8 = 5;

const OAK: u8 = OWN;
const ALUMINIUM: u8 = OWN + 1;
const BACK: u8 = OWN + 2;
const BLACK: u8 = OWN + 3;
const LIGHT: u8 = OWN + 4;
const SLEEVE: u8 = OWN + 5;
const LIT: u8 = OWN + 6;

/// The picture: 55 inches.
const PICTURE: Vec2 = Vec2::new(0.6088, 0.3425);
// A dark bezel 15 mm wide round it, 30 mm deep, with a lip that stands before the glass.
const HALF: Vec2 = Vec2::new(0.6238, 0.3575);
const CY: f32 = 0.985;
const Z: f32 = 0.060;
/// Where the front legs stand: far enough back that they pass behind the picture.
const FOOT: f32 = 0.062;

/// Its lip with the name and the light, under the picture: a touch there is its power key.
pub(crate) const LIP: Vec3 = Vec3::new(0.0, CY - HALF.y - 0.0045, Z + 0.0090);

pub const PARTS: &[Part] = &[
    Part { name: "body", about: Vec3::ZERO, along: Vec3::Y, slides: 0.0 },
    Part { name: "remote keys", about: Vec3::ZERO, along: Vec3::NEG_Z, slides: 0.0006 },
];

const LABEL: (Vec2, Vec2) = (Vec2::new(0.0, 0.0), Vec2::new(0.5, 0.25));
const PORTS: (Vec2, Vec2) = (Vec2::new(0.0, 0.25), Vec2::new(0.5, 0.125));
const REMOTE: (Vec2, Vec2) = (Vec2::new(0.75, 0.0), Vec2::new(0.25, 1.0));
const REMOTE_SIZE: Vec2 = Vec2::new(0.0360, 0.1440);

fn art() -> Canvas {
    let mut sheet = Canvas::paint(Vec2::splat(0.144), |uv| {
        let fine = skin::layers(uv, (250, 250), 2, 9);
        Texel { colour: Vec3::splat(0.60 + 0.015 * fine), rough: 0.55 + 0.08 * fine, metal: 1.0, ..Texel::default() }
    });
    let dark = Vec3::splat(0.012);
    let pale = Vec3::splat(0.42);
    for (corner, size) in [LABEL, PORTS] {
        sheet.over(corner, size, |_, t| *t = Texel { colour: dark, rough: 0.75, ..Texel::default() });
    }
    let (corner, size) = LABEL;
    for (text, y, high, heavy) in [
        ("witty.", 0.20, 0.050, 0.15),
        ("W55 LIGHT PANEL  100-240V  50/60HZ  65W", 0.44, 0.0105, 0.13),
        ("CONTAINS NO TUBES, NO KNOBS, AND", 0.58, 0.0105, 0.13),
        ("ONLY ETHICALLY SOURCED PUNCHLINES.", 0.67, 0.0105, 0.13),
        ("DESIGNED ON A SOFA.  S/N 00000055", 0.82, 0.0105, 0.13),
    ] {
        sheet.words(text, corner + size * Vec2::new(0.5, y), high, heavy, 0.0, ink(pale, 0.0, 0.0));
    }
    for (k, word) in ["HDMI 1", "HDMI 2", "HDMI 3", "USB", "LAN", "OPT"].iter().enumerate() {
        sheet.words(
            word,
            PORTS.0 + PORTS.1 * Vec2::new((k as f32 + 0.5) / 6.0, 0.16),
            0.0120,
            0.15,
            0.0,
            ink(pale, 0.0, 0.0),
        );
    }
    let on = |p: Vec2| REMOTE.0 + REMOTE.1 * (Vec2::new(p.x, -p.y) / REMOTE_SIZE + 0.5);
    sheet.words("witty.", on(Vec2::new(0.0, -0.0620)), 0.0300, 0.13, 0.0, ink(Vec3::splat(0.10), 0.3, 0.0));
    sheet
}

pub(crate) fn made() -> Made {
    let oak = Wood {
        light: Vec3::new(0.520, 0.345, 0.190),
        dark: Vec3::new(0.270, 0.150, 0.066),
        rings: 190.0,
        pores: 0.60,
        drawn: 0.55,
        seed: 63,
    };
    let lined = Canvas::paint(Vec2::splat(0.064), |uv| {
        let wave = 0.5 + 0.5 * (uv.y * 32.0 * std::f32::consts::TAU).cos();
        let fine = skin::layers(uv, (180, 180), 2, 15);
        Texel {
            colour: Vec3::splat(0.94 + 0.05 * fine),
            rough: 0.55 + 0.10 * fine,
            high: 0.000_16 * smooth(0.10, 0.90, wave) + 0.000_008 * fine,
            open: 0.70 + 0.30 * wave,
            metal: 0.0,
        }
    });
    let grey = Vec3::new(0.075, 0.077, 0.080);
    let sleeve = skin::Cloth { warp: [grey, grey * 0.7], weft: [grey * 1.3, grey * 0.8], shine: None, seed: 90 };
    let new = Skin::new;
    Made {
        tube: Tube { grey: 0.0, lines: 0.0, deep: 0.0012, green: 0.0 },
        skins: bits::skins([
            // OAK: oiled, not lacquered
            Skin {
                often: [1.0 / LEAF.x, 1.0 / LEAF.y],
                matched: 1.0,
                relief: 1.0,
                worn: 0.1,
                dust: 0.1,
                ..new(OAK_SHEET, [1.0; 3], [0.42, 0.74])
            },
            // ALUMINIUM: anodised
            Skin { metal: 1.0, ..new(PLAIN, [0.36, 0.365, 0.375], [0.30, 0.46]) },
            // BACK
            Skin { often: [1.0 / 0.064; 2], dust: 0.15, ..new(LINED, [0.024, 0.0245, 0.026], [0.36, 0.66]) },
            // BLACK
            Skin { dust: 0.1, ..new(PLAIN, [0.014, 0.014, 0.015], [0.34, 0.56]) },
            // LIGHT
            Skin { metal: 1.0, ..new(PLAIN, [0.66, 0.665, 0.67], [0.22, 0.38]) },
            // SLEEVE
            Skin { often: [1.0 / WOVEN; 2], dust: 0.1, sheen: 0.25, ..new(WEAVE, [1.0; 3], [0.7, 1.0]) },
            // LIT
            Skin { glow: [0.9, 0.95, 1.0], ..new(PLAIN, [0.5; 3], [0.3, 0.4]) },
        ]),
        canvases: vec![art(), skin::wood(oak), lined, skin::plain(3), skin::brushed(5), skin::cloth(sleeve)],
        build,
        remote,
    }
}

fn build(form: &mut Form) {
    form.at(at(0.0, CY, Z), |form| {
        let turn = form.steps(6, 2);
        let sides = [form.steps(34, 8), form.steps(20, 6)];
        let ring =
            |inset: f32, z: f32| rounded(HALF - Vec2::splat(inset), (0.0060 - inset).max(0.0012), turn, sides, z);
        // A dark bezel round a sheet of glass, with a bright edge that sets it off from a dark wall.
        form.skin(ALUMINIUM, Lay::Around);
        form.loft(&[
            ring(0.0040, -0.0210),
            ring(0.0008, -0.0210),
            ring(0.0, -0.0198),
            ring(0.0, 0.0078),
            ring(0.0005, 0.0090),
            ring(0.0022, 0.0090),
        ]);
        form.skin(BLACK, Lay::Around);
        form.loft(&[ring(0.0022, 0.0090), ring(0.0135, 0.0090), ring(0.0148, 0.0078), ring(0.0150, 0.0006)]);
        form.skin(
            SCREEN,
            Lay::Art {
                corner: Vec2::ZERO,
                size: Vec2::ONE,
                from: -PICTURE + Vec2::Y * 0.0015,
                to: PICTURE + Vec2::Y * 0.0015,
            },
        );
        form.loft(&[ring(0.0150, 0.0006), ring(0.0153, 0.0010)]);
        let rows = form.steps(10, 3);
        form.fill(&ring(0.0153, 0.0010), rows);
        // The name, on a small lip under it.
        form.skin(BLACK, Lay::Grain(0));
        form.at(at(0.0, -HALF.y - 0.0045, 0.0060), |form| {
            form.slab_cut(Vec3::new(0.0780, 0.0110, 0.0060), 0.0030, 0.0010, 0.006)
        });
        form.skin(LIGHT, Lay::Grain(0));
        bits::badge(form, "witty.", Vec3::new(0.0, -HALF.y - 0.0035, 0.0089), 0.0078, 0.0009, 0.0005, 0.0);
        form.skin(LIT, Lay::Around);
        form.at(at(0.0330, -HALF.y - 0.0046, 0.0088), |form| {
            form.turned(&[(0.0007, 0.0), (0.0007, 0.0004), (0.0, 0.0006)], 12)
        });
        back(form);
    });
    easel(form);
    let points = [
        Vec3::new(-0.090, CY - 0.262, Z - 0.0420),
        Vec3::new(-0.088, CY - 0.300, Z - 0.0520),
        Vec3::new(-0.050, CY - 0.400, Z - 0.0900),
        Vec3::new(-0.016, 0.420, -0.2350),
        Vec3::new(-0.020, 0.200, -0.3320),
        Vec3::new(-0.024, 0.050, -0.3960),
        Vec3::new(-0.050, 0.0042, -0.4300),
        Vec3::new(-0.150, 0.0034, -0.4500),
        Vec3::new(-0.300, 0.0034, -0.4200),
        Vec3::new(-0.450, 0.0060, -0.4550),
    ];
    bits::cord(form, &points, 0.0033, SLEEVE);
    bits::plug(form, Vec3::new(-0.446, 0.0092, -0.4540), Vec3::new(-0.96, 0.03, -0.24), BLACK);
}

fn back(form: &mut Form) {
    form.at(at(0.0, 0.0, -0.0210) * Affine3A::from_rotation_y(PI), |form| {
        let turn = form.steps(6, 2);
        let sides = [form.steps(30, 8), form.steps(16, 5)];
        let ring = |half: Vec2, corner: f32, up: f32, z: f32| -> Ring {
            rounded(half, corner, turn, sides, z).into_iter().map(|p| p + Vec3::Y * up).collect()
        };
        form.skin(BLACK, Lay::Grain(0));
        form.fill(&ring(HALF - 0.0036, 0.0030, 0.0, -0.0002), form.steps(8, 3));
        // What works in it sits in the lower half, under a ribbed cover.
        form.skin(BACK, Lay::Grain(0));
        let (big, corner, low) = (Vec2::new(0.5300, 0.2150), 0.0240, -0.1100);
        let cover = [
            ring(big, corner, low, -0.0010),
            ring(big - 0.0010, corner, low, 0.0060),
            ring(big - 0.0040, corner, low, 0.0170),
            ring(big - 0.0090, corner - 0.004, low, 0.0250),
            ring(big - 0.0170, corner - 0.010, low, 0.0290),
        ];
        form.loft(&cover);
        form.fill(&cover[4], form.steps(12, 4));
        // The plate the easel takes hold of.
        form.at(at(0.0, 0.0, 0.0290), |form| {
            form.skin(STEEL, Lay::Grain(1));
            form.slab_cut(Vec3::new(0.2400, 0.2400, 0.0050), 0.0100, 0.0010, 0.02);
            for (k, (x, y)) in [(-0.1, 0.1), (0.1, 0.1), (-0.1, -0.1), (0.1, -0.1)].into_iter().enumerate() {
                screw(form, x, y, 0.0025, 0.0050, k as f32 * 1.4);
            }
        });
        form.skin(DARK, Lay::Grain(0));
        for row in 0..2 {
            for k in 0..54 {
                let x = (k as f32 - 26.5) * 0.0170;
                form.at(at(x, [0.0640, -0.2950][row], 0.0288), |form| {
                    form.slab(Vec3::new(0.0110, 0.0030, 0.0006), 0.0014, 0.0001)
                });
            }
        }
        // Its sockets, in a hollow at the side.
        form.at(at(-0.3500, -0.1700, 0.0290), |form| {
            let half = Vec2::new(0.0850, 0.02125);
            form.skin(PRINT, Lay::Art { corner: PORTS.0, size: PORTS.1, from: -half, to: half });
            form.slab_cut(Vec3::new(0.1700, 0.0425, 0.0010), 0.0020, 0.0002, 0.012);
            for k in 0..6 {
                let x = -0.0708 + 0.02833 * k as f32;
                let size = match k {
                    0..=2 => Vec2::new(0.0150, 0.0060),
                    3 => Vec2::new(0.0130, 0.0056),
                    4 => Vec2::new(0.0140, 0.0125),
                    _ => Vec2::new(0.0085, 0.0085),
                };
                form.at(at(x, -0.0040, 0.0005), |form| {
                    form.skin(CHROME, Lay::Grain(0));
                    form.slab(size.extend(0.0012), 0.0010, 0.0004);
                    form.skin(DARK, Lay::Grain(0));
                    form.slab((size - 0.0014).extend(0.0014), 0.0006, 0.0001);
                    form.skin(BLACK, Lay::Grain(0));
                    form.slab(Vec3::new(size.x * 0.66, 0.0012, 0.0018), 0.0002, 0.0002);
                });
            }
        });
        form.skin(
            PAPER,
            Lay::Art { corner: LABEL.0, size: LABEL.1, from: Vec2::new(-0.070, -0.035), to: Vec2::new(0.070, 0.035) },
        );
        form.at(at(0.3300, -0.1650, 0.0292), |form| {
            form.slab_cut(Vec3::new(0.1400, 0.0700, 0.0004), 0.0010, 0.0001, 0.02)
        });
        form.skin(RUBBER, Lay::Around);
        form.at(at(0.0900, -0.2500, 0.0285), |form| {
            form.turned(&[(0.0090, 0.0), (0.0088, 0.0030), (0.0060, 0.0040), (0.0036, 0.0040)], 24)
        });
    });
}

/// A leg of oak from its foot to its top, with round edges and a rubber sole.
fn leg(form: &mut Form, foot: Vec3, top: Vec3) {
    let long = foot.distance(top);
    form.at(towards(foot, top - foot), |form| {
        form.skin(OAK, Lay::Across);
        let n = form.steps(16, 5);
        let mut line = vec![(0.0, 0.0060), (0.0095, 0.0060), (0.0108, 0.0074)];
        line.extend((1..n).map(|k| {
            let t = k as f32 / n as f32;
            (0.0110 + 0.0060 * (t * PI).sin().powf(0.8), 0.0074 + (long - 0.0148) * t)
        }));
        line.extend([(0.0122, long - 0.0074), (0.0110, long - 0.0022), (0.0070, long), (0.0, long + 0.0004)]);
        form.turned(&line, 28);
        form.skin(RUBBER, Lay::Around);
        form.turned(&[(0.0, -0.0010), (0.0086, -0.0006), (0.0098, 0.0014), (0.0098, 0.0062)], 24);
    });
}

fn easel(form: &mut Form) {
    let back = Z - 0.0210 - 0.0290 - 0.0050;
    // Two legs in front, one behind, that meet behind the picture.
    let head = Vec3::new(0.0, CY + 0.170, back - 0.1000);
    for side in [-1.0_f32, 1.0] {
        leg(form, Vec3::new(side * 0.4300, 0.0, FOOT), head + Vec3::new(side * 0.0340, 0.0, 0.0220));
    }
    leg(form, Vec3::new(0.0, 0.0, -0.4200), head + Vec3::new(0.0, 0.0050, -0.0140));
    form.at(at(head.x, head.y - 0.0200, head.z + 0.0060) * Affine3A::from_rotation_x(-FRAC_PI_2), |form| {
        form.skin(ALUMINIUM, Lay::Grain(0));
        form.slab_cut(Vec3::new(0.1300, 0.0820, 0.0260), 0.0200, 0.0030, 0.012);
    });
    // The arm that carries the plate, and the bar between the front legs.
    form.skin(ALUMINIUM, Lay::Grain(1));
    form.at(at(0.0, CY + 0.0600, back - 0.0400), |form| {
        form.slab_cut(Vec3::new(0.0600, 0.2100, 0.0780), 0.0060, 0.0024, 0.02)
    });
    let y = 0.4400;
    let t = y / head.y;
    let x = 0.4300 + (0.0340 - 0.4300) * t;
    let z = FOOT + (head.z + 0.0220 - FOOT) * t;
    form.skin(OAK, Lay::Across);
    let path: Vec<Vec3> = (0..=8).map(|k| Vec3::new(x * (k as f32 / 4.0 - 1.0), y, z)).collect();
    form.bar(&path, 0.0085, 20);
    form.skin(ALUMINIUM, Lay::Across);
    let rear_y = 0.4400;
    let rear_z = -0.4200 + (head.z - 0.0140 + 0.4200) * rear_y / (head.y + 0.0050);
    form.bar(
        &[Vec3::new(0.0, y, z), Vec3::new(0.0, (y + rear_y) / 2.0, (z + rear_z) / 2.0), Vec3::new(0.0, rear_y, rear_z)],
        0.0045,
        16,
    );
}

/// A stick of aluminium with a ring and four keys.
fn remote(form: &mut Form) {
    let half = REMOTE_SIZE / 2.0;
    form.skin(LIGHT, Lay::Grain(1));
    form.slab_cut(Vec3::new(REMOTE_SIZE.x, REMOTE_SIZE.y, 0.0078), 0.0085, 0.0022, 0.006);
    form.skin(PRINT, Lay::Art { corner: REMOTE.0, size: REMOTE.1, from: -half, to: half });
    form.at(at(0.0, 0.0, 0.0037), |form| {
        form.slab_cut(Vec3::new(REMOTE_SIZE.x - 0.0050, REMOTE_SIZE.y - 0.0050, 0.0008), 0.0062, 0.0002, 0.005)
    });
    form.part(1, |form| {
        form.at(at(0.0, 0.0300, 0.0040), |form| {
            form.skin(BLACK, Lay::Around);
            form.turned(&[(0.0132, 0.0), (0.0131, 0.0005), (0.0124, 0.0009), (0.0095, 0.0006), (0.0068, 0.0002)], 56);
            form.skin(LIGHT, Lay::Around);
            form.turned(&[(0.0062, 0.0), (0.0061, 0.0006), (0.0055, 0.0009), (0.0, 0.0007)], 40);
        });
        form.skin(BLACK, Lay::Around);
        for (x, y) in [(-0.0085, 0.0070), (0.0085, 0.0070), (-0.0085, -0.0095), (-0.0085, -0.0260), (0.0, 0.0580)] {
            let r = if y > 0.05 { 0.0036 } else { 0.0056 };
            form.at(at(x, y, 0.0040), |form| {
                form.turned(&[(r, 0.0), (r * 0.99, 0.0006), (r * 0.90, 0.0010), (r * 0.5, 0.0008), (0.0, 0.0007)], 32)
            });
        }
        form.skin(BLACK, Lay::Grain(1));
        form.at(at(0.0085, -0.01775, 0.0042), |form| {
            form.slab_cut(Vec3::new(0.0112, 0.0277, 0.0018), 0.0055, 0.0006, 0.003)
        });
        form.skin(LIGHT, Lay::Grain(0));
        for (y, both) in [(-0.0095, true), (-0.0260, false)] {
            form.at(at(0.0085, y, 0.0052), |form| {
                form.slab(Vec3::new(0.0042, 0.0006, 0.0002), 0.0002, 0.00005);
                if both {
                    form.slab(Vec3::new(0.0006, 0.0042, 0.0002), 0.0002, 0.00005);
                }
            });
        }
    });
    form.skin(BLACK, Lay::Grain(0));
    form.at(at(0.0, half.y - 0.0002, 0.0), |form| form.slab(Vec3::new(0.0120, 0.0014, 0.0030), 0.0014, 0.0004));
}
