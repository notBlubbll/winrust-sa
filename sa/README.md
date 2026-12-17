# WinRust SA

The reusable pieces of WinRust as standalone components, plus a GPUI demo app built on
[Ely](https://elygpui.com/components/).

This folder is its own Cargo workspace (`sa/`), next to the WinRust shell workspace at the
repository root. The shell's build scripts are unchanged; `sa` is excluded from its workspace.

## What is inside

| Crate | What it is | Depends on |
|---|---|---|
| `crates/winrust-win32` | Standalone Win32 services: the window inventory, snapping / magnet sticking / tiling with a background drag watcher, and the styles and placement of a taskbar overlay window. Geometry is platform-free and tested. | `windows-sys` |
| `crates/winrust-ui` | Reusable GPUI views: a file browser over a pluggable file system, a window list, and the taskbar overlay bar. | `ely-gpui-component`, `gpui` |
| `crates/winrust-ui-web` | The browser build: the same views on GPUI's web target, with the in-memory file system. | `gpui_platform_web`, `wasm-bindgen` |
| `crates/winrust-sa` | The app: pages for windows, files and settings, buttons that spawn demo windows, and the overlay window with an enable toggle. | both, plus `gpui_platform` |

`winrust-ui` calls no Win32 function, so the same views build for the browser target
(`gpui_web`): `FileBrowser` reads through the `FsBackend` trait, `MemoryFs` is an in-memory
backend for the browser, tests and demos, and `DiskFs` is the desktop one. The components
are based on the Ely component library, the one the [elygpui.com](https://elygpui.com/components/)
gallery shows.

## What the app does

- **Window system**: lists every visible top-level window in z-order, with its program, and
  activates, minimizes, closes, snaps or maximizes any of them. "Tile all" arranges them in a grid.
- **Snapping**: the toggle in Settings (or on the Windows page) starts a background Win32 event
  watcher. Dropping a window on a screen edge snaps it to that half (top edge maximizes); a moved
  window sticks to the edges of the monitor and of the windows beside it, within the magnet distance.
- **Taskbar overlay**: the toggle opens a topmost, never-activated bar at the bottom of the
  primary monitor, over the Windows taskbar. It lists the open windows (click one to bring it
  forward), shows the clock, and closes from its X or with the toggle.
- **Files**: the file browser is rooted at the folder of the exe and cannot climb above it;
  folders open in place and files go to their default program.
- **Demo windows**: every button on the Overview page opens a real GPUI window with a tour of
  Ely components (buttons, forms, feedback, and the file browser itself).

## Run

Requirements: Windows 10/11 x64, Rust 1.100 or later with the MSVC toolchain (Visual Studio
Build Tools with the C++ workload and the Windows SDK, which has `fxc.exe` for GPUI's shaders).

```powershell
cd sa
cargo run -p winrust-sa
```

Tests for the platform-independent parts:

```powershell
cargo test -p winrust-win32
```

The browser build needs the `wasm32-unknown-unknown` target and a `wasm-bindgen`
CLI matching the version in `Cargo.lock`:

```powershell
rustup target add wasm32-unknown-unknown
powershell -ExecutionPolicy Bypass -File web-serve.ps1   # builds, then serves http://localhost:8000/
```

`web-serve.ps1` sets `RUSTC_BOOTSTRAP=1` because GPUI's web `wasm_thread` dependency
uses an unstable feature on stable Rust, as it does in Zed. `-NoBuild` serves the last
build; the server is plain `python -m http.server`.

The first build is long: GPUI, the renderer and the Ely components compile from source. The
GPUI patch in `sa/Cargo.toml` is the snapshot Ely pins; it must match Ely's, or the two GPUI
types do not fit together.

## Notes

- The file browser's root is the exe's folder, so a debug run starts in `sa/target/debug`.
- The overlay is an overlay, not a replacement: it draws over the Windows taskbar while it is
  on. Turning it off leaves the system as it was.
- Snapping changes other programs' windows only when the user drops them on an edge or moves
  them near another window; it is off by default.
- The WinRust shell workspace at the repository root is untouched; its README, plugins and
  build scripts still apply.
