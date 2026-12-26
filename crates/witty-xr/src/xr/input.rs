//! The hands, from whichever controllers there are, or bare.

use glam::{Quat, Vec2, Vec3};
use openxr as xr;

use super::{pose, words};
use crate::hands::{Hand, Input};
use crate::space::Pose;

const SIDES: [&str; 2] = ["/user/hand/left", "/user/hand/right"];

pub struct Hands {
    set: xr::ActionSet,
    aim: xr::Action<xr::Posef>,
    grip: xr::Action<xr::Posef>,
    select: xr::Action<f32>,
    squeeze: xr::Action<f32>,
    stick: xr::Action<xr::Vector2f>,
    stick_in: xr::Action<bool>,
    first: xr::Action<bool>,
    second: xr::Action<bool>,
    menu: xr::Action<bool>,
    buzz: xr::Action<xr::Haptic>,
    paths: [xr::Path; 2],
    spaces: Vec<(xr::Space, xr::Space)>,
    trackers: Option<[xr::HandTracker; 2]>,
    pinched: [bool; 2],
    /// What the eyes look at, in a set of its own that is only read while the person wants it.
    eyes: Option<Eyes>,
}

struct Eyes {
    set: xr::ActionSet,
    gaze: xr::Action<xr::Posef>,
    space: Option<xr::Space>,
}

impl Eyes {
    fn new(instance: &xr::Instance) -> xr::Result<Self> {
        let set = instance.create_action_set("eyes", "Look to point", 0)?;
        let gaze = set.create_action::<xr::Posef>("look", "Where you look", &[])?;
        let path = instance.string_to_path("/user/eyes_ext/input/gaze_ext/pose")?;
        let profile = instance.string_to_path("/interaction_profiles/ext/eye_gaze_interaction")?;
        instance.suggest_interaction_profile_bindings(profile, &[xr::Binding::new(&gaze, path)])?;
        Ok(Self { set, gaze, space: None })
    }

    /// Where they look, while the headset can tell.
    fn read(&self, session: &xr::Session<xr::Vulkan>, base: &xr::Space, time: xr::Time) -> Option<Pose> {
        if !self.gaze.is_active(session, xr::Path::NULL).unwrap_or(false) {
            return None;
        }
        let found = self.space.as_ref()?.locate(base, time).ok()?;
        let all = xr::SpaceLocationFlags::POSITION_VALID
            | xr::SpaceLocationFlags::ORIENTATION_VALID
            | xr::SpaceLocationFlags::ORIENTATION_TRACKED;
        found.location_flags.contains(all).then(|| pose(found.pose))
    }
}

