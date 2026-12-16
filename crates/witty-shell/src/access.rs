//! The scene as a screen reader's tree, and each system's adapter for it.

use std::collections::HashMap;

use accesskit::{Action as Asked, Node, NodeId as Id, Rect, Role as Says, TreeId, TreeInfo, TreeUpdate};
use witty_scene::{NodeId, Role, Scene};

pub fn tree(scene: &Scene, scale: f32, focused: Option<NodeId>) -> TreeUpdate {
    let bounds = |rect: witty_scene::Rect| {
        let pixel = |points: f32| f64::from(points * scale);
        Rect { x0: pixel(rect.x), y0: pixel(rect.y), x1: pixel(rect.right()), y1: pixel(rect.bottom()) }
    };
    let mut nodes: Vec<(Id, Node)> = Vec::new();
    let mut children = Vec::new();
    let mut places: HashMap<NodeId, usize> = HashMap::new();
    for node in &scene.nodes {
        let Some(access) = &node.access else { continue };
        let mut spoken = Node::new(match access.role {
            Role::Group => Says::Group,
            Role::Heading => Says::Heading,
            Role::Text => Says::Label,
            Role::Button => Says::Button,
            Role::Link => Says::Link,
            Role::Image => Says::Image,
            Role::TextField => Says::TextInput,
            Role::Slider => Says::Slider,
            Role::Alert => Says::Alert,
            Role::Main => Says::Main,
            Role::List => Says::List,
            Role::ListItem => Says::ListItem,
            Role::Tab => Says::Tab,
            Role::Toolbar => Says::Toolbar,
            Role::Progress => Says::ProgressIndicator,
        });
        if access.level > 0 {
            spoken.set_level(access.level.into());
        }
        if let Some((at, all)) = access.place {
            spoken.set_position_in_set(at);
            spoken.set_size_of_set(all);
        }
        // Plain text is its own content; everything else has a name.
        match access.role {
            Role::Text => spoken.set_value(access.label.as_str()),
            _ => spoken.set_label(access.label.as_str()),
        }
        if let Some(value) = &access.value {
            match access.role {
                Role::Button | Role::Link | Role::Text | Role::ListItem => spoken.set_description(value.as_str()),
                _ => spoken.set_value(value.as_str()),
            }
        }
        spoken.set_bounds(bounds(scene.on_screen(node).0));
        if node.action.is_some() {
            spoken.add_action(Asked::Click);
        }
        if node.focus.is_some() {
            spoken.add_action(Asked::Focus);
        }
        if node.scroller.is_some() {
            spoken.add_action(Asked::ScrollIntoView);
        }
        let id = Id(node.id.0);
        let inside = access.parent.and_then(|parent| places.get(&parent)).copied();
        match inside {
            Some(parent) => nodes[parent].1.push_child(id),
            None => children.push(id),
        }
        places.insert(node.id, nodes.len());
        nodes.push((id, spoken));
    }
    let focus = focused.filter(|id| places.contains_key(id)).unwrap_or(NodeId::ROOT);
    let focus = Id(focus.0);

    let mut window = Node::new(Says::Window);
    window.set_label(scene.title.as_str());
    window.set_bounds(bounds(witty_scene::Rect::new(0.0, 0.0, scene.size.0, scene.size.1)));
    window.set_children(children);
    nodes.push((Id(NodeId::ROOT.0), window));
    TreeUpdate { nodes, tree: Some(TreeInfo::new(Id(NodeId::ROOT.0))), tree_id: TreeId::ROOT, focus }
}

pub use system::Adapter;
#[cfg(target_os = "android")]
pub use system::leave;

/// What screen readers ask for, kept until the window's thread gets to it.
#[derive(Clone)]
pub struct Requests {
    pub queue: std::sync::Arc<std::sync::Mutex<Vec<Request>>>,
    pub waker: crate::Waker,
}

pub enum Request {
    /// A screen reader has started, and needs the whole tree.
    Tree,
    Do(Asked, NodeId),
}

impl Requests {
    fn push(&self, request: Request) {
        self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(request);
        self.waker.wake();
    }
}

impl accesskit::ActivationHandler for Requests {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.push(Request::Tree);
        None
    }
}

