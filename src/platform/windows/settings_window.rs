//! The settings window. Its controls are standard Windows controls, so that the keyboard and screen
//! readers work, but they are painted here. Every change applies at once.

use super::canvas::Canvas;
use super::desktop::{cursor, read_layout};
use super::{SETTINGS_CHANGED, SETTINGS_DONE, last_error, notify, paint, spoken, wide};
use crate::character::{Character, Image, Result};
use crate::settings::{Clingy, LARGEST, SIZE_STEP, SMALLEST, Settings, fit_size, size_label};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::{mem, ptr};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::PCWSTR;

/// Missing from windows-sys.
const TBM_GETPOS: u32 = WM_USER;
const SS_RIGHT: i32 = 2;
const SS_NOPREFIX: i32 = 0x80;

const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_POPUP | WS_CLIPCHILDREN;
const WIDTH: i32 = 420;
const HEIGHT: i32 = 632;
/// Height of the first row, which is left out when there is only one character.
const CHARACTER_ROW: i32 = 40;
const LOW_CHARACTER_ROW: i32 = 38;
/// The blue part at the top, with the bird standing on its lower edge.
const HEADER: i32 = 128;

const CHARACTER: i32 = 101;
const CLINGY_TEXT: i32 = 103;
const VOLUME: i32 = 104;
const MUTE: i32 = 105;
const FULLSCREEN: i32 = 106;
const STARTUP: i32 = 107;
/// Its positions are steps of `SIZE_STEP` percent.
const SIZE: i32 = 108;
const SIZE_TEXT: i32 = 109;
const VOLUME_TEXT: i32 = 110;
const CLAUDE: i32 = 111;
const CLAUDE_TEXT: i32 = 112;
/// The first of three, in the order of `Clingy::ALL`.
const CLINGY: i32 = 120;
const CLINGY_LAST: i32 = CLINGY + 2;
const TITLE: i32 = 210;
const HINT: i32 = 204;
const HINT_TEXT: &str = "Right-click your bird to pause it, mute it or quit.";

/// Id, left, top, width and height of each control at 100% scaling, and its top in the low layout.
const PLACES: [(i32, i32, i32, i32, i32, i32); 21] = [
    (TITLE, 24, 32, 220, 36, 0),
    (HINT, 24, 70, 220, 40, 301),
    (201, 24, 152, 90, 20, 16),
    (CHARACTER, 120, 148, 276, 240, 12), // The height includes the open list.
    (205, 24, 193, 90, 20, 55),
    (SIZE, 114, 188, 222, 30, 50),
    (SIZE_TEXT, 336, 193, 60, 20, 55),
    (202, 24, 252, 90, 20, 96),
    (CLINGY, 124, 248, 88, 28, 92),
    (CLINGY + 1, 214, 248, 88, 28, 92),
    (CLINGY_LAST, 304, 248, 88, 28, 92),
    (CLINGY_TEXT, 120, 288, 276, 54, 130),
    (203, 24, 355, 90, 20, 177),
    (VOLUME, 114, 350, 222, 30, 172),
    (VOLUME_TEXT, 336, 355, 60, 20, 177),
    (MUTE, 20, 402, 380, 34, 211),
    (FULLSCREEN, 20, 436, 380, 34, 239),
    (STARTUP, 20, 470, 380, 34, 267),
    (CLAUDE, 20, 504, 380, 34, 211), // Beside the first one in the low layout.
    (CLAUDE_TEXT, 24, 538, 372, 20, 0),
    (IDCANCEL, 292, 578, 104, 34, 303),
];
/// For a low screen, or large display scaling: no header, and the hint is beside the button.
const LOW_HEIGHT: i32 = 349;
const LOW_SWITCH: i32 = 28;

/// Which of the rows there are, and how much room they get.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Rows {
    character: bool,
    low: bool,
}

impl Rows {
    /// How much higher everything below the first row goes when that row is left out.
    fn less(self) -> i32 {
        if self.character { 0 } else if self.low { LOW_CHARACTER_ROW } else { CHARACTER_ROW }
    }

    fn height(self) -> i32 {
        if self.low { LOW_HEIGHT - self.less() } else { HEIGHT - self.less() }
    }

