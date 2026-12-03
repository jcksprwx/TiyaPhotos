#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Tiya Photos — Native Rust Photo Viewer, Gallery & Organizer.

mod app;
mod components;
mod messages;
mod services;
mod settings;
mod shortcuts;
mod state;
mod theme;
mod views;

use tracing_subscriber::EnvFilter;

const ICON_BYTES: &[u8] = include_bytes!("../assets/logos/tiya-logo.png");

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let launch_args = tiya_windows::LaunchArgs::from_env();
    if launch_args.register_only {
        if let Ok(exe) = std::env::current_exe() {
            let _ = tiya_windows::register_file_associations(&exe);
        }
        return Ok(());
    }
    if launch_args.unregister_only {
        let _ = tiya_windows::unregister_file_associations();
        return Ok(());
    }
    tracing::info!(?launch_args, "Starting Tiya Photos");

    let window_icon = iced::window::icon::from_file_data(ICON_BYTES, None).ok();

    iced::application(
        move || app::TiyaPhotosApp::boot(launch_args.clone()),
        app::TiyaPhotosApp::update,
        app::TiyaPhotosApp::view,
    )
    .title("Tiya Photos")
    .theme(app::TiyaPhotosApp::theme)
    .style(app::TiyaPhotosApp::style)
    .subscription(app::TiyaPhotosApp::subscription)
    .window(iced::window::Settings {
        size: iced::Size::new(1280.0, 820.0),
        decorations: false,
        transparent: true,
        icon: window_icon,
        ..Default::default()
    })
    .run()
}