impl accesskit::ActionHandler for Requests {
    fn do_action(&mut self, request: accesskit::ActionRequest) {
        self.push(Request::Do(request.action, NodeId(request.target_node.0)));
    }
}

impl accesskit::DeactivationHandler for Requests {
    fn deactivate_accessibility(&mut self) {}
}

#[cfg(target_os = "macos")]
mod system {
    use raw_window_handle::RawWindowHandle;

    pub struct Adapter(accesskit_macos::SubclassingAdapter);

    impl Adapter {
        pub fn new(
            _: &dyn winit::event_loop::ActiveEventLoop,
            window: RawWindowHandle,
            requests: super::Requests,
        ) -> Option<Self> {
            let RawWindowHandle::AppKit(handle) = window else { return None };
            // SAFETY: the view is the window's own, which outlives this adapter, and this is the main thread.
            let adapter = unsafe {
                accesskit_macos::SubclassingAdapter::new(handle.ns_view.as_ptr(), requests.clone(), requests)
            };
            Some(Self(adapter))
        }

        pub fn update(&mut self, tree: impl FnOnce() -> accesskit::TreeUpdate) {
            if let Some(events) = self.0.update_if_active(tree) {
                events.raise();
            }
        }

        pub fn window_focus(&mut self, focused: bool) {
            if let Some(events) = self.0.update_view_focus_state(focused) {
                events.raise();
            }
        }
    }
}

#[cfg(target_os = "ios")]
mod system {
    use raw_window_handle::RawWindowHandle;

    pub struct Adapter(accesskit_ios::SubclassingAdapter);

    impl Adapter {
        pub fn new(
            _: &dyn winit::event_loop::ActiveEventLoop,
            window: RawWindowHandle,
            requests: super::Requests,
        ) -> Option<Self> {
            let RawWindowHandle::UiKit(handle) = window else { return None };
            // SAFETY: the view is the window's own, which outlives this adapter, and this is the main thread.
            let adapter = unsafe {
                accesskit_ios::SubclassingAdapter::new(
                    handle.ui_view.as_ptr(),
                    requests.clone(),
                    requests.clone(),
                    requests,
                )
            };
            Some(Self(adapter))
        }

        pub fn update(&mut self, tree: impl FnOnce() -> accesskit::TreeUpdate) {
            if let Some(events) = self.0.update_if_active(tree) {
                events.raise();
            }
        }

        pub fn window_focus(&mut self, _: bool) {}
    }
}

#[cfg(windows)]
mod system {
    use raw_window_handle::RawWindowHandle;

    pub struct Adapter(accesskit_windows::SubclassingAdapter);

    impl Adapter {
        pub fn new(
            _: &dyn winit::event_loop::ActiveEventLoop,
            window: RawWindowHandle,
            requests: super::Requests,
        ) -> Option<Self> {
            let RawWindowHandle::Win32(handle) = window else { return None };
            let window = accesskit_windows::HWND(handle.hwnd.get() as *mut _);
            Some(Self(accesskit_windows::SubclassingAdapter::new(window, requests.clone(), requests)))
        }

        pub fn update(&mut self, tree: impl FnOnce() -> accesskit::TreeUpdate) {
            if let Some(events) = self.0.update_if_active(tree) {
                events.raise();
            }
        }

        pub fn window_focus(&mut self, _: bool) {}
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod system {
    use raw_window_handle::RawWindowHandle;

    pub struct Adapter(accesskit_unix::Adapter);

    impl Adapter {
        pub fn new(
            _: &dyn winit::event_loop::ActiveEventLoop,
            _: RawWindowHandle,
            requests: super::Requests,
        ) -> Option<Self> {
            Some(Self(accesskit_unix::Adapter::new(requests.clone(), requests.clone(), requests)))
        }

        pub fn update(&mut self, tree: impl FnOnce() -> accesskit::TreeUpdate) {
            self.0.update_if_active(tree);
        }

        pub fn window_focus(&mut self, focused: bool) {
            self.0.update_window_focus_state(focused);
        }
    }
}

#[cfg(target_os = "android")]
mod system {
    use accesskit_android::InjectingAdapter;
    use accesskit_android::jni::{self, JavaVM, jni_sig, jni_str, objects::JObject};
    use raw_window_handle::RawWindowHandle;
    use winit::platform::android::ActiveEventLoopExtAndroid;

