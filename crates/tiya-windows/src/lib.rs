//! Isolated Windows 10/11 platform integration (Open With, file associations, dialogs, multi-monitor).

pub mod associations;
pub mod backdrop;
pub mod monitors;

pub use associations::{
    format_open_command, register_file_associations, unregister_file_associations,
    REGISTERED_EXTENSIONS,
};
pub use backdrop::{
    capture_blurred_backdrop, fit_window_to_work_area, restore_windowed_bounds,
};
pub use monitors::{is_windows_dark_mode, list_monitors, MonitorInfo};

use std::path::PathBuf;

/// Launch arguments parsed on startup (e.g. from Explorer "Open With" or double-click).
#[derive(Debug, Clone, Default)]
pub struct LaunchArgs {
    pub initial_path: Option<PathBuf>,
    pub register_only: bool,
    pub unregister_only: bool,
}

impl LaunchArgs {
    pub fn from_env() -> Self {
        let arg = std::env::args_os().nth(1);
        match arg.as_deref().and_then(|s| s.to_str()) {
            Some("--register") => Self {
                register_only: true,
                ..Default::default()
            },
            Some("--unregister") => Self {
                unregister_only: true,
                ..Default::default()
            },
            _ => Self {
                initial_path: arg.map(PathBuf::from),
                ..Default::default()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn launch_args_default_is_none() {
        let args = LaunchArgs::default();
        assert!(args.initial_path.is_none());
    }

    #[test]
    fn open_command_quotes_exe_and_arg() {
        let cmd = format_open_command(Path::new("C:\\Program Files\\Tiya Photos\\TiyaPhotos.exe"));
        assert_eq!(
            cmd,
            "\"C:\\Program Files\\Tiya Photos\\TiyaPhotos.exe\" \"%1\""
        );
        assert!(REGISTERED_EXTENSIONS.contains(&".arw"));
        assert!(REGISTERED_EXTENSIONS.contains(&".jpg"));
        assert!(REGISTERED_EXTENSIONS.contains(&".heic"));
        assert!(REGISTERED_EXTENSIONS.contains(&".heif"));
        assert!(REGISTERED_EXTENSIONS.contains(&".avif"));
    }

    #[test]
    fn windows_monitor_and_theme_queries_succeed() {
        let _dark = is_windows_dark_mode();
        let monitors = list_monitors();
        // On Windows desktop/CI runners at least 0+ monitors returned without panic
        assert!(monitors.len() < 64);
    }
}
