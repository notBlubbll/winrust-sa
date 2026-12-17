//! The window inventory: list the desktop's windows, act on them, and hand a path to the shell.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromWindow,
};
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GA_ROOT, GWL_EXSTYLE, GW_OWNER, GetAncestor, GetClassNameW,
    GetCursorPos, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, SetForegroundWindow, ShowWindow, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE,
    SW_SHOWNORMAL, WM_CLOSE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, PostMessageW,
};

use crate::geometry::Rect;

/// One top-level window of the desktop, as a taskbar sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppWindow {
    id: isize,
    /// Its title bar text.
    pub title: String,
    /// The full path of the process that owns it.
    pub exe_path: String,
    /// The file name of that process, such as `explorer.exe`.
    pub exe_name: String,
    /// The process id.
    pub pid: u32,
    /// Whether it is minimized.
    pub minimized: bool,
    /// Its visible frame, without the invisible resize borders.
    pub rect: Rect,
}

impl AppWindow {
    /// The window handle, as a plain number.
    pub fn id(&self) -> isize {
        self.id
    }

    /// The key its taskbar button shares: one per executable.
    pub fn group(&self) -> String {
        self.exe_path.to_lowercase()
    }
}

/// An `HWND` from its plain number.
fn hwnd(id: isize) -> HWND {
    id as HWND
}

/// A `HWND` as a plain number.
fn id_of(h: HWND) -> isize {
    h as isize
}

/// Every visible, titled, top-level window, in z-order, top first.
pub fn list_windows() -> Vec<AppWindow> {
    let mut out: Vec<AppWindow> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), &mut out as *mut _ as LPARAM);
    }
    out
}

unsafe extern "system" fn collect(h: HWND, data: LPARAM) -> windows_sys::core::BOOL {
    unsafe {
        let out = &mut *(data as *mut Vec<AppWindow>);
        if let Some(window) = describe(h) {
            out.push(window);
        }
    }
    1 // keep enumerating
}

/// The window as a taskbar row, or none when it is not one (hidden, a tool, a shell surface, ...).
unsafe fn describe(h: HWND) -> Option<AppWindow> {
    unsafe {
        if h.is_null() || IsWindowVisible(h) == 0 || GetAncestor(h, GA_ROOT) != h {
            return None;
        }
        if matches!(
            class_name(h).as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "MultitaskingViewFrame"
                | "ForegroundStaging"
        ) {
            return None;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            h,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut _ as *mut _,
            size_of::<u32>() as u32,
        ) == 0
            && cloaked != 0
        {
            return None;
        }
        let ex_style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if ex_style & WS_EX_TOOLWINDOW != 0 {
            return None;
        }
        let title = window_text(h);
        if title.is_empty() {
            return None;
        }
        let owner = GetWindow(h, GW_OWNER);
        if !owner.is_null() && ex_style & WS_EX_APPWINDOW == 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        let exe_path = process_path(pid);
        let exe_name = exe_path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or_default()
            .to_string();
        Some(AppWindow {
            id: id_of(h),
            title,
            exe_path,
            exe_name,
            pid,
            minimized: IsIconic(h) != 0,
            rect: frame(id_of(h)),
        })
    }
}

unsafe fn class_name(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

unsafe fn window_text(h: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(h) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The executable behind a process id, or an empty string when it cannot be read.
unsafe fn process_path(pid: u32) -> String {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let path = if QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len) != 0 {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        };
        CloseHandle(process);
        path
    }
}

/// The visible frame of a window: without the invisible resize borders Windows 10/11 add around it.
pub fn frame(id: isize) -> Rect {
    unsafe {
        let h = hwnd(id);
        let mut r: RECT = std::mem::zeroed();
        if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut r as *mut _ as *mut _,
            size_of::<RECT>() as u32,
        ) == 0
        {
            return Rect::new(r.left, r.top, r.right, r.bottom);
        }
        if GetWindowRect(h, &mut r) != 0 {
            return Rect::new(r.left, r.top, r.right, r.bottom);
        }
        Rect::default()
    }
}

