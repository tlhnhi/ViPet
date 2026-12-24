//! The user's choices, and the small text file that keeps them.

use serde::{Deserialize, Serialize};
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

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Folder name of the character, or `BUILT_IN_ID`.
    pub character: String,
    pub clingy: Clingy,
    /// 0 to 100.
    pub volume: u8,
    pub muted: bool,
    pub hide_in_fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            character: crate::character::BUILT_IN_ID.into(),
            clingy: Clingy::default(),
            volume: DEFAULT_VOLUME,
            muted: false,
            hide_in_fullscreen: true,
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
    fn settings_survive_a_round_trip_and_damaged_files() {
        let dir = std::env::temp_dir().join(format!("vipet-settings-{}", std::process::id()));
        let file = dir.join("ViPet").join("settings.toml");
        assert_eq!(Settings::load(&file), Settings::default());

        let changed = Settings {
            character: "masked-lovebird".into(),
            clingy: Clingy::Needy,
            volume: 75,
            muted: true,
            hide_in_fullscreen: false,
        };
        changed.save(&file).unwrap();
        assert_eq!(Settings::load(&file), changed);
        Settings::default().save(&file).unwrap(); // Replaces an existing file.
        assert_eq!(Settings::load(&file), Settings::default());

        fs::write(&file, "clingy = \"needy\"\nvolume = 200\nfrom_the_future = 1\n").unwrap();
        let partial = Settings::load(&file);
        assert_eq!((partial.clingy, partial.volume, partial.muted), (Clingy::Needy, 100, false));
        fs::write(&file, "clingy = [oops").unwrap();
        assert_eq!(Settings::load(&file), Settings::default());
        fs::remove_dir_all(&dir).unwrap();
    }
}
