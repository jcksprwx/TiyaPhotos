use crate::messages::Message;
use crate::state::{AppState, NavSection};
use crate::theme::{pill_button_style, search_input_style, TiyaTokens};
use iced::widget::{button, column, container, row, text, text_input, Space};
use iced::{Alignment, Element, Length};
use tiya_gallery::{SortBy, SortOrder};

pub fn render_topbar(state: &AppState, tokens: TiyaTokens) -> Element<'_, Message> {
    let title_block = column![
        text(state.active_section.label()).size(22),
        text(state.active_section.subtitle())
            .size(12)
            .color(tokens.text_secondary),
    ]
    .spacing(2);

    let mut right_controls = row![].spacing(8).align_y(Alignment::Center);

    if state.active_section != NavSection::Settings {
        let search = text_input("Search filename or metadata...", &state.search_query)
            .on_input(Message::SearchChanged)
            .padding([7, 12])
            .width(Length::Fixed(250.0))
            .style(move |_theme, status| search_input_style(tokens, status));

        let next_sort = match state.sort_by {
            SortBy::DateModified => SortBy::Name,
            SortBy::Name => SortBy::FileSize,
            SortBy::FileSize => SortBy::Resolution,
            SortBy::Resolution => SortBy::DateModified,
        };
        let sort_label = match state.sort_by {
            SortBy::DateModified => "Sort: Date",
            SortBy::Name => "Sort: Name",
            SortBy::FileSize => "Sort: Size",
            SortBy::Resolution => "Sort: Resolution",
        };
        let order_label = match state.sort_order {
            SortOrder::Descending => "Desc",
            SortOrder::Ascending => "Asc",
        };

        right_controls = right_controls
            .push(
                button(text("Open Folder...").size(12))
                    .padding([7, 12])
                    .style(move |_theme, status| pill_button_style(tokens, false, status))
                    .on_press(Message::OpenFolderDialog),
            )
            .push(
                button(text("Open Photo...").size(12))
                    .padding([7, 12])
                    .style(move |_theme, status| pill_button_style(tokens, true, status))
                    .on_press(Message::OpenFileDialog),
            )
            .push(search)
            .push(
                button(text(sort_label).size(12))
                    .padding([7, 12])
                    .style(move |_theme, status| pill_button_style(tokens, false, status))
                    .on_press(Message::SortChanged(next_sort)),
            )
            .push(
                button(text(order_label).size(12))
                    .padding([7, 10])
                    .style(move |_theme, status| pill_button_style(tokens, false, status))
                    .on_press(Message::ToggleSortOrder),
            );
    }

    container(
        row![title_block, Space::new().width(Length::Fill), right_controls]
            .align_y(Alignment::Center)
            .padding([16, 24]),
    )
    .width(Length::Fill)
    .into()
}
