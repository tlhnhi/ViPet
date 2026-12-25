//! The settings window, made of standard Windows controls. Every change applies at once.

use super::desktop::{cursor, read_layout};
use super::{SETTINGS_CHANGED, SETTINGS_DONE, last_error, notify, wide};
use crate::character::Result;
use crate::settings::{Clingy, LARGEST, SIZE_STEP, SMALLEST, Settings, fit_size};
use std::{mem, ptr};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::PCWSTR;

/// Missing from windows-sys.
const TBM_GETPOS: u32 = WM_USER;
const SS_RIGHT: i32 = 2;

const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_POPUP;
const WIDTH: i32 = 380;
const HEIGHT: i32 = 356;
/// Height of the first row, which is left out when there is only one character.
const CHARACTER_ROW: i32 = 38;

const CHARACTER: i32 = 101;
const CLINGY: i32 = 102;
const CLINGY_TEXT: i32 = 103;
const VOLUME: i32 = 104;
const MUTE: i32 = 105;
const FULLSCREEN: i32 = 106;
const STARTUP: i32 = 107;
/// Its positions are steps of `SIZE_STEP` percent.
const SIZE: i32 = 108;
const SIZE_TEXT: i32 = 109;

/// Id, left, top, width and height of each control at 100% scaling.
const PLACES: [(i32, i32, i32, i32, i32); 15] = [
    (201, 20, 24, 100, 20),
    (CHARACTER, 124, 20, 236, 240), // The height includes the open list.
    (205, 20, 62, 100, 20),
    (SIZE, 118, 58, 200, 30),
    (SIZE_TEXT, 320, 62, 40, 20),
    (202, 20, 100, 100, 20),
    (CLINGY, 124, 96, 236, 240),
    (CLINGY_TEXT, 124, 126, 236, 50),
    (203, 20, 186, 100, 20),
    (VOLUME, 118, 182, 248, 30),
    (MUTE, 124, 218, 236, 22),
    (FULLSCREEN, 20, 252, 340, 22),
    (STARTUP, 20, 280, 340, 22),
    (204, 20, 311, 236, 34),
    (IDCANCEL, 264, 314, 96, 28),
];

pub struct SettingsWindow {
    pub hwnd: HWND,
    characters: Vec<(String, String)>,
}