    fn header(self) -> i32 {
        if self.low { 0 } else { HEADER }
    }

    /// Left, top, width and height of a control at 100% scaling.
    fn place(self, id: i32) -> (i32, i32, i32, i32) {
        let (_, x, y, w, h, low) = *PLACES.iter().find(|p| p.0 == id).expect("every control has a place");
        let top = if self.low { low } else { y } - self.less();
        match id {
            TITLE | CLAUDE_TEXT if self.low => (x, 0, 0, 0),
            TITLE | HINT if !self.low => (x, y, w, h),
            HINT => (x, top, 256, 38),
            CLINGY_TEXT if self.low => (24, top, 372, 38),
            MUTE if self.low => (x, top, 140, LOW_SWITCH),
            CLAUDE if self.low => (164, top, 236, LOW_SWITCH),
            FULLSCREEN | STARTUP if self.low => (x, top, w, LOW_SWITCH),
            _ => (x, top, w, h),
        }
    }
}

/// Left, top, width and height of what is painted between them, and its top in the low layout.
const CLINGY_GROOVE: (i32, i32, i32, i32, i32) = (120, 244, 276, 36, 88);
const LINE: (i32, i32, i32, i32, i32) = (24, 392, 372, 1, 206);
/// The low layout has no room for these.
const SIZE_MARKS: (i32, i32, i32, i32, i32) = (120, 218, 210, 18, 0);

/// Colors named by what they are for. As Windows wants them: 0x00BBGGRR.
#[derive(Clone, Copy)]
struct Colors {
    sky: COLORREF,
    panel: COLORREF,
    ink: COLORREF,
    soft_ink: COLORREF,
    /// What is chosen, turned on, or can be moved, and the text on it.
    accent: COLORREF,
    on_accent: COLORREF,
    filled: COLORREF,
    /// The part of a slider that is not filled.
    track: COLORREF,
    off: COLORREF,
    groove: COLORREF,
    line: COLORREF,
}

impl Colors {
    /// From the feathers of the masked lovebird and the banner.
    const OWN: Self = Self {
        sky: 0xF5E9CD,
        panel: 0xFFFFFF,
        ink: 0x342B2F,
        soft_ink: 0x70665B,
        accent: 0x70511C,
        on_accent: 0xFFFFFF,
        filled: 0xAB781F,
        track: 0xC8BCA9,
        off: 0x857A6B,
        groove: 0xF8F3EA,
        line: 0xEAE2D5,
    };

    /// The user's own colors in high contrast.
    fn now() -> Self {
        unsafe {
            let mut contrast: HIGHCONTRASTW = mem::zeroed();
            contrast.cbSize = mem::size_of::<HIGHCONTRASTW>() as u32;
            SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.cbSize, (&raw mut contrast).cast(), 0);
            if contrast.dwFlags & HCF_HIGHCONTRASTON == 0 {
                return Self::OWN;
            }
            let (back, ink) = (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT));
            let accent = GetSysColor(COLOR_HIGHLIGHT);
            Self {
                sky: back,
                panel: back,
                ink,
                soft_ink: ink,
                accent,
                on_accent: GetSysColor(COLOR_HIGHLIGHTTEXT),
                filled: accent,
                track: ink,
                off: ink,
                groove: back,
                line: ink,
            }
        }
    }
}

/// Everything that depends on the display scaling and the colors of Windows.
struct Look {
    dpi: u32,
    rows: Rows,
    colors: Colors,
    sky: HBRUSH,
    panel: HBRUSH,
    title: HFONT,
    bold: HFONT,
    text: HFONT,
    small: HFONT,
}

