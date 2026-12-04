use crate::messages::Message;
use crate::theme::{card_container_style, pill_button_style, TiyaTokens};
use iced::widget::{button, column, container, row, rule, scrollable, text, Space};
use iced::{Alignment, Element, Length};
use tiya_metadata::PhotoMetadata;

pub fn render_metadata_panel(
    meta: &PhotoMetadata,
    tokens: TiyaTokens,
) -> Element<'_, Message> {
    let header = row![
        text("Photo Info").size(16),
        Space::new().width(Length::Fill),
        button(text("✕").size(12))
            .padding([3, 8])
            .style(move |_t, s| pill_button_style(tokens, false, s))
            .on_press(Message::ViewerToggleInfo),
    ]
    .align_y(Alignment::Center);

    let res = meta
        .dimensions
        .map(|d| format!("{} × {} px", d.width, d.height))
        .unwrap_or_else(|| "—".to_string());
    let fmt = meta
        .format
        .map(|f| f.display_name().to_string())
        .unwrap_or_else(|| "—".to_string());
    let size_mb = if meta.file_size_bytes >= 1024 * 1024 {
        format!("{:.2} MB", meta.file_size_bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} KB", meta.file_size_bytes as f64 / 1024.0)
    };

    let gps = match (meta.gps_latitude, meta.gps_longitude) {
        (Some(lat), Some(lon)) => format!("{lat:.5}, {lon:.5}"),
        _ => "—".to_string(),
    };

    let rows = column![
        info_row("Filename", &meta.file_name, tokens),
        info_row("Format", &fmt, tokens),
        info_row("Resolution", &res, tokens),
        info_row("File Size", &size_mb, tokens),
        rule::horizontal(1),
        info_row(
            "Camera Make",
            meta.camera_make.as_deref().unwrap_or("—"),
            tokens
        ),
        info_row(
            "Camera Model",
            meta.camera_model.as_deref().unwrap_or("—"),
            tokens
        ),
        info_row(
            "Lens",
            meta.lens_model.as_deref().unwrap_or("—"),
            tokens
        ),
        info_row(
            "ISO",
            &meta.iso.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
            tokens
        ),
        info_row(
            "Aperture",
            &meta
                .aperture_f_number
                .map(|f| format!("f/{f:.1}"))
                .unwrap_or_else(|| "—".into()),
            tokens
        ),
        info_row(
            "Shutter Speed",
            meta.shutter_speed.as_deref().unwrap_or("—"),
            tokens
        ),
        info_row(
            "Focal Length",
            &meta
                .focal_length_mm
                .map(|fl| format!("{fl:.1} mm"))
                .unwrap_or_else(|| "—".into()),
            tokens
        ),
        info_row(
            "Captured",
            meta.capture_date.as_deref().unwrap_or("—"),
            tokens
        ),
        info_row("GPS", &gps, tokens),
    ]
    .spacing(8);

    let mut actions = column![
        row![
            button(text("Copy Info").size(11))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerCopyInfo),
            button(text("Copy Path").size(11))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerCopyPath),
        ]
        .spacing(6),
        row![
            button(text("Explorer").size(11))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerShowInExplorer),
            button(text("Trash").size(11))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerTrashCurrent),
        ]
        .spacing(6),
    ]
    .spacing(6);

    if let (Some(lat), Some(lon)) = (meta.gps_latitude, meta.gps_longitude) {
        actions = actions.push(
            button(text("Open GPS in Google Maps").size(11))
                .padding([6, 12])
                .style(move |_t, s| pill_button_style(tokens, true, s))
                .on_press(Message::ViewerOpenGpsMap(lat, lon)),
        );
    }

    container(
        column![
            header,
            rule::horizontal(1),
            scrollable(rows).height(Length::Fill),
            rule::horizontal(1),
            actions,
        ]
        .spacing(10)
        .padding(16),
    )
    .width(Length::Fixed(290.0))
    .height(Length::Fill)
    .style(move |_t| card_container_style(tokens))
    .into()
}

fn info_row<'a>(label: &'a str, value: &str, tokens: TiyaTokens) -> Element<'a, Message> {
    column![
        text(label).size(11).color(tokens.text_secondary),
        text(value.to_string()).size(13),
    ]
    .spacing(2)
    .into()
}
