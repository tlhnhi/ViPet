//! Everything that depends on the operating system lives behind this module.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{run, show_error};

#[cfg(not(windows))]
compile_error!("ViPet supports only Windows for now");
