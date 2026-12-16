//! Calls into the native windows (`swift/Bridge.swift`): on the main thread,
//! with structured values as JSON.

use std::ffi::{CString, c_char};

use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use serde::Serialize;

/// Runs `work` on the main thread: now when already there, else queued.
pub(crate) fn on_main(work: impl FnOnce() + Send + 'static) {
    if MainThreadMarker::new().is_some() {
        work();
    } else {
        DispatchQueue::main().exec_async(work);
    }
}

/// Sends `value` to a Swift function that takes one JSON string. The string is
/// freed when `receive` returns, so it has to copy what it keeps.
pub(crate) fn send(value: &impl Serialize, receive: unsafe extern "C" fn(*const c_char)) {
    let json = serde_json::to_string(value)
        .map_err(|err| err.to_string())
        .and_then(|json| CString::new(json).map_err(|err| err.to_string()));
    match json {
        Ok(json) => on_main(move || {
            // SAFETY: on the main thread; every caller passes a function of
            // swift/Bridge.swift, which all decode the string before returning.
            unsafe { receive(json.as_ptr()) }
        }),
        Err(err) => eprintln!("macbar: a native window could not be updated: {err}"),
    }
}

/// Closes every window, the Map and About included, as its close button would.
pub fn close_windows() {
    on_main(|| {
        // SAFETY: on the main thread.
        unsafe { macbar_windows_close() }
    });
}

// swift/Bridge.swift
unsafe extern "C" {
    fn macbar_windows_close();
}
