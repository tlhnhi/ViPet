//! The Windows layer: one small transparent window that moves with the pet, and what goes with it.

mod canvas;
mod claude;
mod desktop;
mod menu;
mod paint;
mod panel;
mod props;
mod settings_window;
mod spoken;
mod sound;

use crate::behavior::{Event, Pet, Rng, World};
use crate::character::{self, BUILT_IN_ID, Character, Result, Source};
use crate::settings::{Clingy, Settings};
use canvas::Canvas;
use claude::Sessions;
use desktop::{Layout, cursor, find_ledges, read_layout, try_cursor};
use menu::Choice;
use panel::Panel;
use props::Props;
use settings_window::SettingsWindow;
use sound::Player;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use std::{mem, ptr};
use vipet_core::claude::Reason;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Sent by a second ViPet that the user started, which then exits.
const WM_OPEN_SETTINGS: u32 = WM_APP + 1;

/// Things that window procedures tell the main loop. Unlike posted messages, these
/// are not lost while Windows runs its own loop for a menu or a dragged window.
static NEWS: AtomicU32 = AtomicU32::new(0);
const LAYOUT_CHANGED: u32 = 1;
const DRAG_ENDED: u32 = 2;
const MENU_WANTED: u32 = 4;
const SETTINGS_WANTED: u32 = 8;
/// A control in the settings window changed.
const SETTINGS_CHANGED: u32 = 16;
/// ... and the user is not still dragging it.
const SETTINGS_DONE: u32 = 32;

const WINDOW_CLASS: &str = "ViPetWindow";

/// Seconds between looks for a fullscreen app.
const FULLSCREEN_CHECK: f32 = 1.0;
/// The user is away after this many seconds without touching the mouse or the keyboard.
const USER_IS_AWAY: f32 = 30.0;

fn notify(news: u32) {
    NEWS.fetch_or(news, Relaxed);
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn last_error(action: &str) -> String {
    format!("{action} failed: {}", std::io::Error::last_os_error())
}

pub fn show_error(message: &str) {
    unsafe { MessageBoxW(ptr::null_mut(), wide(message).as_ptr(), wide("ViPet").as_ptr(), MB_OK | MB_ICONERROR) };
}

/// While on, the mouse acts as if the pet were not there.
fn set_click_through(hwnd: HWND, on: bool) {
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let style = if on { style | WS_EX_TRANSPARENT } else { style & !WS_EX_TRANSPARENT };
        SetWindowLongW(hwnd, GWL_EXSTYLE, style as i32);
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => notify(LAYOUT_CHANGED),
        WM_CAPTURECHANGED => notify(DRAG_ENDED),
        WM_RBUTTONUP => notify(MENU_WANTED),
        WM_OPEN_SETTINGS => notify(SETTINGS_WANTED),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    0
}

fn create_window() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let class_name = wide(WINDOW_CLASS);
        let mut class: WNDCLASSW = mem::zeroed();
        class.lpfnWndProc = Some(window_proc);
        class.hInstance = instance;
        class.hCursor = LoadCursorW(ptr::null_mut(), IDC_HAND);
        class.lpszClassName = class_name.as_ptr();
        if RegisterClassW(&class) == 0 {
            return Err(last_error("RegisterClass"));
        }
        let hwnd = CreateWindowExW(
            // Transparent, always on top, never takes focus, and not in the taskbar or Alt+Tab.
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            wide("ViPet").as_ptr(),
            WS_POPUP,
            0, 0, 1, 1,
            ptr::null_mut(), ptr::null_mut(), instance, ptr::null(),
        );
        if hwnd.is_null() { Err(last_error("CreateWindow")) } else { Ok(hwnd) }
    }
}

fn move_window(hwnd: HWND, x: i32, y: i32) {
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW;
    unsafe { SetWindowPos(hwnd, ptr::null_mut(), x, y, 0, 0, flags) };
}

