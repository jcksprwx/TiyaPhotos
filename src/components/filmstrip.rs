use crate::messages::Message;
use crate::state::AppState;
use crate::theme::TiyaTokens;
use iced::border::Radius;
use iced::widget::{button, container, image as iced_image, row, text, tooltip};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Vector};

pub fn render_filmstrip(state: &AppState, tokens: TiyaTokens) -> Element<'_, Message> {
    let session = &state.viewer_session;
    let mut strip = row![].spacing(6).align_y(Alignment::Center);
    let start = session.current_index.saturating_sub(8);
    let end = (session.current_index + 9).min(session.items.len());

    for idx in start..end {
        let path = &session.items[idx];
        let active = idx == session.current_index;
        let thumb_px = if active { 52.0 } else { 44.0 };
        let btn_px = thumb_px + 4.0;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Photo");

        let thumb_content: Element<'_, Message> =
            if let Some(handle) = state.thumbnails.get(path) {
                iced_image(handle.clone())
                    .width(Length::Fixed(thumb_px))
                    .height(Length::Fixed(thumb_px))
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("IMG")
                    .to_ascii_uppercase();
                container(text(ext).size(9).color(tokens.text_secondary))
                    .center_x(Length::Fixed(thumb_px))
                    .center_y(Length::Fixed(thumb_px))
                    .into()
            };

        let thumb_btn = button(thumb_content)
            .padding(2)
            .width(Length::Fixed(btn_px))
            .height(Length::Fixed(btn_px))
            .style(move |_t, status| {
                let is_hovered = matches!(status, button::Status::Hovered);
                let border_color = if active {
                    tokens.accent
                } else if is_hovered {
                    Color::from_rgba8(255, 255, 255, 0.72)
                } else {
                    Color::from_rgba8(255, 255, 255, 0.14)
                };
                let shadow = if active || is_hovered {
                    Shadow {
                        color: if active {
                            Color {
                                a: 0.45,
                                ..tokens.accent
                            }
                        } else {
                            Color::from_rgba8(0, 0, 0, 0.45)
                        },
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 10.0,
                    }
                } else {
                    Shadow::default()
                };
                button::Style {
                    background: Some(Background::Color(Color::from_rgba8(14, 17, 26, 0.86))),
                    text_color: Color::WHITE,
                    border: Border {
                        color: border_color,
                        width: if active {
                            2.0
                        } else if is_hovered {
                            1.5
                        } else {
                            1.0
                        },
                        radius: Radius::from(10.0),
                    },
                    shadow,
                    ..Default::default()
                }
            })
            .on_press(Message::ViewerSelectIndex(idx));

        let tip = container(text(name).size(11).color(Color::from_rgb8(0xF8, 0xFA, 0xFC)))
            .padding([4, 9])
            .style(move |_t| container::Style {
                background: Some(Background::Color(Color::from_rgba8(12, 15, 24, 0.94))),
                border: Border {
                    color: Color {
                        a: 0.45,
                        ..tokens.accent
                    },
                    width: 1.0,
                    radius: Radius::from(7.0),
                },
                ..Default::default()
            });

        strip = strip.push(
            tooltip(thumb_btn, tip, tooltip::Position::Top)
                .gap(6)
                .delay(iced::time::Duration::from_millis(120)),
        );
    }

    container(strip)
        .padding([6, 12])
        .style(|_t| container::Style {
            background: Some(Background::Color(Color::from_rgba8(12, 14, 22, 0.86))),
            border: Border {
                color: Color::from_rgba8(255, 255, 255, 0.14),
                width: 1.0,
                radius: Radius::from(16.0),
            },
            shadow: Shadow {
                color: Color::from_rgba8(0, 0, 0, 0.45),
                offset: Vector::new(0.0, 8.0),
                blur_radius: 24.0,
            },
            ..Default::default()
        })
        .into()
}
