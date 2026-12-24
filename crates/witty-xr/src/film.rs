//! What shape a film's picture has: flat, 180° or 360°, and whether it has a picture for each eye. From what the server
//! says, then what the names of the file and its folder say, then the shape of the frame.

use glam::Vec2;

use crate::prefs::Prefs;
use crate::space::{Part, Shape, WHOLE};

/// How the two eyes' pictures are stored in the frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stereo {
    #[default]
    Mono,
    /// The left eye's on the left.
    SideBySide,
    /// The left eye's on top.
    OverUnder,
}

/// How much of the view the picture covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// An ordinary screen.
    #[default]
    Flat,
    /// 180°: the half ahead.
    Half,
    /// 360°: all around.
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub stereo: Stereo,
    pub view: View,
    /// The right eye's picture is where the left eye's usually is.
    pub swapped: bool,
    /// Each eye has a whole picture, not a squeezed one.
    pub full: bool,
}

/// The 3D the server says a film is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerStereo {
    Sbs,
    Tab,
    /// Two views in one video stream, of which the player decodes one.
    Mvc,
}

impl From<witty_client::Stereo3d> for ServerStereo {
    fn from(said: witty_client::Stereo3d) -> Self {
        match said {
            witty_client::Stereo3d::Sbs => Self::Sbs,
            witty_client::Stereo3d::Tab => Self::Tab,
            witty_client::Stereo3d::Mvc => Self::Mvc,
        }
    }
}

/// What the file itself says of a picture around the person, where something reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spherical {
    Half,
    Full,
}

/// All that is known of a film.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hints<'a> {
    pub title: &'a str,
    pub file_name: Option<&'a str>,
    /// The folder the file is in.
    pub path_folder: Option<&'a str>,
    pub server_stereo: Option<ServerStereo>,
    pub spherical: Option<Spherical>,
    /// The frame's size in pixels, 0 while it isn't known.
    pub width: u32,
    pub height: u32,
    /// The shape of one pixel, as width to height. A 0 means square.
    pub sample: (u32, u32),
}

/// Why a layout was chosen, as a sentence for the menu.
pub type Why = String;

/// What one name says.
#[derive(Clone, Copy, Default)]
struct Said {
    stereo: Option<Stereo>,
    view: Option<View>,
    full: Option<bool>,
    swapped: bool,
    three_d: bool,
    fisheye: bool,
}

/// A name in its words, small letters.
fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

/// A word that says the name is about 3D or a picture around the person, so that short words beside it mean it too.
fn company(word: &str) -> bool {
    matches!(
        word,
        "3d" | "3dh"
            | "3dv"
            | "180"
            | "360"
            | "vr"
            | "vr180"
            | "vr360"
            | "180vr"
            | "360vr"
            | "180x180"
            | "360x180"
            | "mono360"
            | "mono180"
            | "equirect"
            | "equirectangular"
            | "half"
            | "full"
    )
}

/// The frame's width to its height, as it is shown. 0 when its size isn't known.
fn frame_shape(width: u32, height: u32, sample: (u32, u32)) -> f32 {
    if width == 0 || height == 0 {
        return 0.0;
    }
    let pixel = if sample.0 == 0 || sample.1 == 0 { 1.0 } else { sample.0 as f32 / sample.1 as f32 };
    width as f32 * pixel / height as f32
}

fn near(shape: f32, to: f32) -> bool {
    (shape - to).abs() <= to * 0.05
}

