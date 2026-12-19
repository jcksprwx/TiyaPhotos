//! Persistent user settings for Tiya Photos (sync JSON + SQLite mirror).

use crate::theme::{AccentColor, ThemeMode};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tiya_viewer::ViewerBackground;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    pub theme_mode: ThemeMode,
    pub accent_color: AccentColor,
    pub thumbnail_size_px: u32,
    pub cache_max_mb: u64,
    pub slideshow_interval_secs: u64,
    pub viewer_background: ViewerBackground,
    pub update_channel: UpdateChannel,
    pub viewer_screen_fit_percent: u8,
    pub filmstrip_thumb_size_px: u16,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            accent_color: AccentColor::Indigo,
            thumbnail_size_px: 180,
            cache_max_mb: 1024,
            slideshow_interval_secs: 4,
            viewer_background: ViewerBackground::DarkBlur,
            update_channel: UpdateChannel::Stable,
            viewer_screen_fit_percent: 80,
            filmstrip_thumb_size_px: 42,
        }
    }
}

pub fn default_settings_path() -> PathBuf {
    ProjectDirs::from("com", "Tiya Software", "Tiya Photos")
        .map(|d| d.data_local_dir().join("settings.json"))
        .unwrap_or_else(|| std::env::temp_dir().join("tiya-photos-settings.json"))
}

pub fn load_settings_from(path: &Path) -> UserSettings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<UserSettings>(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings_to(path: &Path, settings: &UserSettings) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_on_disk() {
        let path = std::env::temp_dir().join("tiya_photos_settings_test.json");
        let _ = std::fs::remove_file(&path);

        let custom = UserSettings {
            theme_mode: ThemeMode::Light,
            accent_color: AccentColor::Violet,
            thumbnail_size_px: 240,
            cache_max_mb: 2048,
            slideshow_interval_secs: 7,
            viewer_background: ViewerBackground::Checkerboard,
            update_channel: UpdateChannel::Beta,
            viewer_screen_fit_percent: 85,
            filmstrip_thumb_size_px: 64,
        };
        save_settings_to(&path, &custom);
        let loaded = load_settings_from(&path);
        assert_eq!(loaded.theme_mode, ThemeMode::Light);
        assert_eq!(loaded.accent_color, AccentColor::Violet);
        assert_eq!(loaded.thumbnail_size_px, 240);
        assert_eq!(loaded.cache_max_mb, 2048);
        assert_eq!(loaded.slideshow_interval_secs, 7);
        assert_eq!(loaded.viewer_background, ViewerBackground::Checkerboard);
        assert_eq!(loaded.update_channel, UpdateChannel::Beta);

        let _ = std::fs::remove_file(&path);
    }
}
