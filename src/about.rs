//! What the About dialog says. `tools/package.sh` reads the constants for the Mac's own About window.

use bevy::render::renderer::RenderAdapterInfo;

use crate::settings::Settings;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const TAGLINE: &str = "Fly between two heartbeats. A vertical shooter for Apple silicon Macs.";
/// The same on an iPhone.
const TAGLINE_IOS: &str = "Fly between two heartbeats. A vertical shooter for iPhone.";
pub const COPYRIGHT: &str = "© 2026 Hendrik Reh";
pub const LICENCE: &str = "Free for noncommercial use under the PolyForm Noncommercial License 1.0.0.";
/// Has to stay true, and to say the same as `tools/ios/PrivacyInfo.xcprivacy` and `pages/privacy.html`.
pub const PRIVACY: &str = "Diastole collects nothing about you and never goes online. Your scores, the names you enter and your settings are saved on this device and sent to nobody.";
pub const ENGINE: &str = "Bevy 0.20.1, written in Rust";
pub const THANKS: &str = "Bevy is open source, licensed under MIT or Apache 2.0. The announcer was recorded with Kokoro-82M, Apache 2.0.";

pub fn tagline() -> &'static str {
    if cfg!(target_os = "ios") { TAGLINE_IOS } else { TAGLINE }
}

#[cfg(not(target_os = "ios"))]
fn system() -> String {
    let version = std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist").ok().and_then(|s| product_version(&s));
    version.map_or("macOS".into(), |v| format!("macOS {v}"))
}

#[cfg(target_os = "ios")]
fn system() -> String {
    #[repr(C)]
    struct Version(isize, isize, isize);
    // SAFETY: This is NSOperatingSystemVersion, three numbers of the type NSInteger.
    unsafe impl objc2::Encode for Version {
        const ENCODING: objc2::Encoding = objc2::Encoding::Struct("?", &[isize::ENCODING, isize::ENCODING, isize::ENCODING]);
    }
    // SAFETY: Both messages take nothing, may be sent from any thread, and answer with these types.
    let v: Version = unsafe {
        let process: objc2::rc::Retained<objc2::runtime::AnyObject> = objc2::msg_send![objc2::class!(NSProcessInfo), processInfo];
        objc2::msg_send![&process, operatingSystemVersion]
    };
    if v.2 == 0 { format!("iOS {}.{}", v.0, v.1) } else { format!("iOS {}.{}.{}", v.0, v.1, v.2) }
}

/// Bevy keeps what is copied on iOS to itself, so the game hands it to the system. Only from the main thread.
#[cfg(target_os = "ios")]
pub fn copy(words: &str) -> bool {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    let Ok(words) = std::ffi::CString::new(words) else { return false };
    // SAFETY: The text ends with a zero and lives until NSString has copied it, and the board takes any NSString.
    unsafe {
        let words: Option<Retained<AnyObject>> = msg_send![class!(NSString), stringWithUTF8String: words.as_ptr()];
        let board: Option<Retained<AnyObject>> = msg_send![class!(UIPasteboard), generalPasteboard];
        let (Some(words), Some(board)) = (words, board) else { return false };
        let _: () = msg_send![&board, setString: &*words];
    }
    true
}

