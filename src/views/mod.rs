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
use iced::widget::{button, column, container, mouse_area, row, rule, stack, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length};
use tiya_viewer::ease_out_cubic;

pub fn render_shell(state: &AppState) -> Element<'_, Message> {
    let tokens = TiyaTokens::from_mode(state.settings.theme_mode, state.settings.accent_color);

    let titlebar = render_custom_titlebar(tokens);

    let shell: Element<'_, Message> = if state.in_editor {
        column![titlebar, editor::render_editor(state, tokens)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else if state.in_viewer {
        return viewer::render_viewer(state, tokens);
    } else {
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

        let body_el: Element<'_, Message> = if state.section_anim_progress < 1.0 {
            let fade_alpha = 0.35 * (1.0 - ease_out_cubic(state.section_anim_progress)).clamp(0.0, 1.0);
            let veil = container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_t| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.027, 0.035, 0.063, fade_alpha,
                    ))),
                    ..Default::default()
                });
            stack![body, veil]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            body
        };

        let main_area = container(column![header, rule::horizontal(1), body_el].spacing(12))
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
    };

    if state.app_open_progress < 1.0 {
        let veil_alpha = (1.0 - ease_out_cubic(state.app_open_progress)).clamp(0.0, 1.0);
        if veil_alpha > 0.005 {
            let veil = container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_t| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.027, 0.035, 0.063, veil_alpha,
                    ))),
                    ..Default::default()
                });
            return stack![shell, veil]
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        }
    }

    shell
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