/// Reads one name. `beside` says that some name has a word of `company`, `vr` that one has a word that makes a bare
/// 180 or 360 mean degrees.
fn read(words: &[String], beside: bool, vr: bool, shape: f32) -> Said {
    let mut said = Said::default();
    let wide = shape > 2.6 || near(shape, 2.0);
    let tall = shape > 0.0 && shape < 1.2;
    for (at, word) in words.iter().enumerate() {
        let before = at.checked_sub(1).map(|at| words[at].as_str());
        let next = words.get(at + 1).map(String::as_str);
        let after = words.get(at + 2).map(String::as_str);
        // "Half-SBS", "H.OU" and "Full_SBS" are two words.
        let size = match before {
            Some("h" | "half") => Some(false),
            Some("f" | "full") => Some(true),
            _ => None,
        };
        let mut stereo = |stereo: Stereo, full: Option<bool>| {
            said.stereo = Some(stereo);
            said.full = full.or(said.full);
            said.three_d = true;
        };
        match word.as_str() {
            "sbs" => stereo(Stereo::SideBySide, size),
            "hsbs" | "halfsbs" => stereo(Stereo::SideBySide, Some(false)),
            "fsbs" | "fullsbs" => stereo(Stereo::SideBySide, Some(true)),
            "3dh" => stereo(Stereo::SideBySide, None),
            "3dv" => stereo(Stereo::OverUnder, None),
            "hou" | "htab" | "halfou" | "halftab" => stereo(Stereo::OverUnder, Some(false)),
            "fou" | "ftab" | "fullou" | "fulltab" => stereo(Stereo::OverUnder, Some(true)),
            "sidebyside" => stereo(Stereo::SideBySide, size),
            "side" if next == Some("by") && after == Some("side") => stereo(Stereo::SideBySide, size),
            "overunder" | "topbottom" => stereo(Stereo::OverUnder, size),
            "over" if next == Some("under") && beside => stereo(Stereo::OverUnder, size),
            "top" if next == Some("bottom") && beside => stereo(Stereo::OverUnder, size),
            // Short enough to be an ordinary word: not the first one, and with something that agrees.
            "lr" | "rl" if at > 0 && (beside || wide) => {
                stereo(Stereo::SideBySide, size);
                said.swapped = word == "rl";
            }
            "ou" | "tab" | "tb" if at > 0 && (beside || tall || size.is_some()) => stereo(Stereo::OverUnder, size),
            // "BT.709" and "BT.2020" are about colour.
            "bt" if at > 0 && (beside || tall) && !matches!(next, Some("601" | "709" | "2020" | "2100")) => {
                stereo(Stereo::OverUnder, size);
                said.swapped = true;
            }
            "3d" => said.three_d = true,
            "180x180" | "vr180" | "180vr" => said.view = Some(View::Half),
            "vr360" | "360vr" | "360x180" => said.view = Some(View::Full),
            "mono360" | "mono180" => {
                said.view = Some(if word == "mono360" { View::Full } else { View::Half });
                said.stereo = Some(Stereo::Mono);
            }
            "equirect" | "equirectangular" => said.view = said.view.or(Some(View::Full)),
            "180" | "360" if vr || near(shape, 2.0) || near(shape, 1.0) => {
                said.view = Some(if word == "180" { View::Half } else { View::Full });
            }
            "mono" if beside => said.stereo = Some(Stereo::Mono),
            "fisheye" | "fisheye180" | "fisheye190" | "fisheye200" | "mkx200" | "mkx220" | "vrca220" | "rf52" => {
                said.fisheye = true;
            }
            _ => {}
        }
    }
    said
}

fn words_for(layout: &Layout) -> String {
    let view = match layout.view {
        View::Flat => "",
        View::Half => "180°",
        View::Full => "360°",
    };
    let stereo = match layout.stereo {
        Stereo::Mono => "",
        Stereo::SideBySide => "side by side",
        Stereo::OverUnder => "top and bottom",
    };
    let mut all = [view, stereo].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ");
    if all.is_empty() {
        all.push_str("flat");
    }
    if layout.swapped {
        all.push_str(", eyes swapped");
    }
    all
}

