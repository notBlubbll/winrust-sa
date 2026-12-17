//! The styles and placement of a taskbar overlay window: topmost, never activated, at the screen's bottom edge.

use std::ptr;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, GWL_EXSTYLE, HWND_TOPMOST, SW_HIDE, SW_SHOWNA, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongW, SetWindowPos, ShowWindow, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

use crate::geometry::Rect;
use crate::window::{monitor_rect, work_area};

/// Where an overlay bar sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayPlacement {
    /// Over the Windows taskbar, at the screen's bottom edge.
    OverTaskbar,
    /// Above the taskbar, inside the work area.
    AboveTaskbar,
}

/// A taskbar overlay's looks: a topmost tool window that takes no focus.
///
/// Call it once the window exists, from the callback that creates it.
pub fn configure_overlay(id: isize) {
    unsafe {
        let h = id as HWND;
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        SetWindowLongW(
            h,
            GWL_EXSTYLE,
            (ex | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE) as i32,
        );
        SetWindowPos(
            h,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// Places the bar across a monitor's bottom edge and returns the rectangle it took.
pub fn place_overlay(
    id: isize,
    height: i32,
    margin: i32,
    placement: OverlayPlacement,
) -> Rect {
    let area = match placement {
        OverlayPlacement::OverTaskbar => monitor_rect(Some(id)),
        OverlayPlacement::AboveTaskbar => work_area(Some(id)),
    };
    let rect = Rect::new(
        area.left + margin,
        area.bottom - height - margin,
        area.right - margin,
        area.bottom - margin,
    );
    set_rect(id, rect);
    rect
}

/// Moves and resizes a window in physical pixels.
pub fn set_rect(id: isize, rect: Rect) {
    unsafe {
        SetWindowPos(
            id as HWND,
            ptr::null_mut(),
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

fn update_style(id: isize, flag: u32, on: bool) {
    unsafe {
        let h = id as HWND;
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let ex = if on { ex | flag } else { ex & !flag };
        SetWindowLongW(h, GWL_EXSTYLE, ex as i32);
    }
}

/// Puts the window above all others, or back in the normal order.
pub fn set_topmost(id: isize, on: bool) {
    update_style(id, WS_EX_TOPMOST as u32, on);
    unsafe {
        SetWindowPos(
            id as HWND,
            if on { HWND_TOPMOST } else { ptr::null_mut() },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Keeps the window from taking focus when clicked.
pub fn set_no_activate(id: isize, on: bool) {
    update_style(id, WS_EX_NOACTIVATE as u32, on);
}

/// Lets the pointer through to what is under the window.
pub fn set_click_through(id: isize, on: bool) {
    update_style(id, WS_EX_TRANSPARENT as u32, on);
}

/// Shows or hides the bar without activating it.
pub fn show(id: isize, on: bool) {
    unsafe {
        ShowWindow(id as HWND, if on { SW_SHOWNA } else { SW_HIDE });
    }
}