impl Look {
    fn new(dpi: u32, rows: Rows) -> Self {
        unsafe {
            let mut metrics: NONCLIENTMETRICSW = mem::zeroed();
            metrics.cbSize = mem::size_of::<NONCLIENTMETRICSW>() as u32;
            SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, metrics.cbSize, (&raw mut metrics).cast(), 0, dpi);
            // The font of Windows, which is 12 pixels high at 100%.
            let font = |pixels: i32, weight: u32| {
                let mut font = metrics.lfMessageFont;
                font.lfHeight = font.lfHeight * pixels / 12;
                font.lfWeight = weight as i32;
                CreateFontIndirectW(&font)
            };
            let colors = Colors::now();
            Self {
                dpi,
                rows,
                colors,
                sky: CreateSolidBrush(colors.sky),
                panel: CreateSolidBrush(colors.panel),
                title: font(26, FW_SEMIBOLD),
                bold: font(14, FW_SEMIBOLD),
                text: font(14, FW_NORMAL),
                small: font(12, FW_NORMAL),
            }
        }
    }

    fn px(&self, v: i32) -> i32 {
        v * self.dpi as i32 / 96
    }

    fn area(&self, (x, y, w, h, low): (i32, i32, i32, i32, i32)) -> RECT {
        let px = |v| self.px(v);
        let top = if self.rows.low { low } else { y } - self.rows.less();
        RECT { left: px(x), top: px(top), right: px(x + w), bottom: px(top + h).max(px(top) + 1) }
    }

    fn font_of(&self, id: i32) -> HFONT {
        match id {
            TITLE => self.title,
            201..=203 | 205 | CLINGY..=CLINGY_LAST | IDCANCEL => self.bold,
            _ => self.text,
        }
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        for object in [self.sky, self.panel, self.title, self.bold, self.text, self.small] {
            unsafe { DeleteObject(object) };
        }
    }
}

/// The first picture of the bird, and how far down its feet are.
struct Portrait {
    image: Image,
    feet: i32,
    /// Of the monitor that the bird is on. The window may be on another one.
    display_scale: f32,
}

thread_local! {
    /// The window while it is open, or null.
    static OPEN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static LOOK: RefCell<Option<Rc<Look>>> = const { RefCell::new(None) };
    static PORTRAIT: RefCell<Option<Portrait>> = const { RefCell::new(None) };
}

fn look() -> Option<Rc<Look>> {
    LOOK.with_borrow(Clone::clone)
}

/// Shows the bird that is on the desktop now, as large as it is there, if the window is open.
pub fn show_bird(character: &Character) {
    let hwnd = OPEN.get();
    if hwnd.is_null() {
        return;
    }
    let first = &character.animation("idle").frames[0];
    let image = Image { width: first.width, height: first.height, bgra: first.bgra.clone() };
    PORTRAIT.set(Some(Portrait { image, feet: character.baseline, display_scale: character.display_scale }));
    if let Some(look) = look() {
        let header = RECT { left: 0, top: 0, right: look.px(WIDTH), bottom: look.px(look.rows.header()) };
        unsafe { InvalidateRect(hwnd, &header, 0) };
    }
}

pub struct SettingsWindow {
    pub hwnd: HWND,
    characters: Vec<(String, String)>,
}

