//! What ViPet knows about the desktop: monitors, window positions, the pointer and sign-in startup.

use super::{last_error, wide};
use crate::character::Result;
use crate::scenery::{Area, Ledge, Window, is_fullscreen, visible_ledges};
use std::{mem, ptr};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::BOOL;

/// One monitor.
#[derive(Clone, Copy)]
pub struct Layout {
    /// Without the taskbar.
    pub area: Area,
    /// With the taskbar.
    pub monitor: Area,
    /// 1.0 at 100% display scaling.
    pub scale: f32,
}

/// The monitor nearest to a point.
pub fn read_layout(near: POINT) -> Result<Layout> {
    unsafe {
        let monitor = MonitorFromPoint(near, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = mem::zeroed();
        info.cbSize = mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return Err(last_error("GetMonitorInfo"));
        }
        let (mut dpi, mut dpi_y) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        let area = |r: RECT| Area {
            left: r.left as f32,
            right: r.right as f32,
            top: r.top as f32,
            ground: r.bottom as f32,
        };
        Ok(Layout { area: area(info.rcWork), monitor: area(info.rcMonitor), scale: dpi as f32 / 96.0 })
    }
}

/// The desktop itself is a window that fills the screen.
fn is_desktop(hwnd: HWND) -> bool {
    let mut name = [0u16; 32];
    let length = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) }.max(0) as usize;
    let name = String::from_utf16_lossy(&name[..length]);
    name == "Progman" || name == "WorkerW"
}

unsafe extern "system" fn collect_window(hwnd: HWND, found: LPARAM) -> BOOL {
    unsafe {
        // Cheapest checks first: most windows are hidden.
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return 1;
        }
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let overlay = WS_EX_LAYERED | WS_EX_NOACTIVATE; // Includes the pet and what it leaves behind.
        if style & WS_EX_TRANSPARENT != 0 || style & overlay == overlay || is_desktop(hwnd) {
            return 1;
        }
        // "Cloaked" windows exist but are not shown, such as those on other virtual desktops.
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        if cloaked != 0 {
            return 1;
        }
        // The visible frame, without the invisible resize border and shadow.
        let mut r: RECT = mem::zeroed();
        let size = mem::size_of::<RECT>() as u32;
        if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut r).cast(), size) != 0
            && GetWindowRect(hwnd, &mut r) == 0
        {
            return 1;
        }
        if r.right > r.left && r.bottom > r.top {
            // SAFETY: `found` is the vector passed in by `find_windows`, which outlives this call.
            (*(found as *mut Vec<Window>)).push(Window {
                id: hwnd as isize,
                left: r.left as f32,
                top: r.top as f32,
                right: r.right as f32,
                bottom: r.bottom as f32,
                can_perch: style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) == 0 && GetWindowTextLengthW(hwnd) > 0,
                borderless: GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION,
                always_on_top: style & WS_EX_TOPMOST != 0,
            });
        }
        1
    }
}

/// Looks only at window positions, never at their contents. From the front window to the back one.
fn find_windows() -> Vec<Window> {
    let mut windows: Vec<Window> = Vec::new();
    unsafe { EnumWindows(Some(collect_window), &raw mut windows as LPARAM) };
    windows
}

pub fn find_ledges() -> Vec<Ledge> {
    visible_ledges(&find_windows())
}

pub fn has_fullscreen_app(monitor: &Area) -> bool {
    is_fullscreen(&find_windows(), monitor)
}

/// Fails while the screen is locked.
pub fn try_cursor() -> Option<POINT> {
    let mut at = POINT { x: 0, y: 0 };
    (unsafe { GetCursorPos(&mut at) } != 0).then_some(at)
}

pub fn cursor() -> POINT {
    try_cursor().unwrap_or(POINT { x: 0, y: 0 })
}

pub fn is_mouse_button_down() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|&key| unsafe { GetAsyncKeyState(key as i32) } < 0)
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_NAME: &str = "ViPet";

fn run_command() -> Option<Vec<u16>> {
    std::env::current_exe().ok().map(|exe| wide(&format!("\"{}\" {}", exe.display(), crate::QUIET_START)))
}

/// Whether Windows starts this copy of ViPet at sign-in.
pub fn starts_with_windows() -> bool {
    let mut text = [0u16; 1024];
    let mut bytes = mem::size_of_val(&text) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            wide(RUN_NAME).as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    result == ERROR_SUCCESS && run_command().is_some_and(|c| text[..bytes as usize / 2] == c)
}

pub fn set_starts_with_windows(on: bool) -> Result<()> {
    let (key, name) = (wide(RUN_KEY), wide(RUN_NAME));
    let result = if on {
        let command = run_command().ok_or("Cannot locate ViPet")?;
        let bytes = mem::size_of_val(command.as_slice()) as u32;
        unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, command.as_ptr().cast(), bytes)
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) }
    };
    if result == ERROR_SUCCESS || (!on && result == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        let reason = std::io::Error::from_raw_os_error(result as i32);
        Err(format!("Cannot change whether ViPet starts with Windows: {reason}"))
    }
}
