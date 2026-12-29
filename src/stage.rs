//! Puts the game's window on the stage that iOS gives it. Only the iPhone needs this.
//!
//! Since iOS 27 an app shows its windows on a scene, and one that knows no scenes is ended at its start. winit 0.30 does not know them: it makes
//! a window that belongs to no scene, and nobody sees such a window. So the `Info.plist` of `tools/ios.sh` announces one scene, iOS
//! connects it while the app starts, and here the window moves in. That is all winit leaves open, since iOS still sends the
//! notifications it lives by. When winit brings scenes itself, this file and its three libraries can go.
//!
//! No system may do this. Bevy waits with the next frame until iOS has drawn the window, and iOS draws none without a scene. So as soon as
//! a frame came before the window, which is every start but the first on an iPhone 14, the screen stayed black for good.
use std::ptr::NonNull;

use bevy::{prelude::*, window::RawHandleWrapper, winit::WINIT_WINDOWS};
use block2::RcBlock;
use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    /// The role of a scene on the phone itself. Another screen on a cable has one of its own.
    static UIWindowSceneSessionRoleApplication: &'static AnyObject;
    static UISceneWillConnectNotification: &'static AnyObject;
}

pub fn plugin(app: &mut App) {
    // Bevy makes the window when the app becomes active, and by then the scene is there.
    app.add_observer(|_: On<Add<RawHandleWrapper>>| enter());
    // iOS may take the scene away while the app rests in the background, and connect another one later.
    let block = RcBlock::new(|_: NonNull<AnyObject>| enter());
    // SAFETY: UIKit posts this on the main thread, where the block then runs. The centre keeps the block as long as the app lives.
    unsafe {
        let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
        let none = None::<&AnyObject>;
        let _: Retained<AnyObject> = msg_send![&center, addObserverForName: UISceneWillConnectNotification, object: none, queue: none, usingBlock: &*block];
    }
}

/// Moves the window in, if there are both a window and a scene, and it is not there yet. Only on the main thread, which alone sees `WINIT_WINDOWS`.
fn enter() {
    let view = WINIT_WINDOWS.with(|all| all.try_borrow().ok().and_then(|all| all.windows.values().next().and_then(|w| w.window_handle().ok().map(|h| h.as_raw()))));
    let Some(RawWindowHandle::UiKit(handle)) = view else { return };
    // SAFETY: The view lives as long as winit's window, which Bevy keeps, and UIKit is only asked on the main thread. Every message is one
    // that these classes have had since iOS 13, with the types of its header.
    unsafe {
        let view = handle.ui_view.cast::<AnyObject>().as_ref();
        let window: Option<Retained<AnyObject>> = msg_send![view, window];
        let Some(window) = window else { return };
        let on: Option<Retained<AnyObject>> = msg_send![&window, windowScene];
        if on.is_some() {
            return;
        }
        let Some(scene) = scene() else { return };
        // The window has been upright so far. It has to move in hidden and without its controller, or it lies on its side and
        // still takes the camera to be at its top: the buttons then slide under it.
        let controller: Option<Retained<AnyObject>> = msg_send![&window, rootViewController];
        let _: () = msg_send![&window, setHidden: true];
        let _: () = msg_send![&window, setRootViewController: None::<&AnyObject>];
        let _: () = msg_send![&window, setWindowScene: &*scene];
        let _: () = msg_send![&window, setRootViewController: controller.as_deref()];
        let _: () = msg_send![&window, makeKeyAndVisible];
    }
    info!("the window has its scene");
}

/// The scene on the phone's own screen, once iOS has connected it.
///
/// # Safety
/// Only on the main thread.
unsafe fn scene() -> Option<Retained<AnyObject>> {
    unsafe {
        let app: Retained<AnyObject> = msg_send![class!(UIApplication), sharedApplication];
        let scenes: Retained<AnyObject> = msg_send![&app, connectedScenes];
        let scenes: Retained<AnyObject> = msg_send![&scenes, allObjects];
        let count: usize = msg_send![&scenes, count];
        (0..count).map(|i| -> Retained<AnyObject> { msg_send![&scenes, objectAtIndex: i] }).find(|scene| {
            let session: Retained<AnyObject> = msg_send![scene, session];
            let role: Retained<AnyObject> = msg_send![&session, role];
            msg_send![&role, isEqual: UIWindowSceneSessionRoleApplication]
        })
    }
}
