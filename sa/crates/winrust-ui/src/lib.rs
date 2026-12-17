//! Reusable GPUI components for WinRust SA, built on Ely.
//!
//! Nothing here calls Win32: the same components render on the desktop and in the
//! browser (GPUI's web target), and the platform-specific parts live in `winrust-win32`.
//! The file browser reads through [`FsBackend`], so a browser app plugs an in-memory
//! backend where the desktop plugs the disk.

pub mod files;
pub mod overlay;
pub mod window_list;

pub use files::{DiskFs, FileBrowser, FsBackend, FsEntry, MemoryFs};
pub use overlay::OverlayBar;
pub use window_list::{OnWindowAction, WindowAction, WindowList, WindowRow};