impl SettingsWindow {
    pub fn open(
        characters: Vec<(String, String)>,
        settings: &Settings,
        startup: bool,
        bird: &Character,
    ) -> Result<Self> {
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
            class.lpszClassName = class_name.as_ptr();
            RegisterClassW(&class); // Fails harmlessly when the window was opened before.

            let layout = read_layout(cursor())?;
            let dpi = (layout.scale * 96.0).round() as u32;
            let room = (layout.area.ground - layout.area.top) as i32;
            let rows = fitting_rows(dpi, characters.len() > 1, room);
            let (width, height) = outer_size(dpi, rows);
            let x = ((layout.area.left + layout.area.right) as i32 - width) / 2;
            let y = ((layout.area.top + layout.area.ground) as i32 - height) / 2;
            let y = y.max(layout.area.top as i32); // The title bar must stay on the screen.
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
            let slide = (TBS_NOTICKS | TBS_FIXEDLENGTH) as i32;
            // The arrow keys move between the choices of a group. The next one starts after it.
            let group = WS_GROUP as i32;
            add(TITLE, WC_STATICW, "ViPet", 0);
            add(HINT, WC_STATICW, HINT_TEXT, 0);
            // Each label comes right before its control, so that screen readers connect them.
            if characters.len() > 1 {
                add(201, WC_STATICW, "Character", 0);
                let character = add(CHARACTER, WC_COMBOBOXW, "", list);
                for (_, name) in &characters {
                    SendMessageW(character, CB_ADDSTRING, 0, wide(name).as_ptr() as LPARAM);
                }
            }
            add(205, WC_STATICW, "Size", 0);
            let size = add(SIZE, TRACKBAR_CLASSW, "Size", tab | slide);
            add(SIZE_TEXT, WC_STATICW, "", SS_RIGHT);
            add(202, WC_STATICW, "Clingy", 0);
            for (level, id) in Clingy::ALL.into_iter().zip(CLINGY..) {
                // Only screen readers get the whole name; on the screen, "Clingy" is beside the choices.
                let style = BS_AUTORADIOBUTTON | if id == CLINGY { group | tab } else { 0 };
                add(id, WC_BUTTONW, &format!("Clingy: {}", level.label()), style);
            }
            add(CLINGY_TEXT, WC_STATICW, "", group | SS_NOPREFIX);
            add(203, WC_STATICW, "Volume", 0);
            let volume = add(VOLUME, TRACKBAR_CLASSW, "Volume", tab | slide);
            add(VOLUME_TEXT, WC_STATICW, "", SS_RIGHT);
            add(MUTE, WC_BUTTONW, "&Mute sound", check);
            add(FULLSCREEN, WC_BUTTONW, "&Hide during fullscreen games and videos", check);
            add(STARTUP, WC_BUTTONW, "&Start ViPet with Windows", check);
            add(CLAUDE, WC_BUTTONW, "&Tell me when Claude is done", check);
            add(CLAUDE_TEXT, WC_STATICW, "", SS_NOPREFIX);
            add(IDCANCEL, WC_BUTTONW, "Close", BS_PUSHBUTTON | tab);

            let (low, high) = (SMALLEST / SIZE_STEP, LARGEST / SIZE_STEP);
            SendMessageW(size, TBM_SETRANGE, 0, (high as isize) << 16 | low as isize);
            SendMessageW(size, TBM_SETPAGESIZE, 0, 2);
            SendMessageW(volume, TBM_SETRANGE, 0, 100 << 16);
            SendMessageW(volume, TBM_SETPAGESIZE, 0, 10);
            let window = Self { hwnd, characters };
            OPEN.set(hwnd);
            show_bird(bird);
            arrange(hwnd, dpi, rows);
            window.show_values(settings, startup);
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
        for (level, id) in Clingy::ALL.into_iter().zip(CLINGY..) {
            self.send(id, BM_SETCHECK, (level == settings.clingy) as usize, 0);
        }
        self.send(SIZE, TBM_SETPOS, 1, (settings.size / SIZE_STEP) as isize);
        self.send(VOLUME, TBM_SETPOS, 1, settings.volume as isize);
        let switches = [
            (MUTE, settings.muted),
            (FULLSCREEN, settings.hide_in_fullscreen),
            (STARTUP, startup),
            (CLAUDE, settings.watch_claude),
        ];
        for (id, on) in switches {
            self.send(id, BM_SETCHECK, on as usize, 0);
        }
        self.describe(settings);
        // Windows repaints only the old and the new place of the knob, not what is filled between them.
        for id in [SIZE, VOLUME] {
            let control = unsafe { GetDlgItem(self.hwnd, id) };
            // Without a control (the window just closed), this would repaint every window on the screen.
            if !control.is_null() {
                unsafe { InvalidateRect(control, ptr::null(), 0) };
            }
        }
    }

    /// Updates the texts that explain the values.
    pub fn describe(&self, settings: &Settings) {
        unsafe {
            SetDlgItemTextW(self.hwnd, CLINGY_TEXT, wide(settings.clingy.description()).as_ptr());
            SetDlgItemTextW(self.hwnd, SIZE_TEXT, wide(size_label(settings.size)).as_ptr());
            SetDlgItemTextW(self.hwnd, VOLUME_TEXT, wide(&format!("{}%", settings.volume)).as_ptr());
            spoken::set_value(GetDlgItem(self.hwnd, SIZE), size_label(settings.size));
        }
    }

