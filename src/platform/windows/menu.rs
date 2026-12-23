//! The menu that opens with a right-click on the pet.

use super::desktop::cursor;
use super::wide;
use std::ptr;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Choice {
    Settings = 1,
    Pause,
    Mute,
    Quit,
}

/// Shows the menu at the pointer and waits for a choice.
pub fn show(hwnd: HWND, paused: bool, muted: bool) -> Option<Choice> {
    unsafe {
        let menu = CreatePopupMenu();
        let add = |choice: Choice, text: &str, checked: bool| {
            let flags = MF_STRING | if checked { MF_CHECKED } else { 0 };
            AppendMenuW(menu, flags, choice as usize, wide(text).as_ptr());
        };
        add(Choice::Settings, "Settings...", false);
        add(Choice::Pause, "Pause", paused);
        add(Choice::Mute, "Mute sound", muted);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        add(Choice::Quit, "Quit ViPet", false);
        let at = cursor();
        // Without this, the menu would stay open when the user clicks elsewhere.
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, at.x, at.y, 0, hwnd, ptr::null());
        DestroyMenu(menu);
        [Choice::Settings, Choice::Pause, Choice::Mute, Choice::Quit].into_iter().find(|&c| c as i32 == id)
    }
}
