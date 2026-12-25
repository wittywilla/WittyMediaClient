//! Android and Android TV. The system's own things are done in `packaging/android/java/.../Playing.java`, which says what
//! it hears through [`heard`] and [`opened`].

use jni::errors::Result as Jni;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};

use super::{Format, Has, Heard, Inbox, Now, Range, Shelf, System};

const CLASS: &str = "com.wittywilla.wittymediaclient.next.Playing";
const CAPS: &str = "com.wittywilla.wittymediaclient.next.Caps";
const FETCHING: &str = "com.wittywilla.wittymediaclient.next.Fetching";

#[derive(Default)]
pub struct Phone {
    awake: Option<bool>,
    sideways: bool,
    no_bars: bool,
    bars_over: Option<u32>,
    small: Option<(u32, u32)>,
    fetching: Option<(String, Option<u8>)>,
    later: Option<crate::downloads::Plan>,
}

/// Runs something in `Playing`, with the activity.
fn with_java<T>(then: impl FnOnce(&mut Env, &JObject, &JClass) -> Jni<T>) -> Option<T> {
    with_class(CLASS, then)
}

/// The same, with another of the app's classes.
pub(crate) fn with_class<T>(class: &str, then: impl FnOnce(&mut Env, &JObject, &JClass) -> Jni<T>) -> Option<T> {
    let context = ndk_context::android_context();
    if context.vm().is_null() || context.context().is_null() {
        return None;
    }
    // SAFETY: the VM and the activity the system gave the app, which live as long as the app does.
    let vm = unsafe { JavaVM::from_raw(context.vm().cast()) };
    let done = vm.attach_current_thread(|env| {
        let activity = unsafe { JObject::from_raw(env, context.context().cast()) };
        let done = (|| {
            // This thread may have only the system's loader; the activity has the app's.
            let loader = env
                .call_method(&activity, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?
                .l()?;
            let name = env.new_string(class)?;
            let found = env
                .call_method(
                    &loader,
                    jni_str!("loadClass"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                    &[JValue::Object(&name)],
                )?
                .l()?;
            let class = env.cast_local::<JClass>(found)?;
            then(env, &activity, &class)
        })();
        if done.is_err() {
            env.exception_clear();
        }
        // It isn't ours to let go of.
        let _ = activity.into_raw();
        done
    });
    done.map_err(|error| log::warn!("The system couldn't be reached: {error}")).ok()
}

/// Hands a file of the app's to another app: the share sheet, or with `view` an app that shows it.
pub(crate) fn give(from: &str, name: &str, view: bool) -> bool {
    with_java(|env, activity, class| {
        let (from, name) = (env.new_string(from)?, env.new_string(name)?);
        let sig = jni_sig!("(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;Z)V");
        let args = [JValue::Object(activity), JValue::Object(&from), JValue::Object(&name), JValue::Bool(view)];
        env.call_static_method(class, jni_str!("give"), sig, &args).map(drop)
    })
    .is_some()
}

/// Removes the copies of files with this ending that were made for another app to read.
pub(crate) fn unshare(ending: &str) {
    with_class("com.wittywilla.wittymediaclient.next.Shared", |env, activity, class| {
        let ending = env.new_string(ending)?;
        let args = [JValue::Object(activity), JValue::Object(&ending)];
        let sig = jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)V");
        env.call_static_method(class, jni_str!("tidy"), sig, &args).map(drop)
    });
}

/// Asks for what is sent to every device on the network, or no longer.
pub(crate) fn nearby(on: bool) {
    with_java(|env, activity, class| {
        let args = [JValue::Object(activity), JValue::Bool(on)];
        env.call_static_method(class, jni_str!("nearby"), jni_sig!("(Landroid/app/Activity;Z)V"), &args).map(drop)
    });
}

/// Starts the system's chooser of an invitation's file, of which at most this much is read.
pub(crate) fn pick_file(most: i32) -> bool {
    with_class("com.wittywilla.wittymediaclient.next.PickImage", |env, activity, class| {
        let args = [JValue::Object(activity), JValue::Int(most)];
        env.call_static_method(class, jni_str!("file"), jni_sig!("(Landroid/app/Activity;I)V"), &args).map(drop)
    })
    .is_some()
}

impl System for Phone {
    fn has(&self) -> Has {
        Has { small: true, turns: true, hides: true, shelf: true, ..Has::default() }
    }

    fn now(&mut self, now: Option<&Now>) {
        with_java(|env, activity, class| {
            let Some(now) = now else {
                let sig = jni_sig!("(Landroid/app/Activity;)V");
                return env.call_static_method(class, jni_str!("over"), sig, &[JValue::Object(activity)]).map(drop);
            };
            let (title, line) = (env.new_string(&now.title)?, env.new_string(&now.line)?);
            let picture =
                env.new_string(now.picture.as_ref().map(|path| path.to_string_lossy()).unwrap_or_default())?;
            let ms = |seconds: f64| (seconds.clamp(0.0, 1e9) * 1000.0) as i64;
            env.call_static_method(
                class,
                jni_str!("now"),
                jni_sig!("(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;JJFZZZZ)V"),
                &[
                    JValue::Object(activity),
                    JValue::Object(&title),
                    JValue::Object(&line),
                    JValue::Object(&picture),
                    JValue::Long(now.duration.map_or(-1, ms)),
                    JValue::Long(ms(now.position)),
                    JValue::Float(now.speed as f32),
                    JValue::Bool(now.playing),
                    JValue::Bool(now.next),
                    JValue::Bool(now.film),
                    JValue::Bool(now.spoken),
                ],
            )
            .map(drop)
        });
    }

    fn awake(&mut self, on: bool, screen: bool) {
        // `Playing.java` keeps the device itself awake while something plays; this is the screen.
        let on = on && screen;
        if self.awake.replace(on) != Some(on) {
            flag("awake", on);
        }
    }

    fn bars_hidden(&mut self, on: bool) {
        if std::mem::replace(&mut self.no_bars, on) != on {
            flag("bars", on);
        }
    }

    fn bars_over(&mut self, colour: u32) {
        if self.bars_over.replace(colour) == Some(colour) {
            return;
        }
        with_java(|env, activity, class| {
            let args = [JValue::Object(activity), JValue::Int(colour as i32)];
            env.call_static_method(class, jni_str!("barsOver"), jni_sig!("(Landroid/app/Activity;I)V"), &args).map(drop)
        });
    }

    fn match_display(&mut self, format: Option<Format>) -> bool {
        let (rate, hdr) = format.map_or((0.0, false), |format| (format.rate, format.range != Range::Sdr));
        with_java(|env, activity, class| {
            let args = [JValue::Object(activity), JValue::Float(rate), JValue::Bool(hdr)];
            let sig = jni_sig!("(Landroid/app/Activity;FZ)Z");
            env.call_static_method(class, jni_str!("display"), sig, &args)?.z()
        })
        .unwrap_or(false)
    }

    fn sideways(&mut self, on: bool) {
        if std::mem::replace(&mut self.sideways, on) != on {
            flag("sideways", on);
        }
    }

    fn screen_off(&self) -> bool {
        with_java(|env, activity, class| {
            let sig = jni_sig!("(Landroid/app/Activity;)Z");
            env.call_static_method(class, jni_str!("screenOff"), sig, &[JValue::Object(activity)])?.z()
        })
        .unwrap_or(false)
    }

    fn small_when_left(&mut self, shape: Option<(u32, u32)>) {
        if self.small == shape {
            return;
        }
        self.small = shape;
        let (wide, high) = shape.unwrap_or((0, 0));
        with_java(|env, activity, class| {
            let args = [JValue::Object(activity), JValue::Int(wide as i32), JValue::Int(high as i32)];
            env.call_static_method(class, jni_str!("small"), jni_sig!("(Landroid/app/Activity;II)V"), &args).map(drop)
        });
    }

    fn fetching(&mut self, what: Option<(String, Option<u8>)>) {
        if self.fetching == what {
            return;
        }
        let on = what.is_some();
        let (title, far) = what.clone().unwrap_or_default();
        self.fetching = what;
        with_class(FETCHING, |env, activity, class| {
            let title = env.new_string(&title)?;
            let far = JValue::Int(far.map_or(-1, i32::from));
            let args = [JValue::Object(activity), JValue::Bool(on), JValue::Object(&title), far];
            let sig = jni_sig!("(Landroid/content/Context;ZLjava/lang/String;I)V");
            env.call_static_method(class, jni_str!("set"), sig, &args).map(drop)
        });
    }

    fn fetch_later(&mut self, plan: crate::downloads::Plan) {
        if self.later.replace(plan) == Some(plan) {
            return;
        }
        with_class("com.wittywilla.wittymediaclient.next.FetchJob", |env, activity, class| {
            let args = [
                JValue::Object(activity),
                JValue::Bool(plan.pending),
                JValue::Bool(plan.tend),
                JValue::Bool(plan.wifi_only),
            ];
            let sig = jni_sig!("(Landroid/content/Context;ZZZ)V");
            env.call_static_method(class, jni_str!("plan"), sig, &args).map(drop)
        });
    }

    fn shelf(&mut self, rows: &[Shelf]) {
        let Ok(rows) = serde_json::to_string(rows) else { return };
        with_java(|env, activity, class| {
            let rows = env.new_string(&rows)?;
            let args = [JValue::Object(activity), JValue::Object(&rows)];
            let sig = jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)V");
            env.call_static_method(class, jni_str!("shelf"), sig, &args).map(drop)
        });
    }
}

