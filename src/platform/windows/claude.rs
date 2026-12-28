//! Finds the status files of the Claude Code sessions on this computer. Only reads them.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::mem;
use vipet_core::claude::{News, Session, Watch};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::WindowsProgramming::DRIVE_REMOTE;

/// Between looks at the files.
const LOOK: Duration = Duration::from_secs(2);
/// More than this is not a status file, or not a folder of them.
const MOST_BYTES: u64 = 64 * 1024;
const MOST_FILES: usize = 100;
/// Enough for the deepest file that `Session::read` accepts. Only what is used of it takes memory.
const STACK: usize = 1024 * 1024;

/// The line about it in the settings while it is off.
pub const PROMISE: &str = "Shows the project's folder name. Never reads your chats.";

type Found = Vec<(u32, Option<Session>)>;

/// What was found, and when. The clock of the files may be set, so it does not measure time between looks.
struct Look {
    at: Instant,
    clock: SystemTime,
    found: Found,
}

pub struct Sessions {
    pub watch: Watch,
    /// What the panel says that is on the screen or on its way.
    pub shown: Option<News>,
    looks: Receiver<Look>,
    last_look: Option<Instant>,
    /// The thread ends when this is dropped.
    _stop: Sender<()>,
    watched: usize,
    unreadable: usize,
}

impl Sessions {
    /// Starts to look at the files. A virus scanner can make that slow, so the bird does not wait for it.
    pub fn new() -> Self {
        let (sender, looks) = channel();
        let (_stop, stopped) = channel();
        // Without a thread there are no sessions, and the settings say so.
        let _ = thread::Builder::new().stack_size(STACK).spawn(move || look_until(&stopped, &sender));
        Self { watch: Watch::default(), shown: None, looks, last_look: None, _stop, watched: 0, unreadable: 0 }
    }

    /// Takes in what was found since the last time. Returns whether there was something.
    pub fn update(&mut self) -> bool {
        let mut is_new = false;
        while let Ok(Look { at, clock, found }) = self.looks.try_recv() {
            is_new = true;
            let dt = self.last_look.replace(at).map_or(0.0, |last| at.duration_since(last).as_secs_f32());
            self.watched = found.iter().filter(|(_, session)| session.is_some()).count();
            self.unreadable = found.len() - self.watched;
            let now = clock.duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0);
            self.watch.look(found, dt, now);
        }
        is_new
    }

    /// What the settings say about it.
    pub fn line(&self) -> String {
        match (self.watched, self.unreadable) {
            (0, 0) => "No Claude Code session is open in a terminal now.".into(),
            (0, _) => "Cannot read the sessions of this Claude Code version.".into(),
            (1, _) => "Watching 1 Claude Code session.".into(),
            (n, _) => format!("Watching {n} Claude Code sessions."),
        }
    }
}

fn look_until(stopped: &Receiver<()>, looks: &Sender<Look>) {
    let mut place = Err(NoFolder::Yet);
    loop {
        if matches!(place, Err(NoFolder::Yet)) {
            place = folder(std::env::var_os("CLAUDE_CONFIG_DIR"), std::env::var_os("USERPROFILE"));
        }
        let found = place.as_deref().map_or_else(|_| Vec::new(), read_all);
        let look = Look { at: Instant::now(), clock: SystemTime::now(), found };
        if looks.send(look).is_err() || stopped.recv_timeout(LOOK) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

#[derive(PartialEq, Debug)]
enum NoFolder {
    /// Claude Code makes it when it first runs.
    Yet,
    /// Not on a drive of this computer.
    Here,
}

/// Where Claude Code keeps its status files.
fn folder(chosen: Option<OsString>, user: Option<OsString>) -> std::result::Result<PathBuf, NoFolder> {
    let base = match chosen.filter(|dir| !dir.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => Path::new(&user.ok_or(NoFolder::Here)?).join(".claude"),
    };
    // Looking at another computer would use the network, and could stop the bird for a while.
    // A link may lead there too; that is only looked up once.
    if !is_local(&base) {
        return Err(NoFolder::Here);
    }
    let folder = fs::canonicalize(base.join("sessions")).map_err(|_| NoFolder::Yet)?;
    if is_local(&folder) { Ok(folder) } else { Err(NoFolder::Here) }
}

fn is_local(path: &Path) -> bool {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let (Prefix::Disk(drive) | Prefix::VerbatimDisk(drive)) = prefix.kind() else {
        return false;
    };
    let root = [drive as u16, b':' as u16, b'\\' as u16, 0];
    path.has_root() && unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_REMOTE
}

/// Every running session with its process number, or `None` for one that cannot be read now.
fn read_all(folder: &Path) -> Found {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        // Not a link, which could lead anywhere.
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| Some((process_number(entry.file_name().to_str()?)?, entry.path())))
        // First of all, so that files of sessions that crashed do not take the place of others.
        .filter(|(process, _)| is_running(*process, None))
        .take(MOST_FILES)
        .filter_map(|(process, file)| {
            let session = read(&file);
            is_running(process, session.as_ref().and_then(|s| s.process_start)).then_some((process, session))
        })
        .collect()
}

/// `12.json` is 12. There are other files beside them, with keys in them, which are none of ViPet's business.
fn process_number(name: &str) -> Option<u32> {
    let number = name.strip_suffix(".json")?;
    number.bytes().all(|b| b.is_ascii_digit()).then(|| number.parse().ok())?
}

fn read(file: &Path) -> Option<Session> {
    let mut bytes = Vec::new();
    File::open(file).ok()?.take(MOST_BYTES + 1).read_to_end(&mut bytes).ok()?;
    let text = std::str::from_utf8(&bytes).ok().filter(|text| text.len() as u64 <= MOST_BYTES)?;
    Session::read(text)
}

/// A session that crashed leaves its file, and Windows gives its number to another process later.
fn is_running(process: u32, start: Option<u64>) -> bool {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        if handle.is_null() {
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        let mut times: [FILETIME; 4] = mem::zeroed();
        let [created, exited, kernel, user] = &mut times;
        let known = GetProcessTimes(handle, created, exited, kernel, user) != 0;
        let mut code = 0;
        let has_ended = GetExitCodeProcess(handle, &mut code) != 0 && code != STILL_ACTIVE as u32;
        CloseHandle(handle);
        let created = (times[0].dwHighDateTime as u64) << 32 | times[0].dwLowDateTime as u64;
        !has_ended && (!known || start.is_none_or(|start| start == created))
    }
}

/// Seconds since the user last used the mouse or the keyboard.
pub fn idle_seconds() -> f32 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut last = LASTINPUTINFO { cbSize: mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if GetLastInputInfo(&mut last) == 0 { 0.0 } else { GetTickCount().wrapping_sub(last.dwTime) as f32 / 1000.0 }
    }
}

