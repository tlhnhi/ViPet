//! Plays one sound at a time, away from the main thread because opening the speakers can be slow.

use std::sync::mpsc::{Sender, channel};
use std::{ptr, thread};
use windows_sys::Win32::Media::Audio::*;

pub struct Player(Sender<Vec<u8>>);

impl Player {
    pub fn new() -> Self {
        let (sender, receiver) = channel::<Vec<u8>>();
        thread::spawn(move || {
            // Windows reads `playing` until the sound ends or is stopped.
            let mut playing: Vec<u8> = Vec::new();
            while let Ok(mut next) = receiver.recv() {
                // After a delay, only the newest sound still matters.
                while let Ok(newer) = receiver.try_recv() {
                    next = newer;
                }
                unsafe { PlaySoundW(ptr::null(), ptr::null_mut(), 0) };
                playing.clear();
                if !next.is_empty() {
                    playing = next;
                    let flags = SND_MEMORY | SND_ASYNC | SND_NODEFAULT;
                    unsafe { PlaySoundW(playing.as_ptr().cast(), ptr::null_mut(), flags) };
                }
            }
        });
        Self(sender)
    }

    /// Plays a WAV file from memory, instead of anything that is still playing.
    pub fn play(&self, wav: Vec<u8>) {
        let _ = self.0.send(wav);
    }

    pub fn stop(&self) {
        self.play(Vec::new());
    }
}
