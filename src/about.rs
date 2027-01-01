//! What the About dialog says. `tools/package.sh` reads the constants for the Mac's own About window.

use bevy::render::renderer::RenderAdapterInfo;

use crate::{platform::system, settings::Graphics};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const TAGLINE: &str = "Fly between two heartbeats. A vertical shooter for Apple silicon Macs.";
/// The same on an iPhone.
const TAGLINE_IOS: &str = "Fly between two heartbeats. A vertical shooter for iPhone.";
pub const COPYRIGHT: &str = "© 2026 Hendrik Reh";
pub const LICENCE: &str = "Free for noncommercial use under the PolyForm Noncommercial License 1.0.0.";
/// Has to stay true, and to say the same as `tools/ios/PrivacyInfo.xcprivacy` and `pages/privacy.html`.
pub const PRIVACY: &str = "Diastole collects nothing about you and never goes online. Your scores, the names you enter and your settings are saved on this device and sent to nobody.";
/// The whole policy. The game never fetches it, it only asks the system to show it in the browser.
pub const POLICY: &str = "https://hendrikreh.github.io/Diastole/privacy.html";
pub const ENGINE: &str = "Bevy 0.20.1, written in Rust";
pub const THANKS: &str = "Bevy is open source, licensed under MIT or Apache 2.0. The announcer was recorded with Kokoro-82M, Apache 2.0.";

pub fn tagline() -> &'static str {
    if cfg!(target_os = "ios") { TAGLINE_IOS } else { TAGLINE }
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

/// Only these fields can enter a report. Controller names and adapter descriptions can contain arbitrary text.
pub fn report(window: (u32, u32), quality: Graphics, controllers: usize) -> String {
    format!("DIASTOLE {VERSION}   {}   {ENGINE}\n{} x {} pixels   Graphics {quality:?}   Controllers {controllers}", system(), window.0, window.1)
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
        let report = report((1920, 1080), Graphics::Auto, 2);
        assert_eq!(report, format!("DIASTOLE {VERSION}   {}   {ENGINE}\n1920 x 1080 pixels   Graphics Auto   Controllers 2", system()));
        for private in ["/Users", "Library", "god mode", "score", "game speed", "DualSense"] {
            assert!(!report.contains(private));
        }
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

    #[test]
    fn the_link_leads_to_the_page_we_publish() {
        assert!(include_str!("../pages/privacy.html").contains(&format!("<link rel=\"canonical\" href=\"{POLICY}\">")));
        assert!(POLICY.starts_with("https://") && !POLICY.contains(['?', '#', ' ']), "the address says nothing about the player");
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
