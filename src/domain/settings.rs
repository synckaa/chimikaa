use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::Quality;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Indonesian,
    English,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::Indonesian, Self::English];

    pub fn label(self) -> &'static str {
        match self {
            Self::Indonesian => "Bahasa Indonesia",
            Self::English => "English",
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub download_dir: PathBuf,
    pub default_quality: Quality,
    pub save_cover: bool,
    pub embed_lyrics: bool,
    pub theme: ThemePreference,
    pub language: Language,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            default_quality: Quality::Max,
            save_cover: false,
            embed_lyrics: false,
            theme: ThemePreference::System,
            language: Language::Indonesian,
        }
    }
}

fn default_download_dir() -> PathBuf {
    let base = directories::UserDirs::new()
        .and_then(|dirs| dirs.audio_dir().map(PathBuf::from))
        .or_else(|| directories::BaseDirs::new().map(|dirs| dirs.home_dir().join("Music")))
        .unwrap_or_else(|| PathBuf::from("Music"));
    base.join("Chimikaa")
}
