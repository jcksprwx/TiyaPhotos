use crate::messages::Message;
use crate::state::AppState;
use crate::theme::TiyaTokens;
use iced::border::Radius;
use iced::widget::{button, container, image as iced_image, row, text, tooltip, Space};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Vector};

pub fn render_filmstrip(
    state: &AppState,
    tokens: TiyaTokens,
    hud_progress: f32,
) -> Element<'_, Message> {
    let session = &state.viewer_session;
    let mut strip = row![].spacing(4).align_y(Alignment::Center);
    let len = session.items.len();
    let center = if len == 0 {
        0
    } else {
        session.current_index.min(len - 1)
    };
    let half: isize = 14;

    let dock_alpha = 0.16 + 0.72 * hud_progress;
    let dock_border_alpha = 0.06 + 0.10 * hud_progress;
    let item_bg_alpha = 0.22 + 0.64 * hud_progress;
    let item_border_alpha = 0.08 + 0.08 * hud_progress;

    let active_px = state.settings.filmstrip_thumb_size_px.clamp(32, 100) as f32;
    let neighbor_px = (active_px * 0.76).round().max(26.0);
    let spacer_px = neighbor_px + 4.0;

    for rel in -half..=half {
        let target = center as isize + rel;
        if target < 0 || target >= len as isize {
            strip = strip.push(
                Space::new()
                    .width(Length::Fixed(spacer_px))
                    .height(Length::Fixed(spacer_px)),
            );
            continue;
        }
        let idx = target as usize;
        let path = &session.items[idx];
        let active = idx == center;
        let thumb_px = if active { active_px } else { neighbor_px };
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
            } else if active {
                if let Some(active_handle) = &state.active_image_handle {
                    iced_image(active_handle.clone())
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
                    container(text(ext).size(8).color(tokens.text_secondary))
                        .center_x(Length::Fixed(thumb_px))
                        .center_y(Length::Fixed(thumb_px))
                        .into()
                }
            } else {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("IMG")
                    .to_ascii_uppercase();
                container(text(ext).size(8).color(tokens.text_secondary))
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
                    Color {
                        a: 0.65 + 0.35 * hud_progress,
                        ..tokens.accent
                    }
                } else if is_hovered {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.80)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, item_border_alpha)
                };
                let shadow = if active || is_hovered {
                    Shadow {
                        color: if active {
                            Color {
                                a: 0.45 * (0.4 + 0.6 * hud_progress),
                                ..tokens.accent
                            }
                        } else {
                            Color::from_rgba8(0, 0, 0, 0.45)
                        },
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 8.0,
                    }
                } else {
                    Shadow::default()
                };
                button::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.055,
                        0.067,
                        0.102,
                        if is_hovered { 0.90 } else { item_bg_alpha },
                    ))),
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
                        radius: Radius::from(8.0),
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

    container(
        container(strip)
            .width(Length::Shrink)
            .center_x(Length::Fill),
    )
    .width(Length::Fill)
    .padding([5, 10])
    .style(move |_t| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.047,
            0.055,
            0.086,
            dock_alpha,
        ))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, dock_border_alpha),
            width: 1.0,
            radius: Radius::from(14.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45 * hud_progress),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    })
    .into()
}
