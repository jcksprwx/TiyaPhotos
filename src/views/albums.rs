use crate::messages::Message;
use crate::state::AppState;
use crate::theme::{card_container_style, pill_button_style, search_input_style, TiyaTokens};
use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};

pub fn render_albums(state: &AppState, tokens: TiyaTokens) -> Element<'_, Message> {
    let create_bar = container(
        row![
            text_input("New album name...", &state.new_album_name)
                .on_input(Message::NewAlbumNameChanged)
                .padding([8, 12])
                .width(Length::Fixed(260.0))
                .style(move |_t, s| search_input_style(tokens, s)),
            button(text("Create Album").size(13))
                .padding([8, 16])
                .style(move |_t, s| pill_button_style(tokens, true, s))
                .on_press(Message::CreateAlbum),
            Space::new().width(Length::Fill),
            button(text("Find Duplicates").size(13))
                .padding([8, 14])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ScanDuplicates),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding(16)
    .width(Length::Fill)
    .style(move |_t| card_container_style(tokens));

    let mut album_list = column![].spacing(10);
    if state.albums.is_empty() {
        album_list = album_list.push(
            container(
                text("No albums yet. Create an album above to organize your photos.")
                    .size(13)
                    .color(tokens.text_secondary),
            )
            .padding(20)
            .width(Length::Fill)
            .style(move |_t| card_container_style(tokens)),
        );
    } else {
        for album in &state.albums {
            let mut card_row = row![
                column![
                    text(&album.name).size(16),
                    text(format!("{} photos", album.photo_count))
                        .size(12)
                        .color(tokens.text_secondary),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
            ]
            .align_y(Alignment::Center);

            if !state.selection.selected.is_empty() {
                card_row = card_row.push(
                    button(text(format!("Add {} selected", state.selection.selected.len())).size(12))
                        .padding([6, 12])
                        .style(move |_t, s| pill_button_style(tokens, true, s))
                        .on_press(Message::AddSelectedToAlbum(album.id)),
                );
            }

            album_list = album_list.push(
                container(card_row)
                    .padding(16)
                    .width(Length::Fill)
                    .style(move |_t| card_container_style(tokens)),
            );
        }
    }

    if !state.duplicate_groups.is_empty() {
        album_list = album_list.push(
            container(
                column![
                    text(format!(
                        "Duplicate Detection: {} duplicate group(s) found",
                        state.duplicate_groups.len()
                    ))
                    .size(15),
                    text(
                        state
                            .duplicate_groups
                            .iter()
                            .take(5)
                            .map(|g| format!(
                                "• {} identical files ({})",
                                g.len(),
                                g[0].file_name().unwrap_or_default().to_string_lossy()
                            ))
                            .collect::<Vec<_>>()
                            .join("\n")
                    )
                    .size(12)
                    .color(tokens.text_secondary),
                ]
                .spacing(6),
            )
            .padding(16)
            .width(Length::Fill)
            .style(move |_t| card_container_style(tokens)),
        );
    }

    scrollable(
        column![create_bar, album_list]
            .spacing(14)
            .padding([0, 24]),
    )
    .height(Length::Fill)
    .into()
}
