use crate::messages::Message;
use crate::state::AppState;
use crate::theme::TiyaTokens;
use iced::border::Radius;
use iced::widget::{button, container, image as iced_image, row, text};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

pub fn render_filmstrip(state: &AppState, tokens: TiyaTokens) -> Element<'_, Message> {
    let session = &state.viewer_session;
    let mut strip = row![].spacing(6).align_y(Alignment::Center);
    let start = session.current_index.saturating_sub(6);
    let end = (session.current_index + 7).min(session.items.len());

    for idx in start..end {
        let path = &session.items[idx];
        let active = idx == session.current_index;

        let thumb_content: Element<'_, Message> =
            if let Some(handle) = state.thumbnails.get(path) {
                iced_image(handle.clone())
                    .width(Length::Fixed(42.0))
                    .height(Length::Fixed(42.0))
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("IMG")
                    .to_ascii_uppercase();
                container(text(ext).size(9).color(tokens.text_secondary))
                    .center_x(Length::Fixed(42.0))
                    .center_y(Length::Fixed(42.0))
                    .into()
            };

        strip = strip.push(
            button(thumb_content)
                .padding(2)
                .width(Length::Fixed(46.0))
                .height(Length::Fixed(46.0))
                .style(move |_t, status| {
                    let border_color = if active {
                        tokens.accent
                    } else if matches!(status, button::Status::Hovered) {
                        Color::from_rgba8(255, 255, 255, 0.45)
                    } else {
                        Color::from_rgba8(255, 255, 255, 0.14)
                    };
                    button::Style {
                        background: Some(Background::Color(Color::from_rgba8(14, 17, 26, 0.8))),
                        text_color: Color::WHITE,
                        border: Border {
                            color: border_color,
                            width: if active { 2.0 } else { 1.0 },
                            radius: Radius::from(8.0),
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::ViewerSelectIndex(idx)),
        );
    }

    container(strip)
        .padding([4, 10])
        .style(|_t| container::Style {
            background: Some(Background::Color(Color::from_rgba8(10, 12, 18, 0.78))),
            border: Border {
                color: Color::from_rgba8(255, 255, 255, 0.10),
                width: 1.0,
                radius: Radius::from(12.0),
            },
            ..Default::default()
        })
        .into()
}