impl SettingsWindow {
    pub fn open(characters: Vec<(String, String)>, settings: &Settings, startup: bool) -> Result<Self> {
        unsafe {
            let parts = INITCOMMONCONTROLSEX {
                dwSize: mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES | ICC_STANDARD_CLASSES,
            };
            InitCommonControlsEx(&parts);
            let instance = GetModuleHandleW(ptr::null());
            let class_name = wide("ViPetSettings");
            let mut class: WNDCLASSW = mem::zeroed();
            class.lpfnWndProc = Some(settings_proc);
            class.hInstance = instance;
            class.hCursor = LoadCursorW(ptr::null_mut(), IDC_ARROW);
            class.hIcon = LoadIconW(instance, 1 as PCWSTR); // The program's icon; see build.rs.
            class.hbrBackground = (COLOR_BTNFACE + 1) as HBRUSH;
            class.lpszClassName = class_name.as_ptr();
            RegisterClassW(&class); // Fails harmlessly when the window was opened before.

            let layout = read_layout(cursor())?;
            let dpi = (layout.scale * 96.0).round() as u32;
            let (width, height) = outer_size(dpi, characters.len() > 1);
            let x = ((layout.area.left + layout.area.right) as i32 - width) / 2;
            let y = ((layout.area.top + layout.area.ground) as i32 - height) / 2;
            let hwnd = CreateWindowExW(
                WS_EX_APPWINDOW,
                class_name.as_ptr(),
                wide("ViPet settings").as_ptr(),
                STYLE,
                x, y, width, height,
                ptr::null_mut(), ptr::null_mut(), instance, ptr::null(),
            );
            if hwnd.is_null() {
                return Err(last_error("CreateWindow"));
            }

            let add = |id: i32, class: PCWSTR, text: &str, style: i32| {
                CreateWindowExW(
                    0,
                    class,
                    wide(text).as_ptr(),
                    WS_CHILD | WS_VISIBLE | style as u32,
                    0, 0, 0, 0,
                    hwnd, id as HMENU, instance, ptr::null(),
                )
            };
            let tab = WS_TABSTOP as i32;
            let list = CBS_DROPDOWNLIST | WS_VSCROLL as i32 | tab;
            let check = BS_AUTOCHECKBOX | tab;
            // Each label comes right before its control, so that screen readers connect them.
            if characters.len() > 1 {
                add(201, WC_STATICW, "Character", 0);
                let character = add(CHARACTER, WC_COMBOBOXW, "", list);
                for (_, name) in &characters {
                    SendMessageW(character, CB_ADDSTRING, 0, wide(name).as_ptr() as LPARAM);
                }
            }
            add(205, WC_STATICW, "Size", 0);
            let size = add(SIZE, TRACKBAR_CLASSW, "Size", tab);
            add(SIZE_TEXT, WC_STATICW, "", SS_RIGHT);
            add(202, WC_STATICW, "Clingy", 0);
            let clingy = add(CLINGY, WC_COMBOBOXW, "", list);
            add(CLINGY_TEXT, WC_STATICW, "", 0);
            add(203, WC_STATICW, "Volume", 0);
            let volume = add(VOLUME, TRACKBAR_CLASSW, "Volume", tab);
            add(MUTE, WC_BUTTONW, "&Mute sound", check);
            add(FULLSCREEN, WC_BUTTONW, "&Hide during fullscreen games and videos", check);
            add(STARTUP, WC_BUTTONW, "&Start ViPet with Windows", check);
            add(204, WC_STATICW, "Right-click your pet to pause it, mute it, or quit ViPet.", 0);
            add(IDCANCEL, WC_BUTTONW, "Close", BS_PUSHBUTTON | tab);

            for level in Clingy::ALL {
                SendMessageW(clingy, CB_ADDSTRING, 0, wide(level.label()).as_ptr() as LPARAM);
            }
            let (low, high) = (SMALLEST / SIZE_STEP, LARGEST / SIZE_STEP);
            SendMessageW(size, TBM_SETRANGE, 0, (high as isize) << 16 | low as isize);
            SendMessageW(size, TBM_SETPAGESIZE, 0, 2);
            SendMessageW(volume, TBM_SETRANGE, 0, 100 << 16);
            SendMessageW(volume, TBM_SETPAGESIZE, 0, 10);
            let window = Self { hwnd, characters };
            window.show_values(settings, startup);
            arrange(hwnd, dpi);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            Ok(window)
        }
    }

    pub fn is_open(&self) -> bool {
        unsafe { IsWindow(self.hwnd) != 0 }
    }

    pub fn bring_to_front(&self) {
        unsafe { SetForegroundWindow(self.hwnd) };
    }

    fn send(&self, id: i32, message: u32, wparam: usize, lparam: isize) -> isize {
        unsafe { SendMessageW(GetDlgItem(self.hwnd, id), message, wparam, lparam) }
    }

    pub fn show_values(&self, settings: &Settings, startup: bool) {
        // An unknown character leaves the list empty.
        let character = self.characters.iter().position(|(id, _)| *id == settings.character);
        self.send(CHARACTER, CB_SETCURSEL, character.unwrap_or(usize::MAX), 0);
        self.send(CLINGY, CB_SETCURSEL, settings.clingy as usize, 0);
        self.send(SIZE, TBM_SETPOS, 1, (settings.size / SIZE_STEP) as isize);
        self.send(VOLUME, TBM_SETPOS, 1, settings.volume as isize);
        for (id, on) in [(MUTE, settings.muted), (FULLSCREEN, settings.hide_in_fullscreen), (STARTUP, startup)] {
            self.send(id, BM_SETCHECK, on as usize, 0);
        }
        self.describe(settings);
    }

    /// Updates the texts that explain the values.
    pub fn describe(&self, settings: &Settings) {
        unsafe {
            SetDlgItemTextW(self.hwnd, CLINGY_TEXT, wide(settings.clingy.description()).as_ptr());
            SetDlgItemTextW(self.hwnd, SIZE_TEXT, wide(&format!("{}%", settings.size)).as_ptr());
        }
    }

