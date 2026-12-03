use crate::messages::Message;
use crate::state::{AppState, NavSection};
use crate::theme::{nav_button_style, sidebar_container_style, ThemeMode, TiyaTokens};
use iced::widget::{button, column, container, image as iced_image, row, rule, text, Space};
use iced::{Alignment, ContentFit, Element, Length};

const LOGO_BYTES: &[u8] = include_bytes!("../../assets/logos/tiya-logo.png");

pub fn render_sidebar(state: &AppState, tokens: TiyaTokens) -> Element<'_, Message> {
    let logo_handle = iced_image::Handle::from_bytes(LOGO_BYTES);
    let brand_header = row![
        iced_image(logo_handle)
            .width(Length::Fixed(36.0))
            .height(Length::Fixed(36.0))
            .content_fit(ContentFit::Contain),
        column![
            text("Tiya Photos").size(16),
            text("Tiya Software")
                .size(11)
                .color(tokens.text_secondary),
        ]
        .spacing(1),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut primary_nav = column![].spacing(4);
    for section in [
        NavSection::Home,
        NavSection::Photos,
        NavSection::Folders,
        NavSection::Albums,
        NavSection::Favorites,
        NavSection::RecentlyViewed,
        NavSection::Trash,
    ] {
        let active = state.active_section == section;
        primary_nav = primary_nav.push(
            button(
                row![text(section.label()).size(14)]
                    .padding([6, 10])
                    .width(Length::Fill),
            )
            .width(Length::Fill)
            .style(move |_theme, status| nav_button_style(tokens, active, status))
            .on_press(Message::Navigate(section)),
        );
    }

    let settings_active = state.active_section == NavSection::Settings;
    let next_theme = if state.settings.theme_mode.is_dark() {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    let theme_label = if state.settings.theme_mode.is_dark() {
        "Switch to Light Theme"
    } else {
        "Switch to Dark Theme"
    };

    let footer = column![
        rule::horizontal(1),
        button(
            row![text(NavSection::Settings.label()).size(14)]
                .padding([6, 10])
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .style(move |_theme, status| nav_button_style(tokens, settings_active, status))
        .on_press(Message::Navigate(NavSection::Settings)),
        button(
            row![text(theme_label).size(12).color(tokens.text_secondary)]
                .padding([5, 10])
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .style(move |_theme, status| nav_button_style(tokens, false, status))
        .on_press(Message::SetThemeMode(next_theme)),
    ]
    .spacing(6);

    container(
        column![
            brand_header,
            Space::new().height(16),
            primary_nav,
            Space::new().height(Length::Fill),
            footer,
        ]
        .spacing(4)
        .padding(14),
    )
    .width(Length::Fixed(232.0))
    .height(Length::Fill)
    .style(move |_theme| sidebar_container_style(tokens))
    .into()
}
