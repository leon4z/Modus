// Purpose: Hold back closing or quitting while the page has an unsaved draft.

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent};

/// The page reports its state ahead of time, so quitting never waits on it when nothing is unsaved.
static UNSAVED: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub fn set_unsaved_changes(unsaved: bool) {
    UNSAVED.store(unsaved, Ordering::SeqCst);
}

#[tauri::command]
pub fn quit_discarding_changes(app: AppHandle) {
    UNSAVED.store(false, Ordering::SeqCst);
    app.exit(0);
}

/// Returns true when the quit is held and the page has been asked to confirm it.
fn hold_quit(app: &AppHandle) -> bool {
    if !UNSAVED.load(Ordering::SeqCst) {
        return false;
    }
    let Some(window) = app.get_webview_window("main") else {
        return false;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    window.emit("modus-quit-held", ()).is_ok()
}

pub(super) fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        if hold_quit(window.app_handle()) {
            api.prevent_close();
        }
    }
}

/// Cmd+Q, the Dock menu and logging out all ask the application delegate. Tauri's delegate does not
/// answer that question and always quits, so add the answer to its class.
#[cfg(target_os = "macos")]
pub(super) fn install(app: &AppHandle) {
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::{ffi, sel, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSApplicationTerminateReply};
    use std::sync::OnceLock;

    static APP: OnceLock<AppHandle> = OnceLock::new();

    extern "C-unwind" fn should_terminate(
        _this: &AnyObject,
        _cmd: Sel,
        _sender: *mut AnyObject,
    ) -> NSApplicationTerminateReply {
        if APP.get().is_some_and(hold_quit) {
            NSApplicationTerminateReply::TerminateCancel
        } else {
            NSApplicationTerminateReply::TerminateNow
        }
    }

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let ns_app = NSApplication::sharedApplication(mtm);
    let Some(delegate) = ns_app.delegate() else {
        return;
    };
    let _ = APP.set(app.clone());
    let delegate_object: &AnyObject = (*delegate).as_ref();
    let class: &AnyClass = delegate_object.class();
    // SAFETY: the function matches `applicationShouldTerminate:` (NSUInteger return, object
    // argument). Adding fails without side effects if the class already has its own answer.
    unsafe {
        let imp: Imp = std::mem::transmute::<
            extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> NSApplicationTerminateReply,
            Imp,
        >(should_terminate);
        ffi::class_addMethod(
            (class as *const AnyClass).cast_mut(),
            sel!(applicationShouldTerminate:),
            imp,
            c"Q@:@".as_ptr(),
        );
    }
}
