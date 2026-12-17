//! Standalone Win32 building blocks for WinRust SA.
//!
//! Three parts, each usable on its own:
//! - [`window`]: the window inventory (list, activate, minimize, close, open a path).
//! - [`snap`]: snapping, magnet sticking and tiling, plus a background drag watcher.
//! - [`taskbar`]: the styles and placement of an always-on-top overlay window.
//!
//! The geometry in [`geometry`] is platform-free and tested everywhere; the rest is
//! Windows-only and behind `cfg(windows)` so the crate still type-checks on other hosts.

pub mod geometry;

#[cfg(windows)]
pub mod snap;
#[cfg(windows)]
pub mod taskbar;
#[cfg(windows)]
pub mod window;

pub use geometry::{Rect, Side};

#[cfg(windows)]
pub use snap::{SnapWatcher, SnapZone, magnet_window, snap_window, tile_windows};
#[cfg(windows)]
pub use taskbar::{
    OverlayPlacement, configure_overlay, place_overlay, set_click_through, set_no_activate,
    set_rect, set_topmost, show,
};
#[cfg(windows)]
pub use window::{
    AppWindow, activate, close, cursor_pos, foreground, frame, list_windows, maximize, minimize,
    monitor_rect, open_path, primary_monitor_rect, work_area,
};