    /// What the controls say now: the settings, and whether to start with Windows.
    pub fn values(&self, old: &Settings) -> (Settings, bool) {
        let checked = |id| self.send(id, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
        // Without the row this answers 0: the only character.
        let character = self.characters.get(self.send(CHARACTER, CB_GETCURSEL, 0, 0) as usize);
        let clingy = Clingy::ALL.get(self.send(CLINGY, CB_GETCURSEL, 0, 0) as usize);
        let settings = Settings {
            character: character.map_or_else(|| old.character.clone(), |(id, _)| id.clone()),
            size: fit_size(self.send(SIZE, TBM_GETPOS, 0, 0) as i64 * SIZE_STEP as i64),
            clingy: clingy.copied().unwrap_or(old.clingy),
            volume: self.send(VOLUME, TBM_GETPOS, 0, 0).clamp(0, 100) as u8,
            muted: checked(MUTE),
            hide_in_fullscreen: checked(FULLSCREEN),
        };
        (settings, checked(STARTUP))
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        if self.is_open() {
            unsafe { DestroyWindow(self.hwnd) };
        }
    }
}

fn outer_size(dpi: u32, has_character_row: bool) -> (i32, i32) {
    let height = if has_character_row { HEIGHT } else { HEIGHT - CHARACTER_ROW };
    let px = |v: i32| v * dpi as i32 / 96;
    let mut r = RECT { left: 0, top: 0, right: px(WIDTH), bottom: px(height) };
    unsafe { AdjustWindowRectExForDpi(&mut r, STYLE, 0, WS_EX_APPWINDOW, dpi) };
    (r.right - r.left, r.bottom - r.top)
}

/// Places the controls and sets their font for this display scaling.
unsafe fn arrange(hwnd: HWND, dpi: u32) {
    unsafe {
        let mut metrics: NONCLIENTMETRICSW = mem::zeroed();
        metrics.cbSize = mem::size_of::<NONCLIENTMETRICSW>() as u32;
        SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, metrics.cbSize, (&raw mut metrics).cast(), 0, dpi);
        let font = CreateFontIndirectW(&metrics.lfMessageFont);
        let old = SendDlgItemMessageW(hwnd, IDCANCEL, WM_GETFONT, 0, 0) as HGDIOBJ;
        let px = |v: i32| v * dpi as i32 / 96;
        let up = if GetDlgItem(hwnd, CHARACTER).is_null() { CHARACTER_ROW } else { 0 };
        for (id, x, y, w, h) in PLACES {
            let control = GetDlgItem(hwnd, id);
            SendMessageW(control, WM_SETFONT, font as WPARAM, 1);
            SetWindowPos(control, ptr::null_mut(), px(x), px(y - up), px(w), px(h), SWP_NOZORDER | SWP_NOACTIVATE);
        }
        if !old.is_null() {
            DeleteObject(old);
        }
    }
}

unsafe extern "system" fn settings_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_COMMAND => {
                let (id, code) = ((wparam & 0xFFFF) as i32, (wparam >> 16) as u32);
                match id {
                    IDCANCEL => {
                        DestroyWindow(hwnd);
                    }
                    CHARACTER | CLINGY if code == CBN_SELCHANGE => notify(SETTINGS_CHANGED | SETTINGS_DONE),
                    MUTE | FULLSCREEN | STARTUP if code == BN_CLICKED => notify(SETTINGS_CHANGED | SETTINGS_DONE),
                    _ => {}
                }
                0
            }
            WM_HSCROLL => {
                // The mouse wheel only sends the first of these.
                let done = matches!((wparam & 0xFFFF) as u32, TB_THUMBPOSITION | TB_ENDTRACK);
                notify(if done { SETTINGS_CHANGED | SETTINGS_DONE } else { SETTINGS_CHANGED });
                0
            }
            WM_DPICHANGED => {
                let r = &*(lparam as *const RECT);
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                SetWindowPos(hwnd, ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, flags);
                arrange(hwnd, (wparam & 0xFFFF) as u32);
                0
            }
            WM_DESTROY => {
                let font = SendDlgItemMessageW(hwnd, IDCANCEL, WM_GETFONT, 0, 0) as HGDIOBJ;
                DeleteObject(font);
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}
