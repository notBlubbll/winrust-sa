//! Snapping, magnet sticking and tiling, with a background watcher for windows dragged to a screen edge.

use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EnumWindows, GetCursorPos, GetMessageW, GetWindowLongW, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, MSG, PostThreadMessageW, SW_MAXIMIZE, SW_RESTORE, SWP_NOACTIVATE,
    SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow, TranslateMessage, WM_QUIT, WS_THICKFRAME,
    GWL_STYLE,
};

use crate::geometry::Rect;
use crate::window::{frame, monitor_rect, work_area};

/// Where a window can be put inside its monitor's work area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapZone {
    /// The left half.
    LeftHalf,
    /// The right half.
    RightHalf,
    /// The top half.
    TopHalf,
    /// The bottom half.
    BottomHalf,
    /// The left third.
    LeftThird,
    /// The middle third.
    CenterThird,
    /// The right third.
    RightThird,
    /// The left two thirds.
    LeftTwoThirds,
    /// The right two thirds.
    RightTwoThirds,
    /// The top-left quarter.
    TopLeft,
    /// The top-right quarter.
    TopRight,
    /// The bottom-left quarter.
    BottomLeft,
    /// The bottom-right quarter.
    BottomRight,
    /// Centered at two thirds of the work area.
    Center,
    /// The whole work area, maximized by the system.
    Maximize,
}

impl SnapZone {
    /// Every zone, in a menu's order.
    pub const ALL: [SnapZone; 15] = [
        SnapZone::LeftHalf,
        SnapZone::RightHalf,
        SnapZone::TopHalf,
        SnapZone::BottomHalf,
        SnapZone::LeftThird,
        SnapZone::CenterThird,
        SnapZone::RightThird,
        SnapZone::LeftTwoThirds,
        SnapZone::RightTwoThirds,
        SnapZone::TopLeft,
        SnapZone::TopRight,
        SnapZone::BottomLeft,
        SnapZone::BottomRight,
        SnapZone::Center,
        SnapZone::Maximize,
    ];

    /// The short name a button shows.
    pub fn label(self) -> &'static str {
        match self {
            SnapZone::LeftHalf => "Left half",
            SnapZone::RightHalf => "Right half",
            SnapZone::TopHalf => "Top half",
            SnapZone::BottomHalf => "Bottom half",
            SnapZone::LeftThird => "Left third",
            SnapZone::CenterThird => "Center third",
            SnapZone::RightThird => "Right third",
            SnapZone::LeftTwoThirds => "Left two thirds",
            SnapZone::RightTwoThirds => "Right two thirds",
            SnapZone::TopLeft => "Top left",
            SnapZone::TopRight => "Top right",
            SnapZone::BottomLeft => "Bottom left",
            SnapZone::BottomRight => "Bottom right",
            SnapZone::Center => "Center",
            SnapZone::Maximize => "Maximize",
        }
    }

    /// The part of a work area it takes, as fractions of width and height.
    pub fn fractions(self) -> (f32, f32, f32, f32) {
        match self {
            SnapZone::LeftHalf => (0.0, 0.0, 0.5, 1.0),
            SnapZone::RightHalf => (0.5, 0.0, 1.0, 1.0),
            SnapZone::TopHalf => (0.0, 0.0, 1.0, 0.5),
            SnapZone::BottomHalf => (0.0, 0.5, 1.0, 1.0),
            SnapZone::LeftThird => (0.0, 0.0, 1.0 / 3.0, 1.0),
            SnapZone::CenterThird => (1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0),
            SnapZone::RightThird => (2.0 / 3.0, 0.0, 1.0, 1.0),
            SnapZone::LeftTwoThirds => (0.0, 0.0, 2.0 / 3.0, 1.0),
            SnapZone::RightTwoThirds => (1.0 / 3.0, 0.0, 1.0, 1.0),
            SnapZone::TopLeft => (0.0, 0.0, 0.5, 0.5),
            SnapZone::TopRight => (0.5, 0.0, 1.0, 0.5),
            SnapZone::BottomLeft => (0.0, 0.5, 0.5, 1.0),
            SnapZone::BottomRight => (0.5, 0.5, 1.0, 1.0),
            SnapZone::Center => (1.0 / 6.0, 1.0 / 6.0, 5.0 / 6.0, 5.0 / 6.0),
            SnapZone::Maximize => (0.0, 0.0, 1.0, 1.0),
        }
    }
}