/// Sleeps until the timer fires or a window message arrives.
fn wait(timer: HANDLE, seconds: f32) {
    unsafe {
        let due = -((seconds * 1e7) as i64).max(1); // Negative: relative, in 100 ns units.
        let timeout = if !timer.is_null() && SetWaitableTimer(timer, &due, 0, None, ptr::null(), 0) != 0 {
            INFINITE
        } else {
            (seconds * 1000.0).ceil() as u32
        };
        let count = if timeout == INFINITE { 1 } else { 0 };
        MsgWaitForMultipleObjectsEx(count, &timer, timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
}

/// Animation, frame, faces left, catches all clicks, and the columns that are cut off.
type Look = (&'static str, usize, bool, bool, (i32, i32));

struct App {
    hwnd: HWND,
    /// Holds one folder per character that the user added. May not exist.
    characters: PathBuf,
    settings_file: Option<PathBuf>,
    settings: Settings,
    /// The settings as they are on the disk.
    saved: Settings,
    layout: Layout,
    character: Character,
    canvas: Canvas,
    pet: Pet,
    props: Props,
    player: Player,
    settings_window: Option<SettingsWindow>,
    /// Only while the user wants the bird to watch them.
    claude: Option<Sessions>,
    pointer: POINT,
    /// Where the mouse button went down, and the pet's position relative to it.
    press: Option<(POINT, (f32, f32))>,
    click_through: bool,
    hidden: bool,
    next_fullscreen_check: Instant,
    /// The picture and the place that are on the screen now.
    drawn: Option<Look>,
    shown: Option<(i32, i32)>,
}

/// Opens the settings of the ViPet that is already running.
fn open_settings_there() {
    unsafe {
        let hwnd = FindWindowW(wide(WINDOW_CLASS).as_ptr(), ptr::null());
        let mut process = 0;
        GetWindowThreadProcessId(hwnd, &mut process);
        // Windows lets only the program that the user just started bring a window to the front.
        AllowSetForegroundWindow(process);
        PostMessageW(hwnd, WM_OPEN_SETTINGS, 0, 0);
    }
}

/// `chosen` replaces the character from the settings.
pub fn run(characters: PathBuf, chosen: Option<String>, open_settings: bool) -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Held until the process ends, so there is only one pet.
        CreateMutexW(ptr::null(), 0, wide("Local\\ViPet.SingleInstance").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if open_settings {
                open_settings_there();
            }
            return Ok(());
        }
    }
    if open_settings {
        notify(SETTINGS_WANTED);
    }
    let settings_file = std::env::var_os("APPDATA").map(|dir| Path::new(&dir).join("ViPet").join("settings.toml"));
    let saved = settings_file.as_deref().map_or_else(Settings::default, Settings::load);
    let mut settings = saved.clone();
    let layout = read_layout(POINT { x: 0, y: 0 })?;
    let character = if let Some(name) = chosen {
        settings.character = name;
        Character::load(&Source::new(&characters, &settings.character), layout.scale, settings.size)?
    } else {
        // Its folder may be gone, or belong to another copy of ViPet.
        if !Source::new(&characters, &settings.character).exists() {
            settings.character = BUILT_IN_ID.into();
        }
        Character::load(&Source::new(&characters, &settings.character), layout.scale, settings.size).or_else(|problem| {
            show_error(&format!("{problem}\n\nViPet will use its own character."));
            settings.character = BUILT_IN_ID.into();
            Character::load(&Source::BuiltIn, layout.scale, settings.size)
        })?
    };
    let hwnd = create_window()?;
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let mut pet = Pet::new(&layout.area, &character, Rng::new(seed));
    pet.clingy = settings.clingy;
    let mut app = App {
        hwnd,
        characters,
        settings_file,
        // A character chosen on the command line is not a change that needs saving.
        saved: Settings { character: settings.character.clone(), ..saved },
        settings,
        layout,
        canvas: Canvas::new(character.width, character.height)?,
        pet,
        props: Props::new(hwnd)?,
        player: Player::new(),
        settings_window: None,
        claude: None,
        pointer: cursor(),
        press: None,
        click_through: false,
        hidden: false,
        next_fullscreen_check: Instant::now(),
        drawn: None,
        shown: None,
        character,
    };
    app.run()
}

impl App {
    fn run(&mut self) -> Result<()> {
        // Precise timing for this app only; it does not speed up the system-wide clock.
        let timer = unsafe {
            CreateWaitableTimerExW(ptr::null(), ptr::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS)
        };
        let mut last = Instant::now();
        loop {
            let started = Instant::now();
            let Some(released) = self.read_messages() else {
                return Ok(());
            };
            self.react_to_news()?;
            // Menus and dragged windows stop this loop for a while; the pet continues where it was.
            let blocked = started.elapsed();
            if blocked.as_millis() > 50 {
                last += blocked;
            }
            // Capped, so that waking the computer from sleep does not make the pet jump.
            let dt = last.elapsed().as_secs_f32().min(1.0);
            last = Instant::now();

            self.check_fullscreen();
            self.watch_claude()?;
            if self.hidden {
                wait(timer, FULLSCREEN_CHECK);
                continue;
            }
            self.update_pet(dt, released)?;
            if self.props.pull_note(self.pet.pulls_note(&self.character)) {
                self.tell_again();
            }
            let user_is_away = self.props.has_panel() && claude::idle_seconds() > USER_IS_AWAY;
            self.props.update(dt, self.character.scale, user_is_away)?;
            self.handle_events()?;
            self.show_pet()?;
            let until_change = self.pet.next_update_in(&self.character).min(self.props.next_update_in());
            wait(timer, until_change.clamp(0.001, FULLSCREEN_CHECK));
        }
    }

    /// Returns whether the mouse button was let go over the pet, or `None` when it is time to quit.
    fn read_messages(&mut self) -> Option<bool> {
        let mut released = false;
        unsafe {
            let mut message: MSG = mem::zeroed();
            while PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if message.message == WM_QUIT {
                    return None;
                }
                if self.settings_window.as_ref().is_some_and(|w| w.is_open() && IsDialogMessageW(w.hwnd, &message) != 0) {
                    continue;
                }
                match message.message {
                    WM_LBUTTONDOWN if message.hwnd == self.hwnd => {
                        let at = cursor();
                        self.press = Some((at, (self.pet.x - at.x as f32, self.pet.y - at.y as f32)));
                        SetCapture(self.hwnd);
                    }
                    WM_LBUTTONDOWN => {
                        if self.props.dismiss(message.hwnd) {
                            self.pet.drop_note();
                        }
                    }
                    WM_LBUTTONUP if message.hwnd == self.hwnd => {
                        released = true;
                        ReleaseCapture();
                    }
                    _ => {}
                }
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        Some(released)
    }

    fn react_to_news(&mut self) -> Result<()> {
        if take_news(MENU_WANTED) {
            match menu::show(self.hwnd, self.pet.is_paused(), self.settings.muted) {
                Some(Choice::Settings) => notify(SETTINGS_WANTED),
                Some(Choice::Pause) => {
                    self.pet.set_paused(!self.pet.is_paused());
                    self.player.stop();
                }
                Some(Choice::Mute) => {
                    self.settings.muted = !self.settings.muted;
                    self.player.stop();
                    if let Err(problem) = self.save() {
                        show_error(&problem);
                    }
                    if let Some(window) = self.settings_window.as_ref().filter(|w| w.is_open()) {
                        window.show_values(&self.settings, desktop::starts_with_windows());
                    }
                }
                Some(Choice::Quit) => unsafe {
                    DestroyWindow(self.hwnd);
                },
                None => {}
            }
        }
        if take_news(SETTINGS_WANTED) {
            match self.settings_window.as_ref().filter(|w| w.is_open()) {
                Some(window) => window.bring_to_front(),
                None => {
                    let list = character::list(&self.characters);
                    let startup = desktop::starts_with_windows();
                    self.settings_window = Some(SettingsWindow::open(list, &self.settings, startup, &self.character)?);
                    self.describe_claude();
                }
            }
        }
        let done = take_news(SETTINGS_DONE);
        if take_news(SETTINGS_CHANGED) {
            self.apply_settings(done)?;
        }
        Ok(())
    }

    /// Applies what the settings window shows. `done` is false while a slider is being dragged.
    fn apply_settings(&mut self, done: bool) -> Result<()> {
        let Some(window) = self.settings_window.take().filter(|w| w.is_open()) else {
            return Ok(());
        };
        let (new, startup) = window.values(&self.settings);
        let old = mem::replace(&mut self.settings, new);
        let mut problem = None;

        window.describe(&self.settings);
        let resized = self.settings.size != old.size;
        if self.settings.character != old.character || resized {
            match self.load_character() {
                Ok(()) if resized => self.fit_new_size(old.size),
                Ok(()) => {}
                Err(e) => {
                    (self.settings.character, self.settings.size) = (old.character, old.size);
                    problem = Some(e);
                }
            }
        }
        if self.settings.clingy != old.clingy {
            self.pet.clingy = self.settings.clingy;
            if self.settings.clingy == Clingy::Off {
                self.pet.let_go_of_pointer();
                if !self.pet.is_bringing_news() {
                    self.pet.drop_note();
                }
                self.props.clear_all_but_panel();
            }
        }
        if !self.settings.watch_claude && self.claude.take().is_some() {
            if self.pet.is_bringing_news() {
                self.pet.drop_note();
            }
            self.pet.has_news = false;
            self.props.end_panel();
        }
        if self.settings.muted {
            self.player.stop();
        } else if done && (self.settings.volume != self.saved.volume || old.muted) {
            self.play("happy", 0.0); // Lets the user hear the new volume.
        }
        if startup != desktop::starts_with_windows()
            && let Err(e) = desktop::set_starts_with_windows(startup)
        {
            problem = Some(e);
        }
        if done && let Err(e) = self.save() {
            problem = Some(e);
        }
        if let Some(problem) = problem {
            show_error(&problem);
            window.show_values(&self.settings, desktop::starts_with_windows());
        }
        self.settings_window = Some(window);
        self.watch_claude()?;
        self.describe_claude();
        Ok(())
    }

    /// Looks at the Claude Code sessions, if the user wants that, and sends the bird when there is news.
    fn watch_claude(&mut self) -> Result<()> {
        if !self.settings.watch_claude {
            return Ok(());
        }
        let sessions = self.claude.get_or_insert_with(Sessions::new);
        let looked = sessions.update();
        if !self.props.has_panel() {
            sessions.shown = None;
        }
        if looked && let Some(shown) = sessions.shown.as_mut().filter(|n| n.reason == Reason::Waiting) {
            match sessions.watch.left_of(shown) {
                Some(left) if left != *shown => {
                    self.props.change_panel(Panel::new(&left, self.layout.scale)?, &left.to_string());
                    *shown = left;
                }
                Some(_) => {}
                None => {
                    if self.pet.pulls_note(&self.character).is_some() {
                        self.pet.drop_note();
                    }
                    self.props.end_panel();
                }
            }
        }
        // One panel at a time, but someone who has to wait for the user does not also wait for a panel.
        let news = sessions.watch.news();
        self.pet.has_news = news.is_some_and(|n| n.reason == Reason::Waiting || sessions.shown.is_none());
        if looked {
            self.describe_claude();
        }
        Ok(())
    }

    /// The panel got lost before the user could see it.
    fn tell_again(&mut self) {
        if let Some(sessions) = &mut self.claude
            && let Some(news) = sessions.shown.take()
        {
            sessions.watch.set_told(&news, false);
        }
    }

    fn describe_claude(&self) {
        if let Some(window) = self.settings_window.as_ref().filter(|w| w.is_open()) {
            window.describe_claude(self.claude.as_ref().map(Sessions::line).as_deref());
        }
    }

    /// Puts the panel in the beak of the pet, which is outside of the screen.
    fn show_news(&mut self) -> Result<()> {
        let Some(sessions) = &mut self.claude else {
            return Ok(());
        };
        if self.props.has_panel() {
            let was_seen = self.props.end_panel();
            // Those that still wait go into the new panel.
            if let Some(old) = sessions.shown.take()
                && (!was_seen || old.reason == Reason::Waiting)
            {
                sessions.watch.set_told(&old, false);
            }
        }
        let (Some(news), Some(pull)) = (sessions.watch.news(), self.pet.pulls_note(&self.character)) else {
            self.pet.drop_note(); // The user was faster.
            return Ok(());
        };
        let life = if news.reason == Reason::Done { 20.0 } else { 60.0 };
        let panel = Panel::new(&news, self.layout.scale)?;
        self.props.panel(panel, &news.to_string(), life, pull, self.layout.area)?;
        sessions.watch.set_told(&news, true);
        sessions.shown = Some(news);
        Ok(())
    }

    fn save(&mut self) -> Result<()> {
        if self.settings != self.saved
            && let Some(file) = &self.settings_file
        {
            self.settings.save(file)?;
            self.saved = self.settings.clone();
        }
        Ok(())
    }

    /// After the bird of the new size was loaded.
    fn fit_new_size(&mut self, old_size: u8) {
        if let Some((_, offset)) = &mut self.press {
            // The mouse still holds it by the same spot.
            let change = self.settings.size as f32 / old_size as f32;
            *offset = (offset.0 * change, offset.1 * change);
        }
        self.pet.resized(&World {
            area: self.layout.area,
            character: &self.character,
            pointer: Some((self.pointer.x as f32, self.pointer.y as f32)),
            pointer_busy: desktop::is_mouse_button_down(),
            ledges: &find_ledges,
        });
    }

    /// Loads the chosen character in the chosen size, for the current display scaling. Keeps the old one on failure.
    fn load_character(&mut self) -> Result<()> {
        let source = Source::new(&self.characters, &self.settings.character);
        if matches!(source, Source::BuiltIn) {
            // It always loads, so there is no need for memory for two birds.
            self.character.drop_pictures();
        }
        let character = Character::load(&source, self.layout.scale, self.settings.size)?;
        self.canvas = Canvas::new(character.width, character.height)?;
        self.character = character;
        settings_window::show_bird(&self.character);
        self.drawn = None;
        self.shown = None;
        Ok(())
    }

    fn check_fullscreen(&mut self) {
        if Instant::now() < self.next_fullscreen_check && self.settings.hide_in_fullscreen {
            return;
        }
        self.next_fullscreen_check = Instant::now() + std::time::Duration::from_secs_f32(FULLSCREEN_CHECK * 0.9);
        let hide = self.settings.hide_in_fullscreen
            && self.press.is_none()
            && desktop::has_fullscreen_app(&self.layout.monitor);
        if hide == self.hidden {
            return;
        }
        self.hidden = hide;
        if hide {
            self.pet.let_go_of_pointer();
            self.pet.drop_note();
            if !self.props.end_panel() {
                self.tell_again();
            }
            self.props.clear();
            self.player.stop();
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
        self.shown = None;
    }

    fn update_pet(&mut self, dt: f32, released: bool) -> Result<()> {
        self.pointer = try_cursor().unwrap_or(self.pointer);
        self.pet.update(dt, &World {
            area: self.layout.area,
            character: &self.character,
            pointer: Some((self.pointer.x as f32, self.pointer.y as f32)),
            pointer_busy: desktop::is_mouse_button_down(),
            ledges: &find_ledges,
        });
        if let Some((x, y)) = self.pet.carries_pointer_to() {
            unsafe { SetCursorPos(x as i32, y as i32) };
        }

        self.follow_press(released);
        self.update_layout()
    }

    /// Turns a pressed mouse button into a click or a drag. `released` is false when Windows took the mouse away.
    fn follow_press(&mut self, released: bool) {
        let let_go = take_news(DRAG_ENDED) || released;
        if let Some((start, offset)) = self.press {
            let at = cursor();
            // A click only becomes a drag once the mouse has moved a little.
            let threshold = unsafe { GetSystemMetrics(SM_CXDRAG) };
            if !self.pet.is_held() && !let_go && (at.x - start.x).abs().max((at.y - start.y).abs()) >= threshold {
                self.pet.grab();
            }
            self.pet.drag_to(at.x as f32 + offset.0, at.y as f32 + offset.1);
            if let_go {
                self.press = None;
                if self.pet.is_held() {
                    self.pet.release(&self.character);
                    notify(LAYOUT_CHANGED); // It may be on another monitor now.
                } else if released {
                    self.pet.poke(&self.character);
                }
            }
        }
    }

    /// Looks at the monitor again after a change. While held, the pet keeps its size even over another monitor.
    fn update_layout(&mut self) -> Result<()> {
        if self.pet.is_held() || !take_news(LAYOUT_CHANGED) {
            return Ok(());
        }
        // A pet that gets a note from beyond the side still belongs to this monitor.
        let x = if self.pet.is_fetching() {
            self.pet.x.clamp(self.layout.area.left, self.layout.area.right - 1.0)
        } else {
            self.pet.x
        };
        let middle = POINT { x: x as i32, y: self.pet.y as i32 - self.character.height / 4 };
        let scale = self.layout.scale;
        self.layout = read_layout(middle)?;
        if self.layout.scale != scale {
            self.load_character()?;
        }
        self.shown = None;
        Ok(())
    }

    fn handle_events(&mut self) -> Result<()> {
        let (area, scale) = (self.layout.area, self.layout.scale);
        for event in self.pet.take_events() {
            match event {
                Event::Sound(name, choice) => self.play(name, choice),
                Event::Feather { x, y } => {
                    if let Some(image) = &self.character.feather {
                        self.props.feather(image, x, y, area.ground)?;
                    }
                }
                Event::Note { text } => {
                    if let Some(text) = self.character.note(text)
                        && let Some(pull) = self.pet.pulls_note(&self.character)
                    {
                        self.props.note(text, pull, area, scale)?;
                    }
                }
                Event::News => self.show_news()?,
            }
        }
        Ok(())
    }

    fn play(&self, name: &str, choice: f32) {
        if self.settings.muted || self.settings.volume == 0 {
            return;
        }
        if let Some(sound) = self.character.sound(name, choice) {
            self.player.play(sound.at_volume(self.settings.volume));
        }
    }

    fn show_pet(&mut self) -> Result<()> {
        if self.click_through != self.pet.lets_clicks_through() {
            self.click_through = !self.click_through;
            set_click_through(self.hwnd, self.click_through);
        }
        let (name, frame) = self.pet.picture(&self.character);
        // The pointer is at the tip of the beak then, where a click could easily miss the bird.
        let catches_all = self.pet.carries_pointer_to().is_some();
        let position = (
            self.pet.x.round() as i32 - self.character.width / 2,
            self.pet.feet(&self.character).round() as i32 - self.character.baseline,
        );
        let cut = if self.pet.is_fetching() { self.canvas.past_sides(position.0, &self.layout.area) } else { (0, 0) };
        let look = (name, frame, self.pet.faces_left, catches_all, cut);
        if self.drawn != Some(look) || self.shown.is_none() {
            self.canvas.draw(&self.character.animation(name).frames[frame], self.pet.faces_left);
            if catches_all {
                self.canvas.catch_all_clicks();
            }
            self.canvas.present(self.hwnd, position.0, position.1, 255, cut)?;
            if self.shown.is_none() {
                unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
            }
        } else if self.shown != Some(position) {
            // Same picture, new place: moving the window is cheaper than redrawing it.
            move_window(self.hwnd, position.0 + cut.0, position.1);
        }
        self.drawn = Some(look);
        self.shown = Some(position);
        Ok(())
    }
}

/// Whether this happened since the last time someone asked.
fn take_news(news: u32) -> bool {
    NEWS.fetch_and(!news, Relaxed) & news != 0
}