    /// Says what the bird watches, or with `None` what it would do. The low layout has room for it
    /// only instead of the hint.
    pub fn describe_claude(&self, watched: Option<&str>) {
        let is_low = look().is_some_and(|look| look.rows.low);
        let hint = watched.filter(|_| is_low).unwrap_or(HINT_TEXT);
        for (id, text) in [(CLAUDE_TEXT, watched.unwrap_or(super::claude::PROMISE)), (HINT, hint)] {
            let mut old = [0u16; 120];
            let length = unsafe { GetDlgItemTextW(self.hwnd, id, old.as_mut_ptr(), old.len() as i32) } as usize;
            if String::from_utf16_lossy(&old[..length]) != text {
                unsafe { SetDlgItemTextW(self.hwnd, id, wide(text).as_ptr()) };
            }
        }
    }

    /// What the controls say now: the settings, and whether to start with Windows.
    pub fn values(&self, old: &Settings) -> (Settings, bool) {
        let checked = |id| self.send(id, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
        // Without the row this answers 0: the only character.
        let character = self.characters.get(self.send(CHARACTER, CB_GETCURSEL, 0, 0) as usize);
        let clingy = Clingy::ALL.into_iter().zip(CLINGY..).find(|&(_, id)| checked(id));
        let settings = Settings {
            character: character.map_or_else(|| old.character.clone(), |(id, _)| id.clone()),
            size: fit_size(self.send(SIZE, TBM_GETPOS, 0, 0) as i64 * SIZE_STEP as i64),
            clingy: clingy.map_or(old.clingy, |(level, _)| level),
            volume: self.send(VOLUME, TBM_GETPOS, 0, 0).clamp(0, 100) as u8,
            muted: checked(MUTE),
            hide_in_fullscreen: checked(FULLSCREEN),
            watch_claude: checked(CLAUDE),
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

/// The low rows if the window would not fit in a height of `room` pixels.
fn fitting_rows(dpi: u32, character: bool, room: i32) -> Rows {
    let rows = Rows { character, low: false };
    Rows { low: outer_size(dpi, rows).1 > room, ..rows }
}

fn outer_size(dpi: u32, rows: Rows) -> (i32, i32) {
    let px = |v: i32| v * dpi as i32 / 96;
    let mut r = RECT { left: 0, top: 0, right: px(WIDTH), bottom: px(rows.height()) };
    unsafe { AdjustWindowRectExForDpi(&mut r, STYLE, 0, WS_EX_APPWINDOW, dpi) };
    (r.right - r.left, r.bottom - r.top)
}

/// Places the controls and sets their fonts and colors for this display scaling.
unsafe fn arrange(hwnd: HWND, dpi: u32, rows: Rows) {
    unsafe {
        let look = Rc::new(Look::new(dpi, rows));
        // Deleted at the end, when no control uses its fonts any more.
        let _old = LOOK.replace(Some(look.clone()));
        let px = |v: i32| look.px(v);
        for (id, ..) in PLACES {
            let control = GetDlgItem(hwnd, id);
            let (x, y, w, h) = rows.place(id);
            SendMessageW(control, WM_SETFONT, look.font_of(id) as WPARAM, 0);
            if id == SIZE || id == VOLUME {
                SendMessageW(control, TBM_SETTHUMBLENGTH, px(KNOB) as usize, 0);
            }
            SetWindowPos(control, ptr::null_mut(), px(x), px(y), px(w), px(h), SWP_NOZORDER | SWP_NOACTIVATE);
        }
        RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}

/// How large the round knob of a slider is.
const KNOB: i32 = 20;

fn center(text: &str, canvas: &Canvas, r: RECT, font: HFONT, color: COLORREF) {
    paint::text(canvas, text, r, font, color, DT_CENTER | DT_NOPREFIX);
}

/// Paints what is behind and between the controls.
fn paint_window(hwnd: HWND, dc: HDC, look: &Look) -> Result<()> {
    let c = &look.colors;
    let copy = |canvas: &Canvas, r: &RECT| unsafe {
        BitBlt(dc, r.left, r.top, canvas.width, canvas.height, canvas.dc, 0, 0, SRCCOPY);
    };
    let whole = |r: &RECT| RECT { left: 0, top: 0, right: r.right - r.left, bottom: r.bottom - r.top };

    let mut all: RECT = unsafe { mem::zeroed() };
    unsafe { GetClientRect(hwnd, &mut all) };
    let header = RECT { bottom: look.px(look.rows.header()), ..all };
    unsafe { FillRect(dc, &RECT { top: header.bottom, ..all }, look.panel) };
    if !look.rows.low {
        let mut canvas = Canvas::new(header.right, header.bottom)?;
        paint::fill(&mut canvas, header, 0.0, c.sky);
        PORTRAIT.with_borrow(|portrait| {
            if let Some(Portrait { image, feet, display_scale }) = portrait {
                let zoom = look.dpi as f32 / 96.0 / display_scale;
                let left = header.right - look.px(88) - (image.width as f32 * zoom) as i32 / 2;
                let top = header.bottom - (*feet as f32 * zoom).round() as i32;
                paint::picture(&mut canvas, image, zoom, (left, top), look.px(244));
            }
        });
        copy(&canvas, &header);

        let place = look.area(SIZE_MARKS);
        let mut canvas = Canvas::new(place.right - place.left, place.bottom - place.top)?;
        paint::fill(&mut canvas, whole(&place), 0.0, c.panel);
        for (percent, side) in [(SMALLEST, DT_LEFT), ((SMALLEST + LARGEST) / 2, DT_CENTER), (LARGEST, DT_RIGHT)] {
            paint::text(&canvas, size_label(percent), whole(&place), look.small, c.soft_ink, side);
        }
        copy(&canvas, &place);
    }

    let place = look.area(CLINGY_GROOVE);
    let mut canvas = Canvas::new(place.right - place.left, place.bottom - place.top)?;
    paint::fill(&mut canvas, whole(&place), 0.0, c.panel);
    paint::fill(&mut canvas, whole(&place), look.px(8) as f32, c.groove);
    copy(&canvas, &place);

    let line = look.area(LINE);
    unsafe {
        let brush = CreateSolidBrush(c.line);
        FillRect(dc, &line, brush);
        DeleteObject(brush);
    }
    Ok(())
}

/// Paints one control. The canvas covers all of it, so that nothing flickers.
fn paint_control(draw: &NMCUSTOMDRAW, look: &Look) -> Result<()> {
    let control = draw.hdr.hwndFrom;
    let id = draw.hdr.idFrom as i32;
    let c = &look.colors;
    let px = |v: i32| look.px(v);
    let send = |message: u32| unsafe { SendMessageW(control, message, 0, 0) };
    let cues = send(WM_QUERYUISTATE) as u32;
    let has_focus = unsafe { GetFocus() } == control;
    let shows_focus = has_focus && cues & UISF_HIDEFOCUS == 0;
    let prefix = if cues & UISF_HIDEACCEL == 0 { 0 } else { DT_HIDEPREFIX };
    let hot = draw.uItemState & (CDIS_HOT | CDIS_SELECTED) != 0;
    let on = || send(BM_GETCHECK) == BST_CHECKED as isize;

    let mut all: RECT = unsafe { mem::zeroed() };
    unsafe { GetClientRect(control, &mut all) };
    let mut canvas = Canvas::new(all.right.max(1), all.bottom.max(1))?;
    let inside = |r: RECT, by: i32| RECT { left: r.left + by, top: r.top + by, right: r.right - by, bottom: r.bottom - by };
    let radius = px(6) as f32;
    let ring = px(2).max(1);

    match id {
        SIZE | VOLUME => {
            paint::fill(&mut canvas, all, 0.0, c.panel);
            let mut knob: RECT = unsafe { mem::zeroed() };
            unsafe { SendMessageW(control, TBM_GETTHUMBRECT, 0, &raw mut knob as LPARAM) };
            let (x, y) = ((knob.left + knob.right) / 2, all.bottom / 2);
            let half = px(KNOB) / 2;
            let track = RECT { left: px(6), top: y - px(3), right: all.right - px(6), bottom: y + px(3) };
            paint::fill(&mut canvas, track, px(3) as f32, c.track);
            paint::fill(&mut canvas, RECT { right: x, ..track }, px(3) as f32, c.filled);
            let circle = |r: i32| RECT { left: x - r, top: y - r, right: x + r, bottom: y + r };
            if shows_focus {
                paint::fill(&mut canvas, circle(half + 2 * ring), 1000.0, c.ink);
            }
            paint::fill(&mut canvas, circle(half + if shows_focus { ring } else { 0 }), 1000.0, c.panel);
            let color = if hot { c.filled } else { c.accent };
            paint::fill(&mut canvas, circle(half - ring), 1000.0, color);
        }
        CLINGY..=CLINGY_LAST => {
            let chosen = on();
            paint::fill(&mut canvas, all, 0.0, c.groove);
            if shows_focus {
                paint::fill(&mut canvas, all, radius + ring as f32, c.ink);
                paint::fill(&mut canvas, inside(all, ring), radius, c.groove);
            }
            let button = if shows_focus { inside(all, 2 * ring) } else { all };
            if chosen {
                paint::fill(&mut canvas, button, radius, c.accent);
            } else if hot {
                paint::fill(&mut canvas, button, radius, c.line);
            }
            // In high contrast, the line that shows the pointer is as light or dark as the text.
            let color = if chosen { c.on_accent } else if hot && c.line == c.ink { c.panel } else { c.ink };
            center(Clingy::ALL[(id - CLINGY) as usize].label(), &canvas, all, look.bold, color);
        }
        MUTE | FULLSCREEN | STARTUP | CLAUDE => {
            paint::fill(&mut canvas, all, 0.0, c.panel);
            if shows_focus {
                paint::fill(&mut canvas, all, radius, c.ink);
                paint::fill(&mut canvas, inside(all, ring), radius - ring as f32, c.panel);
            }
            let (right, top) = (all.right - px(4), (all.bottom - px(22)) / 2);
            let switch = RECT { left: right - px(40), top, right, bottom: top + px(22) };
            let on = on();
            let (back, knob) = if on { (c.accent, c.on_accent) } else { (c.off, c.panel) };
            paint::fill(&mut canvas, switch, 1000.0, back);
            let left = if on { right - px(18) } else { switch.left + px(4) };
            let knob_place = RECT { left, top: top + px(4), right: left + px(14), bottom: top + px(18) };
            paint::fill(&mut canvas, knob_place, 1000.0, knob);
            let mut name = [0u16; 80];
            let length = unsafe { GetWindowTextW(control, name.as_mut_ptr(), name.len() as i32) }.max(0) as usize;
            let place = RECT { left: px(4), right: switch.left - px(8), ..all };
            let name = String::from_utf16_lossy(&name[..length]);
            paint::text(&canvas, &name, place, look.text, c.ink, DT_LEFT | prefix);
        }
        _ => {
            paint::fill(&mut canvas, all, 0.0, c.panel);
            if shows_focus {
                paint::fill(&mut canvas, all, radius + 2.0 * ring as f32, c.ink);
                paint::fill(&mut canvas, inside(all, ring), radius + ring as f32, c.panel);
            }
            let button = if shows_focus { inside(all, 2 * ring) } else { all };
            paint::fill(&mut canvas, button, radius, if hot { c.filled } else { c.accent });
            center("Close", &canvas, all, look.bold, c.on_accent);
        }
    }
    unsafe { BitBlt(draw.hdc, 0, 0, canvas.width, canvas.height, canvas.dc, 0, 0, SRCCOPY) };
    Ok(())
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
                    CHARACTER if code == CBN_SELCHANGE => notify(SETTINGS_CHANGED | SETTINGS_DONE),
                    MUTE | FULLSCREEN | STARTUP | CLAUDE | CLINGY..=CLINGY_LAST if code == BN_CLICKED => notify(SETTINGS_CHANGED | SETTINGS_DONE),
                    _ => {}
                }
                0
            }
            WM_NOTIFY if (*(lparam as *const NMHDR)).code == NM_CUSTOMDRAW => {
                let draw = &*(lparam as *const NMCUSTOMDRAW);
                match look() {
                    // If there is no memory for it, Windows paints the control.
                    Some(look) if draw.dwDrawStage == CDDS_PREPAINT && paint_control(draw, &look).is_ok() => {
                        CDRF_SKIPDEFAULT as LRESULT
                    }
                    _ => CDRF_DODEFAULT as LRESULT,
                }
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let Some(look) = look() else {
                    return DefWindowProcW(hwnd, message, wparam, lparam);
                };
                let id = GetDlgCtrlID(lparam as HWND);
                let dc = wparam as HDC;
                SetBkMode(dc, TRANSPARENT as i32);
                SetTextColor(dc, if id == CLINGY_TEXT || id == CLAUDE_TEXT || id == HINT && look.rows.low { look.colors.soft_ink } else { look.colors.ink });
                (if (id == TITLE || id == HINT) && !look.rows.low { look.sky } else { look.panel }) as LRESULT
            }
            WM_ERASEBKGND => 1, // All of it is painted below.
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = mem::zeroed();
                let dc = BeginPaint(hwnd, &mut paint);
                if let Some(look) = look() {
                    let _ = paint_window(hwnd, dc, &look); // Without memory, a part stays empty.
                }
                EndPaint(hwnd, &paint);
                0
            }
            WM_SYSCOLORCHANGE | WM_THEMECHANGED | WM_SETTINGCHANGE => {
                if let Some(look) = look() {
                    arrange(hwnd, look.dpi, look.rows);
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_HSCROLL => {
                InvalidateRect(lparam as HWND, ptr::null(), 0); // See `show_values`.
                // The mouse wheel only sends the first of these.
                let done = matches!((wparam & 0xFFFF) as u32, TB_THUMBPOSITION | TB_ENDTRACK);
                notify(if done { SETTINGS_CHANGED | SETTINGS_DONE } else { SETTINGS_CHANGED });
                0
            }
            WM_DPICHANGED => {
                let r = &*(lparam as *const RECT);
                let dpi = (wparam & 0xFFFF) as u32;
                let middle = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
                let room = read_layout(middle).map_or(i32::MAX, |l| (l.area.ground - l.area.top) as i32);
                let rows = fitting_rows(dpi, !GetDlgItem(hwnd, CHARACTER).is_null(), room);
                let (width, height) = outer_size(dpi, rows);
                SetWindowPos(hwnd, ptr::null_mut(), r.left, r.top, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
                arrange(hwnd, dpi, rows);
                0
            }
            WM_DESTROY => {
                spoken::clear(GetDlgItem(hwnd, SIZE));
                0
            }
            WM_NCDESTROY => {
                OPEN.set(ptr::null_mut());
                PORTRAIT.set(None);
                LOOK.set(None);
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_do_not_overlap_and_fit_on_a_low_screen() {
        for (character, low) in [(false, false), (false, true), (true, false), (true, true)] {
            let rows = Rows { character, low };
            let mut places: Vec<_> = PLACES.iter().map(|p| p.0).filter(|&id| character || (id != 201 && id != CHARACTER))
                .map(|id| (id, rows.place(id))).filter(|(_, p)| p.3 > 0).collect();
            for (id, p) in &mut places {
                if *id == CHARACTER {
                    p.3 = 32; // Closed.
                }
                assert!(p.1 >= 0 && p.1 + p.3 <= rows.height() - 8, "{id} is outside: {rows:?}");
                assert!(p.0 + p.2 <= WIDTH, "{id} is too wide");
                assert!(*id == TITLE || *id == HINT || p.1 >= rows.header(), "{id} is in the header: {rows:?}");
            }
            for (i, (a, p)) in places.iter().enumerate() {
                for (b, q) in &places[i + 1..] {
                    let apart = p.0 + p.2 <= q.0 || q.0 + q.2 <= p.0 || p.1 + p.3 <= q.1 || q.1 + q.3 <= p.1;
                    assert!(apart, "{a} and {b} overlap: {rows:?}");
                }
            }
        }
        // With a taskbar of 48 points: 1920 x 1080 at 200%, and 1366 x 768 at 125%, 150% and 175%.
        for (height, dpi) in [(1080, 192), (768, 120), (768, 144), (768, 168)] {
            for character in [false, true] {
                let room = height - dpi as i32 / 2;
                let rows = fitting_rows(dpi, character, room);
                assert!(outer_size(dpi, rows).1 <= room, "{:?} in {room} at {dpi}", outer_size(dpi, rows));
            }
        }
        assert!(!fitting_rows(96, true, 1040).low);
    }
}