/// What a kind of controller has: the parts of its paths after each hand's, for the select, the squeeze, the stick, its
/// click, the first and second button of the left hand and of the right, and the menu of each.
struct Kind {
    profile: &'static str,
    select: &'static str,
    squeeze: Option<&'static str>,
    stick: Option<&'static str>,
    stick_in: Option<&'static str>,
    first: [Option<&'static str>; 2],
    second: [Option<&'static str>; 2],
    menu: [Option<&'static str>; 2],
    haptic: bool,
}

const NONE: Kind = Kind {
    profile: "",
    select: "input/select/click",
    squeeze: None,
    stick: None,
    stick_in: None,
    first: [None; 2],
    second: [None; 2],
    menu: [None; 2],
    haptic: true,
};

const TRIGGER: &str = "input/trigger/value";
const SQUEEZE: Option<&str> = Some("input/squeeze/value");
const CLICK: Option<&str> = Some("input/squeeze/click");
const STICK: Option<&str> = Some("input/thumbstick");
const STICK_IN: Option<&str> = Some("input/thumbstick/click");
const PAD: Option<&str> = Some("input/trackpad");
const PAD_IN: Option<&str> = Some("input/trackpad/click");
const MENU: Option<&str> = Some("input/menu/click");
const XA: [Option<&str>; 2] = [Some("input/x/click"), Some("input/a/click")];
const YB: [Option<&str>; 2] = [Some("input/y/click"), Some("input/b/click")];

fn kinds(exts: &xr::ExtensionSet) -> Vec<Kind> {
    let touch = |profile| Kind {
        profile,
        select: TRIGGER,
        squeeze: SQUEEZE,
        stick: STICK,
        stick_in: STICK_IN,
        first: XA,
        second: YB,
        menu: [MENU, None],
        haptic: true,
    };
    let mut all = vec![
        Kind { profile: "khr/simple_controller", menu: [MENU; 2], ..NONE },
        touch("oculus/touch_controller"),
        Kind {
            profile: "valve/index_controller",
            select: TRIGGER,
            squeeze: SQUEEZE,
            stick: STICK,
            stick_in: STICK_IN,
            first: [Some("input/a/click"); 2],
            second: [Some("input/b/click"); 2],
            // It has no menu button of its own: a press of the pad under the thumb is it.
            menu: [Some("input/trackpad/force"); 2],
            haptic: true,
        },
        Kind {
            profile: "htc/vive_controller",
            select: TRIGGER,
            squeeze: CLICK,
            stick: PAD,
            stick_in: None,
            second: [PAD_IN; 2],
            menu: [MENU; 2],
            ..NONE
        },
        Kind {
            profile: "microsoft/motion_controller",
            select: TRIGGER,
            squeeze: CLICK,
            stick: STICK,
            stick_in: STICK_IN,
            second: [PAD_IN; 2],
            menu: [MENU; 2],
            ..NONE
        },
    ];
    if exts.fb_touch_controller_pro {
        all.push(touch("facebook/touch_controller_pro"));
    }
    if exts.ext_hp_mixed_reality_controller {
        all.push(Kind { menu: [MENU; 2], stick_in: STICK_IN, ..touch("hp/mixed_reality_controller") });
    }
    if exts.meta_touch_controller_plus {
        all.push(touch("meta/touch_controller_plus"));
    }
    if exts.ext_samsung_odyssey_controller {
        all.push(Kind {
            profile: "samsung/odyssey_controller",
            select: TRIGGER,
            squeeze: CLICK,
            stick: STICK,
            stick_in: STICK_IN,
            second: [PAD_IN; 2],
            menu: [MENU; 2],
            ..NONE
        });
    }
    if exts.htc_vive_cosmos_controller_interaction {
        all.push(Kind { squeeze: CLICK, ..touch("htc/vive_cosmos_controller") });
    }
    if exts.htc_vive_focus3_controller_interaction {
        all.push(Kind { squeeze: CLICK, ..touch("htc/vive_focus3_controller") });
    }
    if exts.bd_controller_interaction {
        all.push(Kind { menu: [MENU; 2], ..touch("bytedance/pico_neo3_controller") });
        all.push(touch("bytedance/pico4_controller"));
    }
    if exts.bd_ultra_controller_interaction {
        all.push(touch("bytedance/pico_ultra_controller_bd"));
    }
    // The older way to be told of bare hands, where the newer isn't there.
    if exts.msft_hand_interaction && !exts.ext_hand_interaction {
        all.push(Kind {
            profile: "microsoft/hand_interaction",
            select: "input/select/value",
            squeeze: SQUEEZE,
            haptic: false,
            ..NONE
        });
    }
    if exts.ext_hand_interaction {
        all.push(Kind {
            profile: "ext/hand_interaction_ext",
            select: "input/pinch_ext/value",
            squeeze: Some("input/grasp_ext/value"),
            haptic: false,
            ..NONE
        });
    }
    all
}

impl Hands {
    pub fn new(
        instance: &xr::Instance,
        session: &xr::Session<xr::Vulkan>,
        exts: &xr::ExtensionSet,
        tracked: bool,
        eyes: bool,
    ) -> Result<Self, String> {
        let make = || -> xr::Result<Self> {
            let paths = [instance.string_to_path(SIDES[0])?, instance.string_to_path(SIDES[1])?];
            let set = instance.create_action_set("room", "In the room", 0)?;
            let hands = Self {
                aim: set.create_action("point", "Point", &paths)?,
                grip: set.create_action("hand", "Hand", &paths)?,
                select: set.create_action("choose", "Choose", &paths)?,
                squeeze: set.create_action("carry", "Carry", &paths)?,
                stick: set.create_action("scroll", "Scroll and step", &paths)?,
                stick_in: set.create_action("recentre", "Bring everything in front of me", &paths)?,
                first: set.create_action("choose_too", "Choose (button)", &paths)?,
                second: set.create_action("back", "Back", &paths)?,
                menu: set.create_action("menu", "Headset menu", &paths)?,
                buzz: set.create_action("buzz", "Buzz", &paths)?,
                spaces: Vec::new(),
                trackers: None,
                pinched: [false; 2],
                eyes: None,
                paths,
                set,
            };
            for kind in kinds(exts) {
                if let Err(error) = hands.suggest(instance, &kind) {
                    log::warn!("{} can't be used: {error}", kind.profile);
                }
            }
            let mut eyes = eyes
                .then(|| Eyes::new(instance))
                .and_then(|made| made.inspect_err(|error| log::warn!("The eyes can't be used: {error}")).ok());
            match &eyes {
                Some(eyes) => session.attach_action_sets(&[&hands.set, &eyes.set])?,
                None => session.attach_action_sets(&[&hands.set])?,
            }
            if let Some(eyes) = &mut eyes {
                eyes.space = eyes.gaze.create_space(session, xr::Path::NULL, xr::Posef::IDENTITY).ok();
            }
            let spaces = paths
                .iter()
                .map(|path| {
                    let still = xr::Posef::IDENTITY;
                    Ok((
                        hands.aim.create_space(session, *path, still)?,
                        hands.grip.create_space(session, *path, still)?,
                    ))
                })
                .collect::<xr::Result<_>>()?;
            let trackers = if tracked {
                let left = session.create_hand_tracker(xr::Hand::LEFT);
                left.and_then(|left| Ok([left, session.create_hand_tracker(xr::Hand::RIGHT)?])).ok()
            } else {
                None
            };
            Ok(Self { spaces, trackers, eyes, ..hands })
        };
        make().map_err(|error| words("The controllers", error))
    }

    fn suggest(&self, instance: &xr::Instance, kind: &Kind) -> xr::Result<()> {
        let mut all = Vec::new();
        for (at, side) in SIDES.iter().enumerate() {
            let path = |part: &str| instance.string_to_path(&format!("{side}/{part}"));
            all.push(xr::Binding::new(&self.aim, path("input/aim/pose")?));
            all.push(xr::Binding::new(&self.grip, path("input/grip/pose")?));
            all.push(xr::Binding::new(&self.select, path(kind.select)?));
            if let Some(part) = kind.squeeze {
                all.push(xr::Binding::new(&self.squeeze, path(part)?));
            }
            if let Some(part) = kind.stick {
                all.push(xr::Binding::new(&self.stick, path(part)?));
            }
            let clicks = [
                (&self.stick_in, kind.stick_in),
                (&self.first, kind.first[at]),
                (&self.second, kind.second[at]),
                (&self.menu, kind.menu[at]),
            ];
            for (action, part) in clicks {
                if let Some(part) = part {
                    all.push(xr::Binding::new(action, path(part)?));
                }
            }
            if kind.haptic {
                all.push(xr::Binding::new(&self.buzz, path("output/haptic")?));
            }
        }
        let profile = instance.string_to_path(&format!("/interaction_profiles/{}", kind.profile))?;
        instance.suggest_interaction_profile_bindings(profile, &all)
    }

    /// What the hands do at a time, and with `look` where the eyes are.
    pub fn read(
        &mut self,
        session: &xr::Session<xr::Vulkan>,
        base: &xr::Space,
        head: Option<Pose>,
        time: xr::Time,
        look: bool,
    ) -> Input {
        let eyes = self.eyes.as_ref().filter(|_| look);
        let mut sets = vec![xr::ActiveActionSet::new(&self.set)];
        sets.extend(eyes.map(|eyes| xr::ActiveActionSet::new(&eyes.set)));
        if session.sync_actions(&sets).is_err() {
            return Input::default();
        }
        let mut out = Input { eyes: eyes.and_then(|eyes| eyes.read(session, base, time)), ..Input::default() };
        for at in 0..2 {
            let path = self.paths[at];
            let float = |action: &xr::Action<f32>| action.state(session, path).map_or(0.0, |s| s.current_state);
            let click = |action: &xr::Action<bool>| action.state(session, path).is_ok_and(|s| s.current_state);
            let place = |space: &xr::Space| {
                let found = space.locate(base, time).ok()?;
                let both = xr::SpaceLocationFlags::POSITION_VALID | xr::SpaceLocationFlags::ORIENTATION_VALID;
                found.location_flags.contains(both).then(|| pose(found.pose))
            };
            let there = |action: &xr::Action<xr::Posef>| action.is_active(session, path).unwrap_or(false);
            let (aim, grip) = &self.spaces[at];
            let stick =
                self.stick.state(session, path).map_or(Vec2::ZERO, |s| Vec2::new(s.current_state.x, s.current_state.y));
            let mut hand = Hand {
                aim: there(&self.aim).then(|| place(aim)).flatten(),
                grip: there(&self.grip).then(|| place(grip)).flatten(),
                select: float(&self.select),
                squeeze: float(&self.squeeze),
                stick,
                stick_in: click(&self.stick_in),
                first: click(&self.first),
                second: click(&self.second),
                menu: click(&self.menu),
                joints: None,
                mouse: false,
            };
            // Joints also come from some controllers, as a guess of the fingers around them: those are drawn as controllers.
            let bare = !there(&self.grip) || self.is_bare(session, path);
            let joints = self.trackers.as_ref().filter(|_| bare).and_then(|trackers| {
                let found = base.locate_hand_joints(&trackers[at], time).ok()??;
                let mut joints = Box::new([(Vec3::ZERO, 0.0); 26]);
                for (to, from) in joints.iter_mut().zip(found.iter()) {
                    if !from.location_flags.contains(xr::SpaceLocationFlags::POSITION_VALID) {
                        return None;
                    }
                    *to = (pose(from.pose).at, from.radius);
                }
                Some(joints)
            });
            if let Some(joints) = &joints {
                by_joints(&mut hand, joints, head, at == 0, &mut self.pinched[at]);
            }
            hand.joints = joints;
            if hand.aim.is_some() || hand.grip.is_some() || hand.joints.is_some() {
                out.hands[at] = Some(hand);
            }
        }
        out
    }

    fn is_bare(&self, session: &xr::Session<xr::Vulkan>, path: xr::Path) -> bool {
        let profile = session.current_interaction_profile(path).unwrap_or(xr::Path::NULL);
        profile == xr::Path::NULL
            || session
                .instance()
                .path_to_string(profile)
                .is_ok_and(|name| name.contains("hand_interaction") || name.contains("simple_controller"))
    }

    pub fn buzz(&self, session: &xr::Session<xr::Vulkan>, hand: usize, strength: f32) {
        let event = xr::HapticVibration::new()
            .amplitude(strength.clamp(0.0, 1.0))
            .duration(xr::Duration::from_nanos(18_000_000))
            .frequency(xr::FREQUENCY_UNSPECIFIED);
        let _ = self.buzz.apply_feedback(session, self.paths[hand], &event);
    }
}

const PALM: usize = 0;
const THUMB: usize = 5;
const FINGER: usize = 10;
const KNUCKLE: usize = 7;
const LITTLE: usize = 22;

/// Fills in what a runtime doesn't say of a bare hand: how far it is pinched, where it points, and the sign for the menu
/// (the left palm to the eyes, and a pinch).
fn by_joints(hand: &mut Hand, joints: &[(Vec3, f32); 26], head: Option<Pose>, left: bool, was: &mut bool) {
    let apart = joints[THUMB].0.distance(joints[FINGER].0);
    // 15 mm is touching, as joints are inside the fingers; 45 mm is open.
    let pinch = ((0.045 - apart) / 0.030).clamp(0.0, 1.0);
    hand.select = hand.select.max(pinch);
    if let Some(head) = head {
        if hand.aim.is_none() {
            // From a shoulder through the knuckle: steadier than the fingers, which move as they pinch.
            let side = Quat::from_rotation_y(head.heading()) * Vec3::X * if left { -0.17 } else { 0.17 };
            let shoulder = head.at + side - Vec3::Y * 0.20;
            let along = (joints[KNUCKLE].0 - shoulder).normalize_or(Vec3::NEG_Z);
            hand.aim = Some(Pose::new(joints[KNUCKLE].0, looking(along)));
        }
        let across = joints[LITTLE].0 - joints[KNUCKLE].0;
        let up = joints[KNUCKLE].0 - joints[1].0;
        let palm = if left { across.cross(up) } else { up.cross(across) }.normalize_or_zero();
        let to_eyes = (head.at - joints[PALM].0).normalize_or_zero();
        let faces = palm.dot(to_eyes) > 0.75;
        if faces {
            // A palm to the face points at nothing.
            hand.aim = None;
            let sign = left && pinch > 0.8;
            hand.menu |= sign && !*was;
            *was = pinch > 0.4;
            hand.select = 0.0;
        } else {
            *was = pinch > 0.4;
        }
    }
}

/// A turn whose -z is this way, and upright.
fn looking(along: Vec3) -> Quat {
    let turn = (-along.x).atan2(-along.z);
    Quat::from_rotation_y(turn) * Quat::from_rotation_x(along.y.clamp(-1.0, 1.0).asin())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whichever controller is held, and in whichever hand: back, and the menu by its button or by the stick held in.
    #[test]
    fn either_hand_reaches_everything() {
        let exts = xr::ExtensionSet {
            ext_hp_mixed_reality_controller: true,
            ext_samsung_odyssey_controller: true,
            fb_touch_controller_pro: true,
            meta_touch_controller_plus: true,
            htc_vive_cosmos_controller_interaction: true,
            htc_vive_focus3_controller_interaction: true,
            bd_controller_interaction: true,
            bd_ultra_controller_interaction: true,
            ..Default::default()
        };
        let all = kinds(&exts);
        assert_eq!(all.len(), 14);
        for kind in all.iter().filter(|kind| kind.haptic) {
            for side in 0..2 {
                assert!(kind.menu[side].or(kind.stick_in).is_some(), "{} {side}", kind.profile);
                // The plainest kind has no other button: the row under the panel goes back.
                assert!(kind.second[side].is_some() || kind.profile.starts_with("khr"), "{} {side}", kind.profile);
            }
        }
    }

    #[test]
    fn a_hand_points_where_it_is_held() {
        for along in [Vec3::new(0.3, -0.2, -1.0), Vec3::new(-0.8, 0.5, 0.1)] {
            let along = along.normalize();
            assert!((looking(along) * Vec3::NEG_Z).distance(along) < 1e-4);
        }
    }

    /// The left hand held up with its palm to the eyes: fingers up, thumb out to the left.
    #[test]
    fn a_palm_to_the_eyes_and_a_pinch_is_the_menu() {
        let mut joints = [(Vec3::new(0.0, 1.4, -0.4), 0.01); 26];
        joints[1].0 = Vec3::new(0.0, 1.32, -0.4);
        joints[KNUCKLE].0 = Vec3::new(-0.03, 1.44, -0.4);
        joints[LITTLE].0 = Vec3::new(0.04, 1.42, -0.4);
        joints[THUMB].0 = Vec3::new(-0.05, 1.45, -0.38);
        joints[FINGER].0 = Vec3::new(-0.05, 1.455, -0.38);
        let head = Pose::new(Vec3::new(0.0, 1.5, 0.0), Quat::IDENTITY);
        let open = Hand {
            aim: None,
            grip: None,
            select: 0.0,
            squeeze: 0.0,
            stick: Vec2::ZERO,
            stick_in: false,
            first: false,
            second: false,
            menu: false,
            joints: None,
            mouse: false,
        };
        let (mut hand, mut was) = (open.clone(), false);
        by_joints(&mut hand, &joints, Some(head), true, &mut was);
        assert!(hand.menu && hand.aim.is_none() && hand.select == 0.0);
        // Held, it isn't pressed again.
        let mut hand = open;
        by_joints(&mut hand, &joints, Some(head), true, &mut was);
        assert!(!hand.menu);
    }
}
