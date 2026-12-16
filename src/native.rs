//! What macbar asks AppKit itself, beside the menu bar item.

use std::path::PathBuf;

use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWindowStyleMask, NSWorkspace};
use objc2_foundation::NSString;

/// Runs `work` on the main thread: now when already there, else queued.
pub(crate) fn on_main(work: impl FnOnce() + Send + 'static) {
    if MainThreadMarker::new().is_some() {
        work();
    } else {
        DispatchQueue::main().exec_async(work);
    }
}

/// Brings macbar to the front, which showing a panel alone does not do.
pub(crate) fn activate() {
    on_main(|| {
        if let Some(mtm) = MainThreadMarker::new() {
            NSApplication::sharedApplication(mtm).activate();
        }
    });
}

/// Closes every window, a minimized one and the About panel included, as its
/// close button would.
pub(crate) fn close_windows() {
    on_main(|| {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        for window in NSApplication::sharedApplication(mtm).windows() {
            let open = window.isVisible() || window.isMiniaturized();
            if open && window.styleMask().contains(NSWindowStyleMask::Closable) {
                window.performClose(None);
            }
        }
    });
}

/// Where the app with this bundle ID is installed.
pub(crate) fn app_path(bundle_id: &str) -> Option<PathBuf> {
    let app = NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))?;
    Some(PathBuf::from(app.path()?.to_string()))
}
