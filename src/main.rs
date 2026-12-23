// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod behavior;
mod character;
mod platform;
mod scenery;
mod settings;
mod sound;

/// Starts without opening the settings. Used when Windows starts ViPet at sign-in.
const QUIET_START: &str = "--startup";

fn main() {
    // `vipet.exe parrot` uses the character in characters\parrot this time, without changing the settings.
    let (options, names): (Vec<_>, Vec<_>) = std::env::args().skip(1).partition(|arg| arg == QUIET_START);
    let (open_settings, chosen) = (options.is_empty(), names.into_iter().next());
    // Characters that the user added are in a folder beside the program.
    let folder = std::env::current_exe().unwrap_or_default().with_file_name("characters");
    if let Err(message) = platform::run(folder, chosen, open_settings) {
        platform::show_error(&message);
        std::process::exit(1);
    }
}