/// Whether the person has this app's notices turned off, so the screen that offers them can say so.
pub(crate) fn notices_off() -> bool {
    with_class(FETCHING, |env, activity, class| {
        let args = [JValue::Object(activity)];
        env.call_static_method(class, jni_str!("off"), jni_sig!("(Landroid/content/Context;)Z"), &args)?.z()
    })
    .unwrap_or(false)
}

fn flag(what: &str, on: bool) {
    with_java(|env, activity, class| {
        let what = env.new_string(what)?;
        let args = [JValue::Object(activity), JValue::Object(&what), JValue::Bool(on)];
        let sig = jni_sig!("(Landroid/app/Activity;Ljava/lang/String;Z)V");
        env.call_static_method(class, jni_str!("flag"), sig, &args).map(drop)
    });
}

/// What the system says of battery, data and memory, as bits. `None` when it can't be asked.
pub fn conditions() -> Option<i32> {
    with_java(|env, activity, class| {
        let args = [JValue::Object(activity)];
        env.call_static_method(class, jni_str!("conditions"), jni_sig!("(Landroid/app/Activity;)I"), &args)?.i()
    })
}

/// What `Caps.java` found of the decoders, the screen and the sound's way out, as JSON. `None` when it can't be asked.
pub(crate) fn capabilities() -> Option<String> {
    with_class(CAPS, |env, activity, class| {
        let args = [JValue::Object(activity)];
        let sig = jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;");
        let said = env.call_static_method(class, jni_str!("ask"), sig, &args)?.l()?;
        env.cast_local::<JString>(said)?.try_to_string(env)
    })
}

/// What `Playing.java` heard, by its names, with a place in milliseconds for those that have one.
pub fn heard(what: &str, value: i64) {
    let heard = match what {
        "toggle" => Heard::PlayPause,
        "play" => Heard::Play,
        "pause" => Heard::Pause,
        "stop" => Heard::Stop,
        "next" => Heard::Next,
        "previous" => Heard::Previous,
        "back" => Heard::Back,
        "on" => Heard::On,
        "seek" => Heard::Seek(value as f64 / 1000.0),
        "small" => Heard::Small(value != 0),
        "guide" => Heard::Guide,
        "network" => Heard::Network,
        _ => return,
    };
    Inbox::shared().put(heard);
}

/// A link or a file the app was opened with.
pub fn opened(link: String) {
    witty_shell::opened(vec![link]);
}
