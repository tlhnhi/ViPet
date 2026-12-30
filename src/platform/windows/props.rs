//! What the pet leaves behind: feathers and notes. Everything fades away by itself.

use super::canvas::Canvas;
use super::claude::may_animate;
use super::panel::Panel;
use super::{last_error, wide};
use crate::behavior::NOTE_WIDTH;
use crate::character::{Image, Result};
use crate::scenery::Area;
use std::{mem, ptr};
use vipet_core::props::{self, FADE_IN, FADE_OUT, FEATHER_LIFE, Feather};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const MAX_PROPS: usize = 40;
// Seconds.
const NOTE_LIFE: f32 = 14.0;
/// When a panel that the pet let go of changes between unlit and lit.
const FLICKER: [f32; 5] = [0.1, 0.2, 0.35, 0.45, 0.6];
/// When the first flash starts. There is never more than one in a second, for people who cannot stand flicker.
const FIRST_FLASH: f32 = 1.2;
/// A flash is this long, and the next one starts a second after it started.
const FLASH: f32 = 0.4;
/// How many flashes come at first. After those, two come every `FLASH_ROUND` seconds as a reminder.
const FLASHES: u32 = 6;
const FLASH_ROUND: u32 = 6;
/// The user had enough time to see a panel.
const SEEN: f32 = 5.0;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Feather(Feather),
    Note,
    /// A note with news. Its picture is larger than the panel by its glow, this much on each side.
    Panel { glow: i32 },
}

/// How a panel looks.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Light {
    Unlit,
    Lit,
    Flash,
}

impl Light {
    /// This many seconds after the pet let go of the panel.
    fn at(time: f32) -> Self {
        let flips = FLICKER.iter().filter(|at| time >= **at).count();
        if flips % 2 == 0 {
            return Self::Unlit;
        }
        let since = time - FIRST_FLASH;
        let second = since.max(0.0) as u32;
        let flashes = second < FLASHES || (second - FLASHES) % FLASH_ROUND >= FLASH_ROUND - 2;
        if since >= 0.0 && flashes && since.fract() < FLASH { Self::Flash } else { Self::Lit }
    }

    /// Seconds until it may look different.
    fn next_change_in(time: f32) -> f32 {
        let since = time - FIRST_FLASH;
        let next = if let Some(at) = FLICKER.iter().find(|at| **at > time) {
            at - time
        } else if since < 0.0 {
            -since
        } else if since.fract() < FLASH {
            FLASH - since.fract()
        } else {
            1.0 - since.fract()
        };
        next + 0.001
    }
}

struct Prop {
    hwnd: HWND,
    canvas: Canvas,
    /// How a panel looks once it is lit, and while it flashes.
    lights: Option<(Canvas, Canvas)>,
    /// Seconds since the pet let go of a panel. Unlike its age, this goes on while the user is away.
    lit_for: f32,
    /// Animations are off in Windows: a panel is lit at once and does not flash.
    steady: bool,
    kind: Kind,
    /// Top left corner.
    x: f32,
    y: f32,
    age: f32,
    life: f32,
    /// The pet is pulling it, so it does not age.
    held: bool,
    /// It fades now, whether the user is there or not.
    ends: bool,
    /// What is past the sides of this does not show.
    area: Option<Area>,
    shown: Option<(i32, i32, u8, Light)>,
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

