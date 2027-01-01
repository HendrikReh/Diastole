//! Native system facts, clipboard access, links, thermal state and Mac window lifetime. Scene creation stays in stage.rs.

use bevy::{prelude::*, window::RawHandleWrapper};

/// Only the main thread of a Mac can close a window. When the game ends, that thread waits for the render thread, and if that one was the last to
/// hold the window, it waited for the main thread in turn: now and then the game never ended. So the window stays held, and goes with the program.
pub fn keep_window(window: On<Add<RawHandleWrapper>>, handles: Query<&RawHandleWrapper>) {
    if let Ok(handle) = handles.get(window.entity) {
        std::mem::forget(handle.clone());
    }
}

/// What iOS says. A Mac always counts as cool here, because its chip has time to spare.
pub fn thermal_level() -> isize {
    #[cfg(target_os = "ios")]
    // SAFETY: Both messages take nothing, may be sent from any thread, and answer with these types since iOS 11.
    unsafe {
        let process: objc2::rc::Retained<objc2::runtime::AnyObject> = objc2::msg_send![objc2::class!(NSProcessInfo), processInfo];
        objc2::msg_send![&process, thermalState]
    }
    #[cfg(not(target_os = "ios"))]
    0
}

#[cfg(not(target_os = "ios"))]
pub fn system() -> String {
    let version = std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist").ok().and_then(|s| product_version(&s));
    version.map_or("macOS".into(), |v| format!("macOS {v}"))
}

#[cfg(target_os = "ios")]
pub fn system() -> String {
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
pub fn copy(words: &str, _main: &bevy::ecs::system::NonSendMarker) -> bool {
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

/// Leaves a page to the browser. The game itself never goes online. Only from the main thread, and only because the player asked for it.
#[cfg(target_os = "ios")]
pub fn browse(page: &str, _main: &bevy::ecs::system::NonSendMarker) -> bool {
    use objc2::{class, msg_send, rc::Retained, runtime::{AnyObject, Bool}};
    let Ok(page) = std::ffi::CString::new(page) else { return false };
    // SAFETY: The text ends with a zero and lives until NSString has copied it. Without a block nobody is told how it went.
    unsafe {
        let page: Option<Retained<AnyObject>> = msg_send![class!(NSString), stringWithUTF8String: page.as_ptr()];
        let app: Option<Retained<AnyObject>> = msg_send![class!(UIApplication), sharedApplication];
        let options: Option<Retained<AnyObject>> = msg_send![class!(NSDictionary), dictionary];
        let (Some(page), Some(app), Some(options)) = (page, app, options) else { return false };
        let url: Option<Retained<AnyObject>> = msg_send![class!(NSURL), URLWithString: &*page];
        let Some(url) = url else { return false };
        let done: Option<&block2::Block<dyn Fn(Bool)>> = None;
        let _: () = msg_send![&app, openURL: &*url, options: &*options, completionHandler: done];
    }
    true
}

#[cfg(not(target_os = "ios"))]
pub fn browse(page: &str, _main: &bevy::ecs::system::NonSendMarker) -> bool {
    std::process::Command::new("/usr/bin/open").arg(page).status().is_ok_and(|s| s.success())
}

#[cfg(not(target_os = "ios"))]
fn product_version(plist: &str) -> Option<String> {
    let after = plist.split_once("<key>ProductVersion</key>")?.1;
    let version = after.split_once("<string>")?.1.split_once("</string>")?.0;
    (version.len() <= 24 && version.split('.').all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit()))).then(|| version.into())
}

#[cfg(all(test, not(target_os = "ios")))]
mod tests {
    use super::*;

    #[test]
    fn the_system_version_is_read_from_the_plist() {
        let plist = "<key>ProductUserVisibleVersion</key>\n<string>1</string>\n<key>ProductVersion</key>\n\t<string>15.6.1</string>";
        assert_eq!(product_version(plist).as_deref(), Some("15.6.1"));
        assert_eq!(product_version("nothing here"), None);
        for value in ["", "15..1", "15.6.1\n/Users/player", "15.6 <serial>"] {
            assert_eq!(product_version(&plist.replace("15.6.1", value)), None);
        }
    }
}