/// Whether the user lets Windows animate things.
pub fn may_animate() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
    let mut on: i32 = 1;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    on != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_numbered_json_files_are_status_files() {
        assert_eq!(process_number("1234.json"), Some(1234));
        for name in ["1234.key", "1234.json.key", ".json", "a.json", "+12.json", "12.json.tmp", "99999999999.json", "12.JSON"] {
            assert_eq!(process_number(name), None, "{name}");
        }
    }

    #[test]
    fn only_looks_at_drives_of_this_computer() {
        for path in [r"\\server\share\x", r"\\?\UNC\server\share\x", "relative", r"C:relative", r"\\.\pipe\x", ""] {
            assert!(!is_local(Path::new(path)), "{path}");
        }
        assert!(is_local(&std::env::temp_dir()));
        assert_eq!(folder(Some(r"\\localhost\none".into()), None), Err(NoFolder::Here));
        assert_eq!(folder(None, None), Err(NoFolder::Here));
        let missing = std::env::temp_dir().join("vipet-no-such-folder");
        assert_eq!(folder(Some(missing.into()), None), Err(NoFolder::Yet));
    }

    #[test]
    fn reads_running_sessions_and_survives_odd_files() {
        let base = std::env::temp_dir().join(format!("vipet-claude-{}", std::process::id()));
        let dir = base.join("sessions");
        fs::create_dir_all(dir.join("5.json")).unwrap();
        let me = std::process::id();
        let good = r#"{"status":"busy","cwd":"D:\\a"}"#;
        fs::write(dir.join(format!("{me}.json")), good).unwrap();
        fs::write(dir.join(format!("{me}.key")), good).unwrap();
        // No process has a number this high.
        for process in 4_000_000_000..4_000_000_000 + MOST_FILES as u32 + 20 {
            fs::write(dir.join(format!("{process}.json")), good).unwrap();
        }
        let folder = folder(Some(base.clone().into()), None).unwrap();
        let found = read_all(&folder);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].0, found[0].1.as_ref().unwrap().project.as_str()), (me, "a"));

        // Another process had this number before.
        fs::write(dir.join(format!("{me}.json")), r#"{"status":"busy","procStart":"1"}"#).unwrap();
        assert_eq!(read_all(&folder), []);
        for bad in [vec![0xFF; 50], vec![b' '; MOST_BYTES as usize + 10], good.as_bytes()[..9].to_vec(), Vec::new()] {
            fs::write(dir.join(format!("{me}.json")), bad).unwrap();
            assert_eq!(read_all(&folder), [(me, None)]);
        }
        fs::remove_dir_all(&base).unwrap();
        assert_eq!(read_all(&folder), []);
    }

    #[test]
    fn a_process_that_ended_does_not_run() {
        use std::os::windows::io::AsRawHandle;
        let mut child = std::process::Command::new("cmd").args(["/c", "exit 3"]).spawn().unwrap();
        child.wait().unwrap();
        assert!(!child.as_raw_handle().is_null()); // Still open, so Windows still knows the process.
        assert!(!is_running(child.id(), None));
        assert!(is_running(std::process::id(), None));
    }

    #[test]
    fn a_deep_file_fits_on_the_stack() {
        for depth in [100, 126, 127, 5000] {
            let deep = format!(r#"{{"status":"idle","procStart":{}1{}}}"#, r#"{"a":"#.repeat(depth), "}".repeat(depth));
            thread::Builder::new().stack_size(STACK).spawn(move || drop(Session::read(&deep))).unwrap().join().unwrap();
        }
    }
}
