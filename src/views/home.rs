use crate::messages::Message;
use crate::state::{AppState, NavSection};
use crate::theme::{card_container_style, pill_button_style, TiyaTokens};
use iced::widget::{button, column, container, image as iced_image, row, text, Space};
use iced::{Alignment, ContentFit, Element, Length};

const LOGO_BYTES: &[u8] = include_bytes!("../../assets/logos/tiya-logo.png");

pub fn render_home(state: &AppState, tokens: TiyaTokens) -> Element<'_, Message> {
    let hero = container(
        row![
            iced_image(iced_image::Handle::from_bytes(LOGO_BYTES))
                .width(Length::Fixed(76.0))
                .height(Length::Fixed(76.0))
                .content_fit(ContentFit::Contain),
            column![
                text("Welcome to Tiya Photos").size(24),
                text("Your photos. Your memories. Your world.")
                    .size(14)
                    .color(tokens.text_secondary),
                Space::new().height(4),
                row![
                    button(text("Open Photo...").size(13))
                        .padding([8, 16])
                        .style(move |_t, s| pill_button_style(tokens, true, s))
                        .on_press(Message::OpenFileDialog),
                    button(text("Browse Photos").size(13))
                        .padding([8, 16])
                        .style(move |_t, s| pill_button_style(tokens, false, s))
                        .on_press(Message::Navigate(NavSection::Photos)),
                    button(text("Open Settings").size(13))
                        .padding([8, 16])
                        .style(move |_t, s| pill_button_style(tokens, false, s))
                        .on_press(Message::Navigate(NavSection::Settings)),
                ]
                .spacing(10),
            ]
            .spacing(6),
        ]
        .spacing(20)
        .align_y(Alignment::Center),
    )
    .padding(24)
    .width(Length::Fill)
    .style(move |_t| card_container_style(tokens));

    let launch_info = match &state.launch_path {
        Some(path) => format!("Launch target: {}", path.display()),
        None => "No launch file passed — ready for folder indexing in Phase 5–7.".to_string(),
    };

    let stats_row = row![
        stat_card(
            "Thumbnail Size",
            &format!("{} px", state.settings.thumbnail_size_px),
            tokens
        ),
        stat_card(
            "Cache Budget",
            &format!("{} MB", state.settings.cache_max_mb),
            tokens
        ),
        stat_card(
            "Theme",
            state.settings.theme_mode.label(),
            tokens
        ),
    ]
    .spacing(16);

    let status_card = container(
        column![
            text("Workspace Status").size(16),
            text(launch_info).size(13).color(tokens.text_secondary),
        ]
        .spacing(6),
    )
    .padding(20)
    .width(Length::Fill)
    .style(move |_t| card_container_style(tokens));

    column![hero, stats_row, status_card]
        .spacing(16)
        .padding([0, 24])
        .into()
}

fn stat_card<'a>(label: &'a str, value: &str, tokens: TiyaTokens) -> Element<'a, Message> {
    container(
        column![
            text(label).size(12).color(tokens.text_secondary),
            text(value.to_string()).size(20),
        ]
        .spacing(4),
    )
    .padding(18)
    .width(Length::Fill)
    .style(move |_t| card_container_style(tokens))
    .into()
}
