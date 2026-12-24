//! Hands the setup of two-step sign-in to an authenticator app on this device. It is the only thing that opens an
//! `otpauth:` address: links from a page go through `witty_shell::system::open_link`, which takes web and mail
//! addresses alone. The address holds the key of the codes, so it is never in the log or in what is said.

/// The longest address that is handed over.
const LONGEST: usize = 2048;

/// Opens the setup in whichever app the system has for it. What went wrong is in words for the screen.
pub fn open(address: &str) -> Result<(), String> {
    if !is_setup(address) {
        return Err("This server's setup link can't be opened. Scan the code or type the key instead.".into());
    }
    if platform(address) {
        return Ok(());
    }
    Err("No authenticator app here could be opened. Scan the code with one, or type the key into it.".into())
}

/// Whether it is the setup of an authenticator app and nothing else, in plain letters no system's opener reads anything
/// into.
fn is_setup(address: &str) -> bool {
    let kind = ["otpauth://totp/", "otpauth://hotp/"].iter().any(|start| address.starts_with(start));
    kind && address.len() <= LONGEST
        && address.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-._~:/?&=%+@,".contains(&byte))
}

#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
fn platform(address: &str) -> bool {
    // Its error names the address, so only that there was one is said.
    open::that_detached(address).is_ok()
}

#[cfg(target_os = "android")]
fn platform(address: &str) -> bool {
    use jni::objects::JValue;
    use jni::{jni_sig, jni_str};

    crate::system::android::with_class("com.wittywilla.wittymediaclient.next.Playing", |env, activity, _| {
        let address = env.new_string(address)?;
        let class = env.find_class(jni_str!("android/net/Uri"))?;
        let sig = jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;");
        let uri = env.call_static_method(class, jni_str!("parse"), sig, &[JValue::Object(&address)])?.l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let class = env.find_class(jni_str!("android/content/Intent"))?;
        let sig = jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V");
        let intent = env.new_object(class, sig, &[JValue::Object(&action), JValue::Object(&uri)])?;
        let sig = jni_sig!("(Landroid/content/Intent;)V");
        env.call_method(activity, jni_str!("startActivity"), sig, &[JValue::Object(&intent)]).map(drop)
    })
    .is_some()
}

#[cfg(any(target_os = "ios", target_os = "visionos"))]
fn platform(address: &str) -> bool {
    use objc2::MainThreadMarker;
    use objc2_foundation::{NSDictionary, NSString, NSURL};
    use objc2_ui_kit::UIApplication;

    let (Some(mtm), Some(url)) = (MainThreadMarker::new(), NSURL::URLWithString(&NSString::from_str(address))) else {
        return false;
    };
    let app = UIApplication::sharedApplication(mtm);
    // SAFETY: no options, so none of the wrong kind, and nothing is to be told when it is done.
    unsafe { app.openURL_options_completionHandler(&url, &NSDictionary::new(), None) };
    true
}

#[cfg(any(target_os = "tvos", vega))]
fn platform(_: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::is_setup;

    #[test]
    fn only_the_setup_of_an_authenticator_app_is_opened() {
        assert!(is_setup("otpauth://totp/Den:sam%40home?secret=JBSWY3DPEHPK3PXP&issuer=Den&digits=6"));
        for other in [
            "https://media.example/",
            "file:///etc/passwd",
            "otpauth:totp/x",
            "otpauth://other/x",
            "OTPAUTH-MIGRATION://offline?data=x",
            "otpauth://totp/x\" & calc \"",
            "otpauth://totp/x y",
            "",
        ] {
            assert!(!is_setup(other), "{other}");
        }
    }
}
