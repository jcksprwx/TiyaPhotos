//! Persistent user settings for Tiya Photos.

use crate::theme::{AccentColor, ThemeMode};
use serde::{Deserialize, Serialize};
use tiya_viewer::ViewerBackground;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSettings {
    pub theme_mode: ThemeMode,
    pub accent_color: AccentColor,
    pub thumbnail_size_px: u32,
    pub cache_max_mb: u64,
    pub slideshow_interval_secs: u64,
    pub viewer_background: ViewerBackground,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            accent_color: AccentColor::Indigo,
            thumbnail_size_px: 180,
            cache_max_mb: 1024,
            slideshow_interval_secs: 4,
            viewer_background: ViewerBackground::Obsidian,
        }
    }
}