/// Technical details, the ones worth adding to a bug report first.
pub fn facts(graphics: Option<&RenderAdapterInfo>) -> Vec<(&'static str, String)> {
    vec![
        ("SYSTEM", system()),
        ("GRAPHICS", graphics.map_or("unknown".into(), |g| format!("{}, {:?}", g.name, g.backend))),
        ("ENGINE", ENGINE.into()),
        ("MADE WITH", "Blender for the models, synthesized sound and music".into()),
        ("SCORE", if cfg!(target_os = "ios") { "On this device, until you delete the app" } else { "~/Library/Application Support/Diastole" }.into()),
        ("SOURCE", env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://").into()),
        ("PRIVACY", PRIVACY.into()),
    ]
}

/// What a bug report should say about this Mac and this game. There is nothing personal in it.
pub fn report(graphics: Option<&RenderAdapterInfo>, window: (u32, u32), settings: &Settings, controllers: &[String]) -> String {
    let mut lines = vec![format!("DIASTOLE {VERSION}")];
    lines.extend(facts(graphics).into_iter().filter(|(label, _)| ["SYSTEM", "GRAPHICS", "ENGINE"].contains(label)).map(|(label, value)| format!("{label}: {value}")));
    lines.push(format!("WINDOW: {} x {} pixels", window.0, window.1));
    lines.push(format!("CONTROLLER: {}", if controllers.is_empty() { "none".into() } else { controllers.join(", ") }));
    lines.push(format!("SETTINGS: {}", settings.rows().map(|(_, label, value, _)| format!("{} {value}", label.to_lowercase())).join(", ")));
    lines.join("\n") + "\n"
}

#[cfg(not(target_os = "ios"))]
fn product_version(plist: &str) -> Option<String> {
    let after = plist.split_once("<key>ProductVersion</key>")?.1;
    Some(after.split_once("<string>")?.1.split_once("</string>")?.0.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_version_is_the_one_we_build_with() {
        let lock = include_str!("../Cargo.lock");
        let bevy = lock.split_once("name = \"bevy\"\nversion = \"").unwrap().1.split_once('"').unwrap().0;
        assert!(ENGINE.starts_with(&format!("Bevy {bevy},")), "{ENGINE}, but Cargo.lock has {bevy}");
    }

    #[test]
    fn a_bug_report_has_the_facts_and_nothing_personal() {
        let r = report(None, (1920, 1080), &Settings::default(), &["DualSense".into()]);
        for part in [VERSION, "SYSTEM: macOS", ENGINE, "1920 x 1080", "DualSense", "game speed 100%", "god mode OFF"] {
            assert!(r.contains(part), "{part} is missing in\n{r}");
        }
        assert!(!r.contains("/Users") && !r.contains("Library"));
    }

    #[test]
    fn the_system_version_is_read_from_the_plist() {
        let plist = "<key>ProductUserVisibleVersion</key>\n<string>1</string>\n<key>ProductVersion</key>\n\t<string>15.6.1</string>";
        assert_eq!(product_version(plist).as_deref(), Some("15.6.1"));
        assert_eq!(product_version("nothing here"), None);
    }

    #[test]
    fn the_licence_is_the_one_in_the_repository() {
        let file = include_str!("../LICENSE.md");
        assert!(LICENCE.contains(file.lines().find_map(|l| l.strip_prefix("# ")).unwrap()));
        assert!(file.starts_with(&format!("Required Notice: {}", COPYRIGHT.replace('©', "Copyright"))));
        assert_eq!(env!("CARGO_PKG_LICENSE"), "PolyForm-Noncommercial-1.0.0");
    }

    #[test]
    fn apple_and_the_website_are_told_the_same_about_privacy() {
        let promise = PRIVACY.split_inclusive('.').next().unwrap();
        assert!(include_str!("../pages/privacy.html").contains(promise), "the website does not say: {promise}");
        let (told, build) = (include_str!("../tools/ios/PrivacyInfo.xcprivacy"), include_str!("../tools/ios.sh"));
        assert!(told.contains("<key>NSPrivacyTracking</key><false/>") && told.contains("<key>NSPrivacyCollectedDataTypes</key><array/>"));
        assert!(build.contains("<key>ITSAppUsesNonExemptEncryption</key><false/>"));
        // Whoever adds one of these has to think about both, and about what the dialog says.
        for online in ["hyper", "reqwest", "ureq", "curl", "rustls", "native-tls", "openssl", "tungstenite", "quinn"] {
            assert!(!include_str!("../Cargo.lock").contains(&format!("name = \"{online}\"\n")), "{online} goes online");
        }
    }

    /// The package script takes these lines from this file, so they have to keep their form.
    #[test]
    fn the_package_script_finds_the_texts() {
        let (me, script) = (include_str!("about.rs"), include_str!("../tools/package.sh"));
        for (name, value) in [("TAGLINE", TAGLINE), ("COPYRIGHT", COPYRIGHT), ("LICENCE", LICENCE), ("PRIVACY", PRIVACY), ("ENGINE", ENGINE), ("THANKS", THANKS)] {
            assert!(me.contains(&format!("\npub const {name}: &str = \"{value}\";\n")), "{name} moved");
            assert!(script.contains(&format!("$(about {name})")), "package.sh does not use {name}");
        }
    }
}
