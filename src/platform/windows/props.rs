//! What the pet leaves behind: feathers and notes. Everything fades away by itself.

use super::canvas::Canvas;
use super::{last_error, wide};
use crate::behavior::NOTE_WIDTH;
use crate::character::{Image, Result};
use crate::scenery::Area;
use std::f32::consts::TAU;
use std::{mem, ptr};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const MAX_PROPS: usize = 40;
const FADE_IN: f32 = 0.15;
const FADE_OUT: f32 = 1.2;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Sinks to this height.
    Feather { ground: f32 },
    Note,
}

struct Prop {
    hwnd: HWND,
    canvas: Canvas,
    kind: Kind,
    /// Top left corner.
    x: f32,
    y: f32,
    age: f32,
    life: f32,
    /// The pet is pulling it, so it does not age.
    held: bool,
    /// What is past the sides of this does not show.
    area: Option<Area>,
    shown: Option<(i32, i32, u8)>,
}

impl Drop for Prop {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.hwnd) };
    }
}

pub struct Props {
    items: Vec<Prop>,
    /// The pet's window; everything else stays behind it.
    pet: HWND,
}

impl Props {
    pub fn new(pet: HWND) -> Result<Self> {
        let class_name = wide("ViPetProp");
        unsafe {
            let mut class: WNDCLASSW = mem::zeroed();
            class.lpfnWndProc = Some(prop_proc);
            class.hInstance = GetModuleHandleW(ptr::null());
            class.hCursor = LoadCursorW(ptr::null_mut(), IDC_HAND);
            class.lpszClassName = class_name.as_ptr();
            if RegisterClassW(&class) == 0 {
                return Err(last_error("RegisterClass"));
            }
        }
        Ok(Self { items: Vec::new(), pet })
    }

    /// `area` is only for a note, which the pet pulls into it.
    fn add(&mut self, canvas: Canvas, kind: Kind, x: f32, y: f32, life: f32, area: Option<Area>) -> Result<()> {
        if self.items.len() >= MAX_PROPS {
            self.items.remove(0);
        }
        // Only a note can be clicked; the mouse ignores the rest.
        let ignores_mouse = if kind == Kind::Note { 0 } else { WS_EX_TRANSPARENT };
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | ignores_mouse,
                wide("ViPetProp").as_ptr(),
                ptr::null(),
                WS_POPUP,
                0, 0, 1, 1,
                ptr::null_mut(), ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(last_error("CreateWindow"));
        }
        let held = area.is_some();
        let age = if held { FADE_IN } else { 0.0 };
        let mut prop = Prop { hwnd, canvas, kind, x, y, age, life, held, area, shown: None };
        prop.show()?;
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        unsafe { SetWindowPos(hwnd, self.pet, 0, 0, 0, 0, flags) };
        self.items.push(prop);
        Ok(())
    }

    pub fn feather(&mut self, image: &Image, x: f32, y: f32, ground: f32) -> Result<()> {
        let canvas = Canvas::from_image(image)?;
        let (w, h) = (image.width as f32, image.height as f32);
        self.add(canvas, Kind::Feather { ground: ground - h }, x - w / 2.0, y - h / 2.0, 11.0, None)
    }

    /// Puts a note on the ground in the pet's beak. `pull` is what `Pet::pulls_note` returned.
    pub fn note(&mut self, text: &str, pull: (f32, bool), area: Area, scale: f32) -> Result<()> {
        let canvas = draw_note(text, scale)?;
        let (x, y) = (note_left(pull, &canvas), area.ground - canvas.height as f32);
        self.add(canvas, Kind::Note, x, y, 14.0, Some(area))
    }

    /// Moves the note that the pet pulls, or leaves it there once the pet lets go.
    pub fn pull_note(&mut self, pull: Option<(f32, bool)>) {
        for prop in self.items.iter_mut().filter(|p| p.held) {
            if let Some(pull) = pull {
                prop.x = note_left(pull, &prop.canvas);
                continue;
            }
            prop.held = false;
            // Nobody can read a note that is not all the way in.
            if prop.area.is_some_and(|area| prop.canvas.past_sides(prop.x.round() as i32, &area) != (0, 0)) {
                prop.life = prop.age + 0.3;
            }
        }
    }

    /// A clicked note starts to fade at once. Returns whether the pet was pulling it.
    pub fn dismiss(&mut self, hwnd: HWND) -> bool {
        let mut pulled = false;
        for prop in self.items.iter_mut().filter(|p| p.hwnd == hwnd) {
            pulled |= mem::take(&mut prop.held);
            prop.life = prop.life.min(prop.age + 0.3);
        }
        pulled
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn update(&mut self, dt: f32, scale: f32) -> Result<()> {
        for prop in self.items.iter_mut().filter(|p| !p.held) {
            prop.age += dt;
            if let Kind::Feather { ground } = prop.kind
                && prop.y < ground
            {
                prop.y = (prop.y + 48.0 * scale * dt).min(ground);
                prop.x += 46.0 * scale * (prop.age * 0.55 * TAU).cos() * dt;
            }
        }
        self.items.retain(|p| p.age < p.life);
        self.items.iter_mut().try_for_each(Prop::show)
    }

    /// Seconds until something here changes, or infinity.
    pub fn next_update_in(&self) -> f32 {
        self.items.iter().map(Prop::next_update_in).fold(f32::INFINITY, f32::min)
    }
}

