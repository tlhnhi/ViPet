//! Makes the lovebirds' voices from sine waves, so that they are free for anyone to use.

use std::f32::consts::{PI, TAU};
use std::{fs, path::Path};

const RATE: f32 = 22050.0;

/// One note: `from` to `to` in Hz, with an optional warble.
struct Note {
    start: f32,
    seconds: f32,
    from: f32,
    to: f32,
    loudness: f32,
    warble: f32,
    /// 0.0 is a clean whistle; higher values sound scratchy.
    rasp: f32,
}

fn note(start: f32, seconds: f32, from: f32, to: f32, loudness: f32) -> Note {
    Note { start, seconds, from, to, loudness, warble: 0.0, rasp: 0.0 }
}

fn render(notes: &[Note], pitch: f32) -> Vec<i16> {
    let end = notes.iter().map(|n| n.start + n.seconds).fold(0.0, f32::max) + 0.02;
    let mut mix = vec![0.0f32; (end * RATE) as usize];
    for n in notes {
        let first = (n.start * RATE) as usize;
        let count = (n.seconds * RATE) as usize;
        let mut phase = 0.0;
        for (i, out) in mix[first..].iter_mut().take(count).enumerate() {
            let (t, p) = (i as f32 / RATE, i as f32 / count as f32);
            // The pitch glides along a curve, as in a real chirp.
            let glide = n.from + (n.to - n.from) * (p * PI / 2.0).sin();
            let hz = pitch * glide * (1.0 + n.warble * (t * 38.0 * TAU).sin());
            phase = (phase + hz / RATE).fract();
            let whistle = (phase * TAU).sin() + 0.22 * (phase * 2.0 * TAU).sin() * (1.0 + 2.0 * n.rasp);
            let rough = 1.0 - n.rasp * (0.5 + 0.5 * (t * 95.0 * TAU).sin());
            // A quick start and a soft end, without clicks.
            let shape = (p * 9.0).min(1.0) * (1.0 - p).powf(0.7);
            *out += whistle * rough * shape * n.loudness * 0.55;
        }
    }
    mix.into_iter().map(|v| (v.clamp(-1.0, 1.0) * 30000.0) as i16).collect()
}

fn save(file: &Path, samples: &[i16]) {
    let size = samples.len() as u32 * 2;
    let mut wav = Vec::with_capacity(44 + size as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes())); // Uncompressed, mono.
    wav.extend((RATE as u32).to_le_bytes());
    wav.extend((RATE as u32 * 2).to_le_bytes());
    wav.extend([2u16, 16].iter().flat_map(|v| v.to_le_bytes()));
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.extend(samples.iter().flat_map(|v| v.to_le_bytes()));
    fs::write(file, wav).unwrap();
}

pub fn export(folder: &Path, pitch: f32) {
    let warbled = |n: Note, warble: f32| Note { warble, ..n };
    let rasping = |n: Note, rasp: f32| Note { rasp, ..n };
    // Song phrases last just under a second: ViPet sings one phrase per second.
    let sing = vec![
        vec![
            note(0.0, 0.11, 2600.0, 3500.0, 0.8),
            note(0.17, 0.11, 2900.0, 3800.0, 0.9),
            warbled(note(0.36, 0.36, 3700.0, 3000.0, 1.0), 0.035),
            note(0.79, 0.09, 3000.0, 3900.0, 0.7),
        ],
        vec![
            warbled(note(0.0, 0.3, 3000.0, 3600.0, 0.9), 0.03),
            note(0.38, 0.08, 3900.0, 3300.0, 0.8),
            note(0.5, 0.08, 3900.0, 3300.0, 0.8),
            note(0.64, 0.2, 2700.0, 3700.0, 1.0),
        ],
        vec![
            note(0.0, 0.07, 3300.0, 3900.0, 0.7),
            note(0.11, 0.07, 3100.0, 3700.0, 0.75),
            note(0.22, 0.07, 2900.0, 3500.0, 0.8),
            note(0.33, 0.07, 2700.0, 3300.0, 0.85),
            warbled(note(0.5, 0.38, 3100.0, 3900.0, 1.0), 0.04),
        ],
    ];
    let happy = vec![
        vec![note(0.0, 0.08, 2800.0, 3500.0, 0.6), note(0.12, 0.13, 3100.0, 3900.0, 0.7)],
        vec![warbled(note(0.0, 0.28, 2700.0, 3300.0, 0.6), 0.05)],
    ];
    let surprised = vec![vec![rasping(note(0.0, 0.17, 2600.0, 4300.0, 1.0), 0.2)]];
    let annoyed = vec![vec![
        rasping(note(0.0, 0.13, 3000.0, 2300.0, 1.0), 0.8),
        rasping(note(0.18, 0.13, 3000.0, 2300.0, 1.0), 0.8),
        rasping(note(0.36, 0.13, 3000.0, 2300.0, 1.0), 0.8),
        rasping(note(0.56, 0.3, 3200.0, 2000.0, 1.0), 0.9),
    ]];
    let held = vec![vec![rasping(note(0.0, 0.12, 3200.0, 3900.0, 0.8), 0.3), note(0.16, 0.1, 3700.0, 3100.0, 0.7)]];
    let chirp = vec![vec![note(0.0, 0.1, 2900.0, 3700.0, 0.7)], vec![note(0.0, 0.1, 3600.0, 3000.0, 0.7)]];

    for (name, variants) in [("sing", sing), ("happy", happy), ("surprised", surprised),
        ("annoyed", annoyed), ("held", held), ("chirp", chirp)] {
        fs::create_dir_all(folder.join(name)).unwrap();
        for (i, notes) in variants.iter().enumerate() {
            save(&folder.join(name).join(format!("{i:02}.wav")), &render(notes, pitch));
        }
    }
}
