//! The few bridges between GPUI and Win32 that the app needs.

use std::path::PathBuf;

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// The folder the exe sits in: the root of the file browser and of the app's own files.
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The window's Win32 handle as a plain number, for the `winrust-win32` calls.
pub fn hwnd(window: &Window) -> Option<isize> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
        _ => None,
    }
}