    pub struct Adapter(InjectingAdapter);

    /// Goes to the home screen, and leaves the app as it is for when someone comes back.
    pub fn leave(event_loop: &dyn winit::event_loop::ActiveEventLoop) {
        let app = event_loop.android_app();
        // SAFETY: both come from the running activity, which outlives the window.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr() as *mut _) };
        let left = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
            let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as *mut _) };
            let whatever_is_on_top = [jni::JValue::Bool(true)];
            let name = jni_str!(jni = jni, "moveTaskToBack");
            let left = env.call_method(&activity, name, jni_sig!(jni = jni, "(Z)Z"), &whatever_is_on_top);
            // It isn't ours to let go of.
            let _ = activity.into_raw();
            left.map(drop)
        });
        if let Err(error) = left {
            log::error!("Couldn't leave the app: {error}");
        }
    }

    impl Adapter {
        pub fn new(
            event_loop: &dyn winit::event_loop::ActiveEventLoop,
            _: RawWindowHandle,
            requests: super::Requests,
        ) -> Option<Self> {
            let app = event_loop.android_app();
            // SAFETY: both come from the running activity, which outlives the window.
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr() as *mut _) };
            let adapter = vm.attach_current_thread(|env| -> jni::errors::Result<_> {
                let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as *mut _) };
                let window = env
                    .call_method(
                        &activity,
                        jni_str!(jni = jni, "getWindow"),
                        jni_sig!(jni = jni, "()Landroid/view/Window;"),
                        &[],
                    )?
                    .l()?;
                let view = env
                    .call_method(
                        &window,
                        jni_str!(jni = jni, "getDecorView"),
                        jni_sig!(jni = jni, "()Landroid/view/View;"),
                        &[],
                    )?
                    .l()?;
                Ok(InjectingAdapter::new(env, &view, requests.clone(), requests))
            });
            adapter.map(Self).map_err(|error| log::error!("No screen reader support: {error}")).ok()
        }

        pub fn update(&mut self, tree: impl FnOnce() -> accesskit::TreeUpdate) {
            self.0.update_if_active(tree);
        }

        pub fn window_focus(&mut self, _: bool) {}
    }
}

/// Apple TV: no adapter exists for it yet.
#[cfg(target_os = "tvos")]
mod system {
    pub struct Adapter;

    impl Adapter {
        pub fn new(
            _: &dyn winit::event_loop::ActiveEventLoop,
            _: raw_window_handle::RawWindowHandle,
            _: super::Requests,
        ) -> Option<Self> {
            None
        }

        pub fn update(&mut self, _: impl FnOnce() -> accesskit::TreeUpdate) {}

        pub fn window_focus(&mut self, _: bool) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use witty_scene::{Access, Action, Focus, Paint, Theme};

    #[test]
    fn what_is_drawn_is_what_is_spoken() {
        let mut scene = Scene::new("Home", (100.0, 50.0), &Theme::default());
        scene.push("decoration", witty_scene::Rect::default(), None, Paint::None);
        let play = scene.push("play", witty_scene::Rect::new(10.0, 10.0, 20.0, 10.0), None, Paint::None);
        play.access = Some(Access::new(Role::Button, "Play"));
        play.action = Some(Action::Back);
        play.focus = Some(Focus { order: 1, group: None });
        let id = play.id;

        let update = tree(&scene, 2.0, Some(id));
        assert_eq!(update.focus, Id(id.0));
        assert_eq!(update.nodes.len(), 2);
        let (_, spoken) = &update.nodes[0];
        assert_eq!((spoken.role(), spoken.label()), (Says::Button, Some("Play")));
        assert_eq!(spoken.bounds(), Some(Rect { x0: 20.0, y0: 20.0, x1: 60.0, y1: 40.0 }));
        assert!(spoken.supports_action(Asked::Click));
        assert_eq!(tree(&scene, 2.0, Some(NodeId::of("gone"))).focus, Id(NodeId::ROOT.0));
    }
}