/// The window in front, if any.
pub fn foreground() -> Option<isize> {
    let h = unsafe { GetForegroundWindow() };
    if h.is_null() { None } else { Some(id_of(h)) }
}

/// Brings a window to the front, restoring it first when minimized.
pub fn activate(id: isize) {
    unsafe {
        let h = hwnd(id);
        if h.is_null() || IsWindow(h) == 0 {
            return;
        }
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        // Windows only lets the foreground thread set the foreground window: attach to it for the call.
        let front = GetForegroundWindow();
        let front_thread = if front.is_null() {
            0
        } else {
            GetWindowThreadProcessId(front, ptr::null_mut())
        };
        let here = GetCurrentThreadId();
        let attached = front_thread != 0
            && front_thread != here
            && AttachThreadInput(here, front_thread, 1) != 0;
        BringWindowToTop(h);
        SetForegroundWindow(h);
        SetActiveWindow(h);
        if attached {
            AttachThreadInput(here, front_thread, 0);
        }
    }
}

/// Minimizes a window.
pub fn minimize(id: isize) {
    unsafe {
        let h = hwnd(id);
        if !h.is_null() && IsWindow(h) != 0 {
            ShowWindow(h, SW_MINIMIZE);
        }
    }
}

/// Asks a window to close, as its X does.
pub fn close(id: isize) {
    unsafe {
        let h = hwnd(id);
        if !h.is_null() && IsWindow(h) != 0 {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
    }
}

/// Maximizes a window through the system, so its restore size is kept.
pub fn maximize(id: isize) {
    unsafe {
        let h = hwnd(id);
        if !h.is_null() && IsWindow(h) != 0 {
            ShowWindow(h, SW_MAXIMIZE);
        }
    }
}

/// The work area (the monitor minus the taskbar) of a window's monitor, or of the primary monitor for none.
pub fn work_area(id: Option<isize>) -> Rect {
    monitor_part(id, |info| Rect::new(
        info.rcWork.left,
        info.rcWork.top,
        info.rcWork.right,
        info.rcWork.bottom,
    ))
}

/// The full rectangle of a window's monitor, or of the primary monitor for none.
pub fn monitor_rect(id: Option<isize>) -> Rect {
    monitor_part(id, |info| Rect::new(
        info.rcMonitor.left,
        info.rcMonitor.top,
        info.rcMonitor.right,
        info.rcMonitor.bottom,
    ))
}

fn monitor_part(id: Option<isize>, part: impl Fn(&MONITORINFO) -> Rect) -> Rect {
    unsafe {
        let h = id.map(hwnd).unwrap_or(ptr::null_mut());
        let monitor = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return Rect::default();
        }
        part(&info)
    }
}

/// The primary monitor's rectangle, for placing a window before one exists.
pub fn primary_monitor_rect() -> Rect {
    unsafe {
        let monitor = MonitorFromWindow(ptr::null_mut(), MONITOR_DEFAULTTOPRIMARY);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return Rect::default();
        }
        Rect::new(
            info.rcMonitor.left,
            info.rcMonitor.top,
            info.rcMonitor.right,
            info.rcMonitor.bottom,
        )
    }
}

/// The pointer, in physical screen pixels.
pub fn cursor_pos() -> (i32, i32) {
    let mut point: POINT = unsafe { std::mem::zeroed() };
    unsafe {
        GetCursorPos(&mut point);
    }
    (point.x, point.y)
}

/// Hands a path to the shell: a folder or a file opens in its default program.
pub fn open_path(path: &std::path::Path) -> bool {
    let wide = |s: &OsStr| -> Vec<u16> { s.encode_wide().chain([0]).collect() };
    let file = wide(path.as_os_str());
    let verb = wide(OsStr::new("open"));
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}
