use crate::messages::Message;
use crate::theme::{pill_button_style, TiyaTokens};
use iced::widget::{button, container, row, scrollable, text};
use iced::{Element, Length};
use tiya_viewer::ViewerSession;

pub fn render_filmstrip(session: &ViewerSession, tokens: TiyaTokens) -> Element<'_, Message> {
    let mut strip = row![].spacing(6).padding([6, 12]);
    let start = session.current_index.saturating_sub(15);
    let end = (session.current_index + 16).min(session.items.len());

    for idx in start..end {
        let path = &session.items[idx];
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image");
        let active = idx == session.current_index;
        strip = strip.push(
            button(text(name).size(11))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, active, s))
                .on_press(Message::ViewerSelectIndex(idx)),
        );
    }

    container(
        scrollable(strip)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ))
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(48.0))
    .into()
}