/// Puts a window in a zone of its monitor's work area.
pub fn snap_window(id: isize, zone: SnapZone) -> bool {
    unsafe {
        let h = id as HWND;
        if h.is_null() || IsWindow(h) == 0 {
            return false;
        }
        if zone == SnapZone::Maximize {
            ShowWindow(h, SW_MAXIMIZE);
            return true;
        }
        let work = work_area(Some(id));
        if work.is_empty() {
            return false;
        }
        ShowWindow(h, SW_RESTORE);
        let (x0, y0, x1, y1) = zone.fractions();
        let target = work.fraction(x0, y0, x1, y1);
        SetWindowPos(
            h,
            ptr::null_mut(),
            target.left,
            target.top,
            target.width(),
            target.height(),
            SWP_NOZORDER | SWP_NOACTIVATE,
        ) != 0
    }
}

/// Lays the windows out side by side in a grid over each one's work area.
pub fn tile_windows(ids: &[isize]) {
    let count = ids.len() as i32;
    if count == 0 {
        return;
    }
    let columns = (count as f64).sqrt().ceil() as i32;
    let rows = (count + columns - 1) / columns;
    for (index, id) in ids.iter().enumerate() {
        let index = index as i32;
        let (column, row) = (index % columns, index / columns);
        let work = work_area(Some(*id));
        if work.is_empty() {
            continue;
        }
        let target = work.fraction(
            column as f32 / columns as f32,
            row as f32 / rows as f32,
            (column + 1) as f32 / columns as f32,
            (row + 1) as f32 / rows as f32,
        );
        unsafe {
            let h = *id as HWND;
            if h.is_null() || IsWindow(h) == 0 {
                continue;
            }
            ShowWindow(h, SW_RESTORE);
            SetWindowPos(
                h,
                ptr::null_mut(),
                target.left,
                target.top,
                target.width(),
                target.height(),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

/// How far to move `rect` so its nearest edge within `distance` lands on one of the lines.
fn magnet(rect: Rect, xs: &[i32], ys: &[i32], distance: i32) -> (i32, i32) {
    let best = |start: i32, end: i32, lines: &[i32]| {
        lines
            .iter()
            .flat_map(|&line| [line - start, line - end])
            .filter(|value| value.abs() <= distance)
            .min_by_key(|value| value.abs())
            .unwrap_or(0)
    };
    (
        best(rect.left, rect.right, xs),
        best(rect.top, rect.bottom, ys),
    )
}

/// Pulls a just-moved window to the monitor's edges or to the edges of the windows beside it.
pub fn magnet_window(id: isize) {
    magnet_window_with(id, 14);
}

fn magnet_window_with(id: isize, distance: i32) {
    let rect = frame(id);
    let work = work_area(Some(id));
    if work.is_empty() {
        return;
    }
    let (mut xs, mut ys) = (vec![work.left, work.right], vec![work.top, work.bottom]);
    for other in top_level_windows().into_iter().filter(|&other| other != id) {
        if unsafe { IsIconic(other as HWND) != 0 || IsZoomed(other as HWND) != 0 } {
            continue;
        }
        let f = frame(other);
        if f.top < rect.bottom && f.bottom > rect.top {
            xs.extend([f.left, f.right]);
        }
        if f.left < rect.right && f.right > rect.left {
            ys.extend([f.top, f.bottom]);
        }
    }
    let (dx, dy) = magnet(rect, &xs, &ys, distance);
    if (dx, dy) != (0, 0) {
        unsafe {
            let h = id as HWND;
            let mut raw: windows_sys::Win32::Foundation::RECT = std::mem::zeroed();
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(h, &mut raw);
            SetWindowPos(
                h,
                ptr::null_mut(),
                raw.left + dx,
                raw.top + dy,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

fn top_level_windows() -> Vec<isize> {
    let mut out: Vec<isize> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect_id), &mut out as *mut _ as LPARAM);
    }
    out
}

unsafe extern "system" fn collect_id(h: HWND, data: LPARAM) -> windows_sys::core::BOOL {
    unsafe {
        let out = &mut *(data as *mut Vec<isize>);
        if !h.is_null() && IsWindowVisible(h) != 0 {
            out.push(h as isize);
        }
    }
    1
}

// The event hook has no user data, so one watcher per process shares these.
static ENABLED: AtomicBool = AtomicBool::new(false);
static MAGNET_DISTANCE: AtomicI32 = AtomicI32::new(14);
static DRAG_WIDTH: AtomicI32 = AtomicI32::new(0);
static DRAG_HEIGHT: AtomicI32 = AtomicI32::new(0);
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);

/// Keeps a background thread listening for the end of a window drag and snapping or sticking the window.
///
/// Dropping it stops the thread. One watcher per process: the Win32 event hook carries no user data.
pub struct SnapWatcher {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SnapWatcher {
    /// Starts the watcher, snapping now if `enabled`.
    pub fn start(enabled: bool, magnet_distance: i32) -> Self {
        ENABLED.store(enabled, Ordering::SeqCst);
        MAGNET_DISTANCE.store(magnet_distance, Ordering::SeqCst);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_in_thread = stop.clone();
        let thread = thread::Builder::new()
            .name("winrust-snap".into())
            .spawn(move || run(stop_in_thread));
        Self {
            stop,
            thread: thread.ok(),
        }
    }

    /// Turns snapping on or off while the watcher runs.
    pub fn set_enabled(&self, on: bool) {
        ENABLED.store(on, Ordering::SeqCst);
    }

    /// How close an edge must be to stick, in physical pixels.
    pub fn set_magnet_distance(&self, pixels: i32) {
        MAGNET_DISTANCE.store(pixels.max(0), Ordering::SeqCst);
    }
}

impl Drop for SnapWatcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let tid = HOOK_THREAD.load(Ordering::SeqCst);
        if tid != 0 {
            unsafe {
                PostThreadMessageW(tid, WM_QUIT, 0, 0);
            }
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        HOOK_THREAD.store(0, Ordering::SeqCst);
    }
}

fn run(stop: Arc<AtomicBool>) {
    unsafe {
        let hook = SetWinEventHook(
            0x000A, // EVENT_SYSTEM_MOVESIZESTART
            0x000B, // EVENT_SYSTEM_MOVESIZEEND
            ptr::null_mut(),
            Some(on_window_event),
            0,
            0,
            0, // WINEVENT_OUTOFCONTEXT
        );
        HOOK_THREAD.store(windows_sys::Win32::System::Threading::GetCurrentThreadId(), Ordering::SeqCst);
        let mut message: MSG = std::mem::zeroed();
        while !stop.load(Ordering::SeqCst) && GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        HOOK_THREAD.store(0, Ordering::SeqCst);
        let _ = UnhookWinEvent(hook);
    }
}

unsafe extern "system" fn on_window_event(
    _hook: windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK,
    event: u32,
    h: HWND,
    object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    unsafe {
        if object != 0 || h.is_null() || !ENABLED.load(Ordering::Relaxed) {
            return;
        }
        match event {
            0x000A => {
                // The drag starts: remember its size, so the end can tell a move from a resize.
                let rect = frame(h as isize);
                DRAG_WIDTH.store(rect.width(), Ordering::Relaxed);
                DRAG_HEIGHT.store(rect.height(), Ordering::Relaxed);
            }
            0x000B => {
                if IsWindowVisible(h) == 0 || IsZoomed(h) != 0 {
                    return;
                }
                if edge_snap(h) {
                    return;
                }
                let rect = frame(h as isize);
                if (rect.width(), rect.height())
                    == (
                        DRAG_WIDTH.load(Ordering::Relaxed),
                        DRAG_HEIGHT.load(Ordering::Relaxed),
                    )
                {
                    magnet_window_with(h as isize, MAGNET_DISTANCE.load(Ordering::Relaxed));
                }
            }
            _ => {}
        }
    }
}

/// A drop with the pointer on a screen edge: left / right edge is that half, top edge is maximized.
unsafe fn edge_snap(h: HWND) -> bool {
    unsafe {
        if GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME == 0 {
            return false;
        }
        let mut point: POINT = std::mem::zeroed();
        GetCursorPos(&mut point);
        let monitor = monitor_rect(Some(h as isize));
        if monitor.is_empty() {
            return false;
        }
        let work = work_area(Some(h as isize));
        if point.y <= monitor.top + 1 {
            ShowWindow(h, SW_MAXIMIZE);
        } else if point.x <= monitor.left + 1 {
            let half = work.width() / 2;
            SetWindowPos(
                h,
                ptr::null_mut(),
                work.left,
                work.top,
                half,
                work.height(),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        } else if point.x >= monitor.right - 2 {
            let half = work.width() / 2;
            SetWindowPos(
                h,
                ptr::null_mut(),
                work.left + half,
                work.top,
                half,
                work.height(),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_are_inside_the_unit_square() {
        for zone in SnapZone::ALL {
            let (x0, y0, x1, y1) = zone.fractions();
            assert!(x0 >= 0.0 && y0 >= 0.0 && x1 <= 1.0 && y1 <= 1.0, "{zone:?}");
            assert!(x0 < x1 && y0 < y1, "{zone:?}");
        }
    }

    #[test]
    fn magnet_finds_the_nearest_edge() {
        let rect = Rect::new(100, 100, 300, 200);
        assert_eq!(magnet(rect, &[102, 1000], &[500], 14), (2, 0));
        assert_eq!(magnet(rect, &[90], &[195], 14), (-10, -5));
        assert_eq!(magnet(rect, &[500], &[500], 14), (0, 0));
        // beyond the distance: no pull
        assert_eq!(magnet(rect, &[130], &[230], 14), (0, 0));
    }
}