/// The layout of a film, and why.
pub fn find(hints: &Hints<'_>) -> (Layout, Why) {
    let shape = frame_shape(hints.width, hints.height, hints.sample);
    // The file's name counts most, then its folder's, then the title.
    let names = [
        ("The file's name", words(hints.file_name.unwrap_or_default())),
        ("The folder's name", words(hints.path_folder.unwrap_or_default())),
        ("The title", words(hints.title)),
    ];
    let all = || names.iter().flat_map(|(_, words)| words.iter().map(String::as_str));
    let beside = hints.server_stereo.is_some() || hints.spherical.is_some() || all().any(company);
    let vr = hints.spherical.is_some()
        || all().any(|word| {
            matches!(
                word,
                "vr" | "vr180"
                    | "vr360"
                    | "180vr"
                    | "360vr"
                    | "equirect"
                    | "equirectangular"
                    | "3d"
                    | "3dh"
                    | "3dv"
                    | "sbs"
                    | "hsbs"
                    | "fsbs"
                    | "halfsbs"
                    | "fullsbs"
                    | "hou"
                    | "fou"
                    | "ou"
                    | "tab"
                    | "tb"
                    | "bt"
                    | "lr"
                    | "rl"
                    | "mono"
            )
        });
    let mut said = Said::default();
    let mut from = None;
    for (who, words) in &names {
        let one = read(words, beside, vr, shape);
        if from.is_none() && (one.stereo.is_some() || one.view.is_some()) {
            from = Some(*who);
        }
        said.stereo = said.stereo.or(one.stereo);
        said.view = said.view.or(one.view);
        said.full = said.full.or(one.full);
        said.swapped |= one.swapped;
        said.three_d |= one.three_d;
        said.fisheye |= one.fisheye;
    }

    if said.fisheye && hints.spherical.is_none() {
        let why = "The name says fisheye, which isn't supported: shown flat".to_owned();
        return (Layout { full: true, ..Layout::default() }, why);
    }

    let view = match hints.spherical {
        Some(Spherical::Half) => View::Half,
        Some(Spherical::Full) => View::Full,
        None => said.view.unwrap_or_default(),
    };
    let mut guessed = false;
    let stereo = match hints.server_stereo {
        Some(ServerStereo::Sbs) => Stereo::SideBySide,
        Some(ServerStereo::Tab) => Stereo::OverUnder,
        Some(ServerStereo::Mvc) => Stereo::Mono,
        None => said.stereo.unwrap_or_else(|| {
            // Nobody says how the eyes are stored: only a frame that can be nothing else is taken for two pictures.
            let found = match view {
                View::Half if near(shape, 2.0) => Stereo::SideBySide,
                View::Full if near(shape, 1.0) => Stereo::OverUnder,
                View::Flat if said.three_d && shape > 2.6 => Stereo::SideBySide,
                View::Flat if said.three_d && shape > 0.0 && shape < 1.2 => Stereo::OverUnder,
                _ => Stereo::Mono,
            };
            guessed = found != Stereo::Mono;
            found
        }),
    };
    // A picture around the person is mapped by angle, so nothing about it is squeezed.
    let full = view != View::Flat
        || match stereo {
            Stereo::Mono => true,
            Stereo::SideBySide => said.full.unwrap_or(shape > 2.6),
            Stereo::OverUnder => said.full.unwrap_or(shape > 0.0 && shape < 1.2),
        };
    let layout = Layout { stereo, view, swapped: said.swapped && stereo != Stereo::Mono, full };

    let why = if hints.server_stereo == Some(ServerStereo::Mvc) {
        "The server says multi-view 3D, of which one eye is shown".to_owned()
    } else if hints.server_stereo.is_some() {
        format!("The server says {}", words_for(&layout))
    } else if hints.spherical.is_some() {
        format!("The file says {}", words_for(&layout))
    } else if let Some(who) = from {
        let and = if guessed { ", and the frame's shape" } else { "" };
        format!("{who} says {}{and}", words_for(&layout))
    } else if guessed {
        format!("The name says 3D and the frame's shape means {}", words_for(&layout))
    } else if said.three_d {
        "The name says 3D but not how: shown flat".to_owned()
    } else {
        "Nothing says it is anything but flat".to_owned()
    };
    (layout, why)
}

/// What the left and the right eye see of the frame.
pub fn parts(layout: &Layout) -> [Part; 2] {
    let [first, second] = match layout.stereo {
        Stereo::Mono => [WHOLE, WHOLE],
        Stereo::SideBySide => [[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]],
        Stereo::OverUnder => [[0.0, 0.0, 1.0, 0.5], [0.0, 0.5, 1.0, 0.5]],
    };
    if layout.swapped { [second, first] } else { [first, second] }
}

/// The width to the height one eye's picture is shown in, for a frame of this size with pixels of this shape.
pub fn shape_of(layout: &Layout, width: u32, height: u32, sample: (u32, u32)) -> f32 {
    match layout.view {
        View::Half => return 1.0,
        View::Full => return 2.0,
        View::Flat => {}
    }
    let shape = frame_shape(width, height, sample);
    let shape = if shape > 0.0 { shape } else { 16.0 / 9.0 };
    match layout.stereo {
        Stereo::SideBySide if layout.full => shape / 2.0,
        Stereo::OverUnder if layout.full => shape * 2.0,
        _ => shape,
    }
}

