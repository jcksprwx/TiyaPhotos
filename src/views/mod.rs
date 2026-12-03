pub mod albums;
pub mod editor;
pub mod gallery;
pub mod home;
pub mod settings;
pub mod viewer;

use crate::components::{sidebar, topbar};
use crate::messages::Message;
use crate::state::{AppState, NavSection};
use crate::theme::TiyaTokens;
use iced::widget::{button, column, container, mouse_area, row, rule, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length};

pub fn render_shell(state: &AppState) -> Element<'_, Message> {
    let tokens = TiyaTokens::from_mode(state.settings.theme_mode, state.settings.accent_color);

    let titlebar = render_custom_titlebar(tokens);

    if state.in_editor {
        return column![titlebar, editor::render_editor(state, tokens)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }

    if state.in_viewer {
        return viewer::render_viewer(state, tokens);
    }

    let nav = sidebar::render_sidebar(state, tokens);
    let header = topbar::render_topbar(state, tokens);

    let body = match state.active_section {
        NavSection::Home => home::render_home(state, tokens),
        NavSection::Settings => settings::render_settings(state, tokens),
        NavSection::Albums => albums::render_albums(state, tokens),
        NavSection::Photos
        | NavSection::Folders
        | NavSection::Favorites
        | NavSection::RecentlyViewed
        | NavSection::Trash => gallery::render_gallery(state.active_section, state, tokens),
    };

    let main_area = container(column![header, rule::horizontal(1), body].spacing(12))
        .width(Length::Fill)
        .height(Length::Fill);

    column![
        titlebar,
        row![nav, main_area]
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn render_custom_titlebar(tokens: TiyaTokens) -> Element<'static, Message> {
    let drag_region = mouse_area(
        row![
            text("Tiya Photos").size(12).color(tokens.text_secondary),
            Space::new().width(Length::Fill),
        ]
        .padding([0, 14])
        .width(Length::Fill)
        .height(Length::Fixed(34.0))
        .align_y(Alignment::Center),
    )
    .on_press(Message::WindowDrag);

    let controls = row![
        title_btn("—", tokens, false, Message::WindowMinimize),
        title_btn("□", tokens, false, Message::WindowToggleMaximize),
        title_btn("✕", tokens, true, Message::WindowClose),
    ]
    .align_y(Alignment::Center);

    container(row![drag_region, controls].align_y(Alignment::Center))
        .width(Length::Fill)
        .height(Length::Fixed(34.0))
        .style(move |_t| container::Style {
            background: Some(Background::Color(tokens.bg_sidebar)),
            border: Border {
                color: tokens.border_subtle,
                width: 1.0,
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}

fn title_btn<'a>(
    label: &'a str,
    tokens: TiyaTokens,
    is_close: bool,
    msg: Message,
) -> Element<'a, Message> {
    button(text(label).size(12))
        .padding([6, 14])
        .style(move |_t, status| {
            let bg = if matches!(status, button::Status::Hovered) {
                if is_close {
                    Color::from_rgb8(0xE1, 0x1D, 0x48)
                } else {
                    tokens.bg_elevated
                }
            } else {
                Color::TRANSPARENT
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: tokens.text_primary,
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
}
