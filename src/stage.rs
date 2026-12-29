//! Puts the game's window on the stage that iOS gives it. Only the iPhone needs this.
//!
//! Since iOS 27 an app shows its windows on a scene, and one that knows no scenes is ended at its start. winit 0.30 does not know them: it makes
//! a window that belongs to no scene, and nobody sees such a window. So the `Info.plist` of `tools/ios.sh` announces one scene, iOS
//! connects it while the app starts, and here winit's window is made on it. That is all winit leaves open, since iOS still sends the
//! notifications it lives by. When winit brings scenes itself, this file and its three libraries can go.
//!
//! No system may do this. Bevy waits with the next frame until iOS has drawn the window, and iOS draws none without a scene. So as soon as
//! a frame came before the window, which is every start but the first on an iPhone 14, the screen stayed black for good.
use std::{ffi::CStr, mem::transmute, ptr::NonNull, sync::OnceLock};

use bevy::{prelude::*, window::RawHandleWrapper, winit::WINIT_WINDOWS};
use block2::RcBlock;
use objc2::{class, msg_send, rc::Retained, runtime::{AnyObject, Imp, Sel}, sel};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    /// The role of a scene on the phone itself. Another screen on a cable has one of its own.
    static UIWindowSceneSessionRoleApplication: &'static AnyObject;
    static UISceneWillConnectNotification: &'static AnyObject;
}

/// `initWithFrame:` as UIKit calls it.
type Init = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, Rect) -> *mut AnyObject;

/// A `CGRect`: x, y, width and height.
#[repr(C)]
struct Rect([f64; 4]);

/// What UIKit itself does for `initWithFrame:` of a window.
static PLAIN: OnceLock<Imp> = OnceLock::new();

/// The class of winit's window, the only one that is made in another way here.
const WINIT: &CStr = c"WinitUIWindow";

pub fn plugin(app: &mut App) {
    make_on_scene();
    // Bevy makes the window when the app becomes active, and by then the scene is there. If it was not, the window moves in later.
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

/// winit asks for a window by its size alone, so this answers in the place of UIKit and names the scene, too. A window that was made without one
/// can still move in, as `enter` does it, but then pictures of the screen lay on their side after 7 of 375 starts.
fn make_on_scene() {
    let [window, view] = [class!(UIWindow), class!(UIView)].map(|c| c.instance_method(sel!(initWithFrame:)));
    // If windows ever lose the method of their own, this one belongs to every view, and must stay as it is.
    let Some(method) = window.filter(|w| view.is_none_or(|v| !std::ptr::eq(*w, v))) else { return };
    let _ = PLAIN.set(method.implementation());
    // SAFETY: `init` takes and gives what the method does, and leaves all windows but winit's to UIKit.
    unsafe { method.set_implementation(transmute::<Init, Imp>(init)) };
}

/// Makes a window: winit's on the scene, any other as ever.
///
/// # Safety
/// Only for UIKit, in place of the method in `PLAIN`.
unsafe extern "C-unwind" fn init(window: *mut AnyObject, sel: Sel, frame: Rect) -> *mut AnyObject {
    // SAFETY: Windows are only made on the main thread, `window` is one that waits for its init, and `PLAIN` is set before this can be called.
    unsafe {
        if (*window).class().name() == WINIT && let Some(scene) = scene() {
            info!("the window is made on its scene");
            return msg_send![window, initWithWindowScene: &*scene];
        }
        transmute::<Imp, Init>(PLAIN.get().copied().unwrap())(window, sel, frame)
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
    info!("the window has moved to its scene");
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