impl Prop {
    fn show(&mut self) -> Result<()> {
        let opacity = (self.age / FADE_IN).min((self.life - self.age) / FADE_OUT).clamp(0.0, 1.0);
        let now = (self.x.round() as i32, self.y.round() as i32, (opacity * 255.0) as u8);
        if self.shown != Some(now) {
            let cut = self.area.map_or((0, 0), |area| self.canvas.past_sides(now.0, &area));
            self.canvas.present(self.hwnd, now.0, now.1, now.2, cut)?;
            self.shown = Some(now);
        }
        Ok(())
    }

    fn next_update_in(&self) -> f32 {
        if self.held {
            return f32::INFINITY; // It moves with the pet.
        }
        let sinking = matches!(self.kind, Kind::Feather { ground } if self.y < ground);
        if sinking || self.age < FADE_IN {
            1.0 / 40.0
        } else {
            // Fading needs few steps to look smooth.
            (self.life - FADE_OUT - self.age).max(1.0 / 15.0)
        }
    }
}

unsafe extern "system" fn prop_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if message == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as LRESULT;
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

/// The left side of a note whose near edge is at `edge`, to the left or the right of the pet.
fn note_left((edge, on_left): (f32, bool), canvas: &Canvas) -> f32 {
    if on_left { edge - canvas.width as f32 } else { edge }
}

/// A yellow paper note with a folded corner.
fn draw_note(text: &str, scale: f32) -> Result<Canvas> {
    let px = |v: f32| (v * scale).round() as i32;
    let (width, height, fold) = (px(NOTE_WIDTH), px(104.0), px(18.0));
    let mut canvas = Canvas::new(width, height)?;
    unsafe {
        let paper = CreateSolidBrush(0x008C_EBFF); // Colors here are 0x00BBGGRR.
        FillRect(canvas.dc, &RECT { left: 0, top: 0, right: width, bottom: height }, paper);
        DeleteObject(paper);
        // Windows picks a similar font when this one is missing.
        let font = CreateFontW(
            -px(15.0), 0, 0, 0, FW_NORMAL as i32, 0, 0, 0,
            DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32, DEFAULT_PITCH as u32, wide("Segoe Print").as_ptr(),
        );
        let previous = SelectObject(canvas.dc, font);
        SetBkMode(canvas.dc, TRANSPARENT as i32);
        SetTextColor(canvas.dc, 0x0040_3038);
        let text = wide(text);
        let format = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX;
        let mut fitted = RECT { left: px(10.0), top: 0, right: width - px(10.0), bottom: 0 };
        let used = DrawTextW(canvas.dc, text.as_ptr(), -1, &mut fitted, format | DT_CALCRECT);
        let mut space = RECT {
            left: px(10.0),
            top: ((height - used) / 2).max(px(4.0)),
            right: width - px(10.0),
            bottom: height - px(4.0),
        };
        DrawTextW(canvas.dc, text.as_ptr(), -1, &mut space, format);
        SelectObject(canvas.dc, previous);
        DeleteObject(font);
    }
    // Text drawing leaves the alpha bytes at zero, so they are set here.
    for (i, pixel) in canvas.pixels().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as i32 % width, i as i32 / width);
        let from_corner = (width - 1 - x) + y;
        let edge = x == 0 || y == 0 || x == width - 1 || y == height - 1;
        *pixel = if from_corner < fold {
            [0, 0, 0, 0]
        } else if width - 1 - x < fold && y < fold || edge {
            [90, 190, 222, 255] // The folded corner and the outline are darker.
        } else {
            [pixel[0], pixel[1], pixel[2], 255]
        };
    }
    Ok(canvas)
}
