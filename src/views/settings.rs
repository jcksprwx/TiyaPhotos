use crate::messages::Message;
use crate::services::updater::CURRENT_VERSION;
use crate::settings::UpdateChannel;
use crate::state::AppState;
use crate::theme::{card_container_style, pill_button_style, AccentColor, ThemeMode, TiyaTokens};
use iced::widget::{button, column, container, row, scrollable, slider, text, Space};
use iced::{Alignment, Element, Length};
use tiya_viewer::ViewerBackground;

pub fn render_settings(state: &AppState, tokens: TiyaTokens) -> Element<'_, Message> {
    let s = &state.settings;

    let mut theme_buttons = row![].spacing(8);
    for mode in ThemeMode::ALL {
        let selected = s.theme_mode == mode;
        theme_buttons = theme_buttons.push(
            button(text(mode.label()).size(13))
                .padding([7, 14])
                .style(move |_t, st| pill_button_style(tokens, selected, st))
                .on_press(Message::SetThemeMode(mode)),
        );
    }

    let mut accent_buttons = row![].spacing(8);
    for accent in AccentColor::ALL {
        let selected = s.accent_color == accent;
        accent_buttons = accent_buttons.push(
            button(text(accent.label()).size(13))
                .padding([7, 14])
                .style(move |_t, st| pill_button_style(tokens, selected, st))
                .on_press(Message::SetAccentColor(accent)),
        );
    }

    let bg_options = [
        (ViewerBackground::DarkBlur, "Dark Blur"),
        (ViewerBackground::Obsidian, "Obsidian"),
        (ViewerBackground::Checkerboard, "Checkerboard"),
        (ViewerBackground::Slate, "Slate"),
        (ViewerBackground::LightPaper, "Light Paper"),
    ];
    let mut bg_buttons = row![].spacing(8);
    for (bg, label) in bg_options {
        let selected = s.viewer_background == bg;
        bg_buttons = bg_buttons.push(
            button(text(label).size(13))
                .padding([7, 14])
                .style(move |_t, st| pill_button_style(tokens, selected, st))
                .on_press(Message::SetViewerBackground(bg)),
        );
    }

    let appearance_card = container(
        column![
            text("Appearance").size(17),
            text("Theme Mode").size(13).color(tokens.text_secondary),
            theme_buttons,
            Space::new().height(6),
            text("Accent Color").size(13).color(tokens.text_secondary),
            accent_buttons,
            Space::new().height(6),
            text("Viewer Background").size(13).color(tokens.text_secondary),
            bg_buttons,
        ]
        .spacing(8),
    )
    .padding(20)
    .width(Length::Fill)
    .style(move |_t| card_container_style(tokens));

    let performance_card = container(
        column![
            text("Gallery & Performance").size(17),
            row![
                text(format!("Thumbnail Size: {} px", s.thumbnail_size_px)).size(13),
                Space::new().width(Length::Fill),
                slider(96..=360, s.thumbnail_size_px, Message::SetThumbnailSize)
                    .width(Length::Fixed(240.0)),
            ]
            .align_y(Alignment::Center),
            row![
                text(format!("RAM Cache Budget: {} MB", s.cache_max_mb)).size(13),
                Space::new().width(Length::Fill),
                slider(128..=8192, s.cache_max_mb as u32, |v| {
                    Message::SetCacheMaxMb(v as u64)
                })
                .width(Length::Fixed(240.0)),
            ]
            .align_y(Alignment::Center),
            row![
                text(format!("Viewer Screen Fit: {}%", s.viewer_screen_fit_percent)).size(13),
                Space::new().width(Length::Fill),
                slider(50..=100, s.viewer_screen_fit_percent, Message::SetViewerScreenFit)
                    .width(Length::Fixed(240.0)),
            ]
            .align_y(Alignment::Center),
            row![
                text(format!("Filmstrip Tile Size: {} px", s.filmstrip_thumb_size_px)).size(13),
                Space::new().width(Length::Fill),
                slider(32..=100, s.filmstrip_thumb_size_px, Message::SetFilmstripThumbSize)
                    .width(Length::Fixed(240.0)),
            ]
            .align_y(Alignment::Center),
            row![
                text(format!("Slideshow Interval: {} s", s.slideshow_interval_secs)).size(13),
                Space::new().width(Length::Fill),
                slider(1..=30, s.slideshow_interval_secs as u32, |v| {
                    Message::SetSlideshowInterval(v as u64)
                })
                .width(Length::Fixed(240.0)),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fill)
    .style(move |_t| card_container_style(tokens));

    let cache_mb = state.disk_cache_bytes as f64 / (1024.0 * 1024.0);
    let monitor_count = tiya_windows::list_monitors().len();
    let mut windows_col = column![
        text("Windows 10/11 Integration").size(17),
        text(format!(
            "Detected Displays: {monitor_count} • Supports Open With, Default Apps, Explorer Context Menu, and Drag & Drop."
        ))
        .size(12)
        .color(tokens.text_secondary),
        row![
            button(text("Register File Associations & Context Menu").size(12))
                .padding([7, 14])
                .style(move |_t, st| pill_button_style(tokens, true, st))
                .on_press(Message::RegisterWindowsAssociations),
            button(text("Unregister").size(12))
                .padding([7, 14])
                .style(move |_t, st| pill_button_style(tokens, false, st))
                .on_press(Message::UnregisterWindowsAssociations),
        ]
        .spacing(8),
    ]
    .spacing(10);

    if let Some(status) = &state.windows_status {
        windows_col = windows_col.push(text(status).size(12).color(tokens.accent));
    }

    let windows_card = container(windows_col)
        .padding(20)
        .width(Length::Fill)
        .style(move |_t| card_container_style(tokens));

    let channel_row = row![
        text("Update Channel:").size(12).color(tokens.text_secondary),
        button(text("Stable").size(12))
            .padding([6, 12])
            .style(move |_t, st| pill_button_style(tokens, s.update_channel == UpdateChannel::Stable, st))
            .on_press(Message::SetUpdateChannel(UpdateChannel::Stable)),
        button(text("Beta").size(12))
            .padding([6, 12])
            .style(move |_t, st| pill_button_style(tokens, s.update_channel == UpdateChannel::Beta, st))
            .on_press(Message::SetUpdateChannel(UpdateChannel::Beta)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut update_row = row![
        button(
            text(if state.is_checking_update {
                "Checking..."
            } else {
                "Check for Updates"
            })
            .size(12),
        )
        .padding([7, 14])
        .style(move |_t, st| pill_button_style(tokens, false, st))
        .on_press_maybe((!state.is_checking_update && !state.is_downloading_update).then_some(Message::CheckForUpdates)),
    ]
    .spacing(8);

    if let Some(info) = &state.available_update {
        let tag_label = if info.is_prerelease {
            format!("{} (Beta)", info.latest_version)
        } else {
            info.latest_version.clone()
        };
        update_row = update_row.push(
            button(
                text(if state.is_downloading_update {
                    "Downloading & Restarting...".to_string()
                } else {
                    format!("Update & Restart ({tag_label})")
                })
                .size(12),
            )
            .padding([7, 14])
            .style(move |_t, st| pill_button_style(tokens, true, st))
            .on_press_maybe((!state.is_downloading_update).then_some(Message::DownloadAndInstallUpdate)),
        );
    }

    let mut update_col = column![
        text("Software Updates & About").size(17),
        text(format!(
            "Tiya Photos v{CURRENT_VERSION} • Created by Rituraj • GitHub Releases Auto-Update"
        ))
        .size(12)
        .color(tokens.text_secondary),
        channel_row,
        update_row,
    ]
    .spacing(10);

    if let Some(status) = &state.update_status {
        update_col = update_col.push(text(status).size(12).color(tokens.accent));
    }

    let update_card = container(update_col)
        .padding(20)
        .width(Length::Fill)
        .style(move |_t| card_container_style(tokens));

    let reset_row = row![
        text(format!("Disk Thumbnail Cache: {cache_mb:.2} MB"))
            .size(13)
            .color(tokens.text_secondary),
        button(text("Clear Disk Cache").size(13))
            .padding([8, 14])
            .style(move |_t, st| pill_button_style(tokens, false, st))
            .on_press(Message::ClearDiskCache),
        Space::new().width(Length::Fill),
        button(text("Reset to Defaults").size(13))
            .padding([8, 16])
            .style(move |_t, st| pill_button_style(tokens, false, st))
            .on_press(Message::ResetSettings),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    scrollable(
        column![
            appearance_card,
            performance_card,
            windows_card,
            update_card,
            reset_row
        ]
        .spacing(16)
        .padding([0, 24]),
    )
    .height(Length::Fill)
    .into()
}