/// The surface the film is shown on: half a sphere, a whole one, or the cinema's screen as the person likes it, whose
/// picture is `aspect` wide to 1 high.
pub fn surface(layout: &Layout, prefs: &Prefs, aspect: f32) -> Shape {
    match layout.view {
        View::Half => Shape::HALF,
        View::Full => Shape::FULL,
        View::Flat => {
            let width = 2.0 * prefs.distance * (prefs.screen.to_radians() / 2.0).tan();
            let radius = if prefs.curve > 0.0 { prefs.distance / prefs.curve } else { f32::INFINITY };
            Shape::Panel { size: Vec2::new(width, width / aspect.max(0.1)), radius }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(file: &str, width: u32, height: u32) -> Layout {
        find(&Hints { file_name: Some(file), width, height, ..Hints::default() }).0
    }

    fn is(layout: Layout, stereo: Stereo, view: View, swapped: bool, full: bool) {
        assert_eq!(layout, Layout { stereo, view, swapped, full });
    }

    #[test]
    fn names_as_they_are_used() {
        use Stereo::{Mono, OverUnder as Ou, SideBySide as Sbs};
        use View::{Flat, Full, Half};
        for name in ["walk.SBS.mkv", "walk.HSBS.mkv", "walk.H-SBS.mkv", "walk Half-SBS.mkv", "walk_3D_LR.mp4"] {
            is(named(name, 1920, 1080), Sbs, Flat, false, false);
        }
        for name in ["walk.FSBS.mkv", "walk.Full.SBS.mkv"] {
            is(named(name, 3840, 1080), Sbs, Flat, false, true);
        }
        for name in ["walk.OU.3D.mkv", "walk.3D.TAB.mkv", "walk.HOU.mkv", "walk_3D_TB.mp4", "walk.H-OU.mkv"] {
            is(named(name, 1920, 1080), Ou, Flat, false, false);
        }
        is(named("walk.FOU.mkv", 1920, 2160), Ou, Flat, false, true);
        is(named("walk.3D.RL.mkv", 1920, 1080), Sbs, Flat, true, false);
        is(named("walk.3D.BT.mkv", 1920, 1080), Ou, Flat, true, false);
        is(named("beach_180_LR.mp4", 0, 0), Sbs, Half, false, true);
        is(named("beach_180x180_3dh_LR.mp4", 5760, 2880), Sbs, Half, false, true);
        is(named("beach_360_TB.mp4", 3840, 3840), Ou, Full, false, true);
        is(named("beach VR180.mp4", 3840, 1920), Sbs, Half, false, true);
        is(named("beach_mono360.mp4", 3840, 1920), Mono, Full, false, true);
        is(named("beach.equirect.mp4", 4096, 2048), Mono, Full, false, true);
        is(named("beach_360.mp4", 4096, 2048), Mono, Full, false, true);
    }

    #[test]
    fn ordinary_names_stay_flat() {
        for name in [
            "tab.mkv",
            "the open tab.mkv",
            "subsbscribe.mkv",
            "holiday.2036.mkv",
            "lap 180.mkv",
            "360 days.mkv",
            "clip.360p.mp4",
            "sunset.BT.2020.mkv",
            "bt garden.mkv",
            "garden 3D.mkv",
        ] {
            let layout = named(name, 1920, 1080);
            assert_eq!((layout.stereo, layout.view), (Stereo::Mono, View::Flat), "{name}");
        }
        let layout = named("city.3840.mkv", 3840, 1920);
        assert_eq!(layout.view, View::Flat);
    }

    #[test]
    fn the_frame_decides_what_a_3d_name_leaves_open() {
        is(named("garden.3D.mkv", 3840, 1080), Stereo::SideBySide, View::Flat, false, true);
        is(named("garden.3D.mkv", 1920, 2160), Stereo::OverUnder, View::Flat, false, true);
    }

    #[test]
    fn the_server_and_the_folder() {
        let hints = Hints {
            file_name: Some("walk.OU.3D.mkv"),
            server_stereo: Some(ServerStereo::Sbs),
            width: 1920,
            height: 1080,
            ..Hints::default()
        };
        let (layout, why) = find(&hints);
        assert_eq!(layout.stereo, Stereo::SideBySide);
        assert_eq!(why, "The server says side by side");
        let hints = Hints { file_name: Some("beach_LR.mp4"), path_folder: Some("VR180"), ..Hints::default() };
        let (layout, why) = find(&hints);
        assert_eq!((layout.stereo, layout.view), (Stereo::SideBySide, View::Half));
        assert_eq!(why, "The file's name says 180°, side by side");
        let (layout, why) = find(&Hints { file_name: Some("beach_fisheye_180_LR.mp4"), ..Hints::default() });
        assert_eq!(layout.view, View::Flat);
        assert!(why.contains("fisheye"));
    }

    #[test]
    fn eyes_and_shapes() {
        let layout = Layout { stereo: Stereo::SideBySide, swapped: true, ..Layout::default() };
        assert_eq!(parts(&layout)[0], [0.5, 0.0, 0.5, 1.0]);
        assert!((shape_of(&layout, 1920, 1080, (1, 1)) - 16.0 / 9.0).abs() < 1e-3);
        let layout = Layout { full: true, ..layout };
        assert!((shape_of(&layout, 3840, 1080, (0, 0)) - 16.0 / 9.0).abs() < 1e-3);
        let around = Layout { view: View::Half, ..layout };
        assert_eq!(surface(&around, &Prefs::default(), 1.0), Shape::HALF);
        assert!(
            matches!(surface(&Layout::default(), &Prefs::default(), 2.0), Shape::Panel { size, .. } if size.x > size.y)
        );
    }
}
