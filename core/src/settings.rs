//! The user's choices, and the small text file that keeps them.

use serde::{Deserialize, Deserializer, Serialize};
use std::{fs, path::Path};

/// How much the pet wants the user's attention.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Clingy {
    /// Never touches the pointer and leaves nothing on the screen.
    Off,
    /// Takes the pointer only when it catches it near the taskbar.
    #[default]
    Mild,
    /// Also flies to the pointer to take it.
    Needy,
}

impl Clingy {
    pub const ALL: [Self; 3] = [Self::Off, Self::Mild, Self::Needy];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Mild => "Mild",
            Self::Needy => "Needy",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Off => "Lives its own life. Never touches your pointer and leaves nothing on the screen.",
            Self::Mild => "Follows your pointer, grabs it near the taskbar, and leaves feathers and the odd note.",
            Self::Needy => "Can't get enough of you. May run off with your pointer: shake the mouse to get it back.",
        }
    }
}

pub const DEFAULT_VOLUME: u8 = 40;

/// Sizes of the bird in percent, in steps of `SIZE_STEP`. The largest is how it was drawn to be shown.
pub const SMALLEST: u8 = 50;
pub const LARGEST: u8 = 100;
pub const SIZE_STEP: u8 = 5;

/// The nearest size that there is.
pub fn fit_size(percent: i64) -> u8 {
    let (low, high, step) = (SMALLEST as i64, LARGEST as i64, SIZE_STEP as i64);
    ((percent.clamp(low, high) + step / 2) / step * step) as u8
}

/// The size in words, for the user. The app for Android has the same in `Choices.java`.
pub fn size_label(percent: u8) -> &'static str {
    match percent {
        ..65 => "Small",
        65..90 => "Medium",
        _ => "Big",
    }
}

/// Something that is not a whole number gives the default, and must not cost the user the other settings.
fn read_size<'de, D: Deserializer<'de>>(from: D) -> Result<u8, D::Error> {
    Ok(toml::Value::deserialize(from)?.as_integer().map_or(LARGEST, fit_size))
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Folder name of the character, or `BUILT_IN_ID`.
    pub character: String,
    /// In percent, see `fit_size`.
    #[serde(deserialize_with = "read_size")]
    pub size: u8,
    pub clingy: Clingy,
    /// 0 to 100.
    pub volume: u8,
    pub muted: bool,
    pub hide_in_fullscreen: bool,
    /// Tells the user when a Claude Code session is done or needs them. Only on Windows.
    pub watch_claude: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            character: crate::character::BUILT_IN_ID.into(),
            size: LARGEST,
            clingy: Clingy::default(),
            volume: DEFAULT_VOLUME,
            muted: false,
            hide_in_fullscreen: true,
            watch_claude: false,
        }
    }
}

impl Settings {
    /// Uses the defaults when the file is missing or damaged; the pet should always start.
    pub fn load(file: &Path) -> Self {
        let text = fs::read_to_string(file).unwrap_or_default();
        let settings: Self = toml::from_str(&text).unwrap_or_default();
        Self { volume: settings.volume.min(100), ..settings }
    }

    pub fn save(&self, file: &Path) -> crate::character::Result<()> {
        let fail = |e: String| format!("Cannot save your settings to {}: {e}", file.display());
        let text = toml::to_string(self).map_err(|e| fail(e.to_string()))?;
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder).map_err(|e| fail(e.to_string()))?;
        }
        // Written beside the old file first, so that a crash cannot leave half a file.
        let draft = file.with_extension("tmp");
        fs::write(&draft, text).and_then(|()| fs::rename(&draft, file)).map_err(|e| fail(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_have_names() {
        let sizes: Vec<_> = (SMALLEST..=LARGEST).step_by(SIZE_STEP as usize).map(size_label).collect();
        let expected = [["Small"; 3].as_slice(), &["Medium"; 5], &["Big"; 3]].concat();
        assert_eq!(sizes, expected);
        assert_eq!(size_label(Settings::default().size), "Big");
    }

    #[test]
    fn settings_survive_a_round_trip_and_damaged_files() {
        let dir = std::env::temp_dir().join(format!("vipet-settings-{}", std::process::id()));
        let file = dir.join("ViPet").join("settings.toml");
        assert_eq!(Settings::load(&file), Settings::default());

        let changed = Settings {
            character: "masked-lovebird".into(),
            size: 65,
            clingy: Clingy::Needy,
            volume: 75,
            muted: true,
            hide_in_fullscreen: false,
            watch_claude: true,
        };
        changed.save(&file).unwrap();
        assert_eq!(Settings::load(&file), changed);
        Settings::default().save(&file).unwrap(); // Replaces an existing file.
        assert_eq!(Settings::load(&file), Settings::default());

        fs::write(&file, "clingy = \"needy\"\nvolume = 200\nfrom_the_future = 1\n").unwrap();
        let partial = Settings::load(&file);
        assert_eq!((partial.clingy, partial.volume, partial.muted, partial.watch_claude), (Clingy::Needy, 100, false, false));
        assert_eq!(partial.size, LARGEST, "as before there was a choice");
        for (written, size) in [("300", 100), ("-5", 50), ("0", 50), ("62", 60), ("63", 65), ("75", 75), ("\"big\"", 100), ("70.5", 100)] {
            fs::write(&file, format!("size = {written}\nvolume = 7\n")).unwrap();
            let read = Settings::load(&file);
            assert_eq!((read.size, read.volume), (size, 7), "size = {written}");
        }
        fs::write(&file, "clingy = [oops").unwrap();
        assert_eq!(Settings::load(&file), Settings::default());
        fs::remove_dir_all(&dir).unwrap();
    }
}