    /// Makes its window and shows it. `title` is for screen readers.
    fn add(&mut self, mut prop: Prop, title: &str) -> Result<()> {
        if self.items.len() >= MAX_PROPS {
            self.items.remove(0);
        }
        // Only a note can be clicked; the mouse ignores the rest.
        let ignores_mouse = if matches!(prop.kind, Kind::Feather(_)) { WS_EX_TRANSPARENT } else { 0 };
        prop.hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | ignores_mouse,
                wide("ViPetProp").as_ptr(),
                wide(title).as_ptr(),
                WS_POPUP,
                0, 0, 1, 1,
                ptr::null_mut(), ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null(),
            )
        };
        if prop.hwnd.is_null() {
            return Err(last_error("CreateWindow"));
        }
        prop.show()?;
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        unsafe { SetWindowPos(prop.hwnd, self.pet, 0, 0, 0, 0, flags) };
        self.items.push(prop);
        Ok(())
    }

    pub fn feather(&mut self, image: &Image, x: f32, y: f32, ground: f32) -> Result<()> {
        let canvas = Canvas::from_image(image)?;
        let feather = Feather::new((x, y), (image.width as f32, image.height as f32), ground);
        self.add(Prop::new(canvas, Kind::Feather(feather), (feather.x, feather.y), FEATHER_LIFE, None), "")
    }

    /// Puts a note on the ground in the pet's beak. `pull` is what `Pet::pulls_note` returned.
    pub fn note(&mut self, text: &str, pull: (f32, bool), area: Area, scale: f32) -> Result<()> {
        let canvas = draw_note(text, scale)?;
        let at = (note_left(pull, &canvas, 0), area.ground - canvas.height as f32);
        self.add(Prop::new(canvas, Kind::Note, at, NOTE_LIFE, Some(area)), "")
    }

    /// The same with news, unlit until the pet lets go. It stays for `life` seconds of the user being there.
    pub fn panel(&mut self, panel: Panel, title: &str, life: f32, pull: (f32, bool), area: Area) -> Result<()> {
        let Panel { unlit, lit, flash, glow } = panel;
        let at = (note_left(pull, &unlit, glow), panel_top(&unlit, glow, &area));
        let mut prop = Prop::new(unlit, Kind::Panel { glow }, at, life, Some(area));
        prop.lights = Some((lit, flash));
        self.add(prop, title)
    }

    pub fn has_panel(&self) -> bool {
        self.items.iter().any(Prop::is_panel)
    }

    /// Shows this in the place of the panel that is there.
    pub fn change_panel(&mut self, panel: Panel, title: &str) {
        let Some(prop) = self.items.iter_mut().find(|p| p.is_panel() && !p.ends) else {
            return;
        };
        (prop.canvas, prop.lights) = (panel.unlit, Some((panel.lit, panel.flash)));
        // It may have another height now, and still stands on the ground.
        if let Some(area) = &prop.area {
            prop.y = panel_top(&prop.canvas, panel.glow, area);
        }
        prop.shown = None;
        unsafe { SetWindowTextW(prop.hwnd, wide(title).as_ptr()) };
    }

    /// Lets the panel fade now. Returns whether the user had time to see it.
    pub fn end_panel(&mut self) -> bool {
        let mut seen = true;
        for prop in self.items.iter_mut().filter(|p| p.is_panel()) {
            seen &= !prop.held && prop.age > SEEN;
            prop.ends = true;
            prop.life = prop.life.min(prop.age + FADE_OUT);
        }
        seen
    }

    /// Moves the note that the pet pulls, or leaves it there once the pet lets go.
    /// Then it returns whether this was a panel that did not get all the way in.
    pub fn pull_note(&mut self, pull: Option<(f32, bool)>) -> bool {
        let mut lost_panel = false;
        for prop in self.items.iter_mut().filter(|p| p.held) {
            if let Some(pull) = pull {
                prop.x = note_left(pull, &prop.canvas, prop.glow());
                continue;
            }
            prop.held = false;
            prop.steady = !may_animate();
            // Nobody can read a note that is not all the way in.
            // What is missing of the glow does not matter.
            let past = prop.area.map_or((0, 0), |area| prop.canvas.past_sides(prop.x.round() as i32, &area));
            if past.0.max(past.1) > prop.glow() {
                prop.life = prop.age + 0.3;
                prop.ends = true;
                lost_panel |= prop.is_panel();
            }
        }
        lost_panel
    }

    /// A clicked note starts to fade at once. Returns whether the pet was pulling it.
    pub fn dismiss(&mut self, hwnd: HWND) -> bool {
        let mut pulled = false;
        for prop in self.items.iter_mut().filter(|p| p.hwnd == hwnd) {
            pulled |= mem::take(&mut prop.held);
            prop.ends = true;
            prop.life = prop.life.min(prop.age + 0.3);
        }
        pulled
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Leaves only news, which the user asked for.
    pub fn clear_all_but_panel(&mut self) {
        self.items.retain(Prop::is_panel);
    }

    /// A panel that is lit does not get older while the user is away, unless it fades already.
    pub fn update(&mut self, dt: f32, scale: f32, user_is_away: bool) -> Result<()> {
        for prop in self.items.iter_mut().filter(|p| !p.held) {
            prop.lit_for += dt;
            let stands = prop.age > 1.0 && prop.age < prop.life - FADE_OUT;
            if user_is_away && prop.is_panel() && !prop.ends && stands {
                continue;
            }
            prop.age += dt;
            if let Kind::Feather(feather) = &mut prop.kind {
                feather.update(dt, scale);
                (prop.x, prop.y) = (feather.x, feather.y);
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
    /// `area` is for one that the pet pulls. The window is made later, see `Props::add`.
    fn new(canvas: Canvas, kind: Kind, (x, y): (f32, f32), life: f32, area: Option<Area>) -> Self {
        let held = area.is_some();
        let age = if held { FADE_IN } else { 0.0 };
        Self {
            hwnd: ptr::null_mut(), canvas, lights: None, lit_for: 0.0, steady: false,
            kind, x, y, age, life, held, ends: false, area, shown: None,
        }
    }

    fn is_panel(&self) -> bool {
        matches!(self.kind, Kind::Panel { .. })
    }

    fn glow(&self) -> i32 {
        if let Kind::Panel { glow } = self.kind { glow } else { 0 }
    }

    fn light(&self) -> Light {
        if self.held {
            Light::Unlit
        } else if self.steady {
            Light::Lit
        } else {
            Light::at(self.lit_for)
        }
    }

    /// The picture for this light. Only a panel has more than one.
    fn picture(&self, light: Light) -> &Canvas {
        match (&self.lights, light) {
            (Some((lit, _)), Light::Lit) => lit,
            (Some((_, flash)), Light::Flash) => flash,
            _ => &self.canvas,
        }
    }

    fn show(&mut self) -> Result<()> {
        let opacity = props::opacity(self.age, self.life);
        let light = self.light();
        let canvas = self.picture(light);
        let now = (self.x.round() as i32, self.y.round() as i32, (opacity * 255.0) as u8, light);
        if self.shown != Some(now) {
            let cut = self.area.map_or((0, 0), |area| canvas.past_sides(now.0, &area));
            canvas.present(self.hwnd, now.0, now.1, now.2, cut)?;
            self.shown = Some(now);
        }
        Ok(())
    }

    fn next_update_in(&self) -> f32 {
        if self.held {
            return f32::INFINITY; // It moves with the pet.
        }
        match &self.kind {
            Kind::Feather(feather) => feather.next_update_in(),
            Kind::Note => props::next_fade_in(self.age, self.life),
            Kind::Panel { .. } => {
                let change = if self.steady { f32::INFINITY } else { Light::next_change_in(self.lit_for) };
                change.min(props::next_fade_in(self.age, self.life))
            }
        }
    }
}

unsafe extern "system" fn prop_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if message == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as LRESULT;
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

/// The left side of the picture of a note whose near edge is at `edge`, to the left or the right of the pet.
fn note_left((edge, on_left): (f32, bool), canvas: &Canvas, glow: i32) -> f32 {
    if on_left { edge - (canvas.width - glow) as f32 } else { edge - glow as f32 }
}

/// The top of the picture of a panel that stands on the ground. Its glow goes below that.
fn panel_top(canvas: &Canvas, glow: i32, area: &Area) -> f32 {
    area.ground - (canvas.height - glow) as f32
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

#[cfg(test)]
mod tests {
    use super::*;
    use vipet_core::claude::{Session, Watch};

    const AREA: Area = Area { left: 0.0, right: 800.0, top: 0.0, ground: 600.0 };

    /// A panel whose near edge the pet holds at `edge`. Without a pet, nothing here shows on the screen for long.
    fn with_panel(edge: f32) -> Props {
        let mut watch = Watch::default();
        for (status, times) in [("busy", 10), ("idle", 2)] {
            for _ in 0..times {
                watch.look(vec![(1, Session::read(&format!(r#"{{"status":"{status}"}}"#)))], 5.0, 0.0);
            }
        }
        let panel = Panel::new(&watch.news().unwrap(), 1.0).unwrap();
        let mut props = Props { items: Vec::new(), pet: ptr::null_mut() };
        let class_name = wide("ViPetProp");
        unsafe {
            let mut class: WNDCLASSW = mem::zeroed();
            class.lpfnWndProc = Some(prop_proc);
            class.hInstance = GetModuleHandleW(ptr::null());
            class.lpszClassName = class_name.as_ptr();
            RegisterClassW(&class); // Fails harmlessly after the first test.
        }
        props.panel(panel, "", 20.0, (edge, true), AREA).unwrap();
        props
    }

    fn seconds_left(props: &mut Props, user_is_away: bool) -> f32 {
        let mut seconds = 0.0;
        while props.has_panel() && seconds < 100.0 {
            props.update(0.1, 1.0, user_is_away).unwrap();
            seconds += 0.1;
        }
        seconds
    }

    #[test]
    fn a_panel_waits_for_the_user_but_ends_when_it_is_answered() {
        let mut props = with_panel(300.0);
        assert!(!props.pull_note(None), "it is all the way in");
        assert!(seconds_left(&mut props, true) >= 100.0, "nobody has seen it yet");
        assert!((15.0..21.0).contains(&seconds_left(&mut props, false)));
        for age in [2, 30, 170] {
            let mut props = with_panel(300.0);
            props.pull_note(None);
            for _ in 0..age {
                props.update(0.1, 1.0, false).unwrap();
            }
            assert_eq!(props.end_panel(), age > 50, "seen after {age}");
            assert!(seconds_left(&mut props, true) < 2.0, "it stays after {age}");
        }
    }

    #[test]
    fn a_panel_does_not_stop_halfway_through_fading() {
        let mut props = with_panel(300.0);
        props.pull_note(None);
        props.items[0].age = props.items[0].life - FADE_OUT / 2.0;
        assert!(seconds_left(&mut props, true) < FADE_OUT);
    }

    #[test]
    fn a_panel_that_is_not_all_the_way_in_is_lost() {
        let mut props = with_panel(150.0);
        assert!(!props.pull_note(Some((160.0, true))), "still on its way");
        assert!(props.pull_note(None));
        assert!(seconds_left(&mut props, true) < 1.0);
        assert!(!with_panel(200.0).pull_note(None), "only its glow is missing");
    }

    #[test]
    fn a_panel_flickers_flashes_and_reminds_even_while_the_user_is_away() {
        let mut props = with_panel(300.0);
        assert_eq!(props.items[0].light(), Light::Unlit);
        props.pull_note(None);
        props.items[0].steady = false; // As with animations on, whatever this computer has.
        let mut flashes = vec![];
        let mut last = Light::Unlit;
        for i in 0..2500 {
            props.update(0.01, 1.0, true).unwrap();
            let light = props.items[0].light();
            if light == Light::Flash && last != light {
                flashes.push(i / 100);
            }
            assert!(i < 60 || light != Light::Unlit, "dark again after {i}");
            last = light;
        }
        assert_eq!(flashes, [1, 2, 3, 4, 5, 6, 11, 12, 17, 18, 23, 24]);
        props.items[0].steady = true;
        assert_eq!(props.items[0].light(), Light::Lit);
    }

    #[test]
    fn a_panel_wakes_up_for_every_change_of_its_light() {
        let mut time = 0.0;
        while time < 20.0 {
            let next = Light::next_change_in(time);
            assert!(next > 0.0);
            for part in 1..20 {
                let between = time + (next - 0.002).max(0.0) * part as f32 / 20.0;
                assert_eq!(Light::at(between), Light::at(time), "missed a change at {between}");
            }
            time += next;
        }
    }
}
