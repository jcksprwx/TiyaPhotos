use crate::messages::Message;
use crate::state::{AppState, NavSection};
use crate::theme::{card_container_style, pill_button_style, TiyaTokens};
use iced::border::Radius;
use iced::widget::{button, column, container, image as iced_image, row, scrollable, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length};
use tiya_gallery::{filter_and_sort, visible_range, GalleryFilter};

pub fn render_gallery(
    section: NavSection,
    state: &AppState,
    tokens: TiyaTokens,
) -> Element<'_, Message> {
    let filter = match section {
        NavSection::Favorites => GalleryFilter::FavoritesOnly,
        NavSection::Trash => GalleryFilter::TrashedOnly,
        NavSection::Folders => match &state.active_folder {
            Some(dir) => GalleryFilter::Folder(dir.clone()),
            None => GalleryFilter::ActiveLibrary,
        },
        _ => GalleryFilter::ActiveLibrary,
    };

    let items_source = if section == NavSection::RecentlyViewed {
        &state.recent_items
    } else {
        &state.library_items
    };

    let indices = filter_and_sort(
        items_source,
        &filter,
        &state.search_query,
        state.sort_by,
        state.sort_order,
    );

    if state.is_scanning {
        return container(
            column![
                text("Scanning folder...").size(18),
                text("Indexing images in the background without blocking the UI.")
                    .size(13)
                    .color(tokens.text_secondary),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }

    if indices.is_empty() {
        let empty_msg = match section {
            NavSection::Favorites => "No favorite photos yet. Select photos and mark them Favorite.",
            NavSection::Trash => "Trash is empty.",
            _ => "No photos indexed yet. Click \"Open Folder...\" to scan a photo directory.",
        };
        return container(
            column![
                text(section.label()).size(18),
                text(empty_msg).size(13).color(tokens.text_secondary),
                row![
                    button(text("Open Folder...").size(13))
                        .padding([8, 16])
                        .style(move |_t, s| pill_button_style(tokens, true, s))
                        .on_press(Message::OpenFolderDialog),
                    button(text("Open Single Photo...").size(13))
                        .padding([8, 16])
                        .style(move |_t, s| pill_button_style(tokens, false, s))
                        .on_press(Message::OpenFileDialog),
                ]
                .spacing(10),
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .padding(32)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }

    let thumb_px = state.settings.thumbnail_size_px as f32;
    let cell_w = thumb_px + 20.0;
    let cell_h = thumb_px + 48.0;
    let columns = 5usize;
    let total_items = indices.len();
    let total_rows = total_items.div_ceil(columns);

    let vis = visible_range(
        state.gallery_scroll_y,
        760.0,
        cell_h + 12.0,
        columns,
        total_items,
        2,
    );

    let top_spacer_rows = vis.start / columns;
    let bottom_spacer_rows = total_rows.saturating_sub(vis.end.div_ceil(columns));

    let mut grid_col = column![].spacing(12);
    if top_spacer_rows > 0 {
        grid_col = grid_col.push(Space::new().height(top_spacer_rows as f32 * (cell_h + 12.0)));
    }

    let visible_slice = &indices[vis.clone()];
    for (row_offset, chunk) in visible_slice.chunks(columns).enumerate() {
        let mut row_widget = row![].spacing(12);
        for (col_idx, &item_idx) in chunk.iter().enumerate() {
            let item = &items_source[item_idx];
            let display_idx = vis.start + row_offset * columns + col_idx;
            let is_selected = state.selection.selected.contains(&item.path);

            let thumb_area: Element<'_, Message> =
                if let Some(handle) = state.thumbnails.get(&item.path) {
                    iced_image(handle.clone())
                        .width(Length::Fixed(thumb_px))
                        .height(Length::Fixed(thumb_px))
                        .content_fit(iced::ContentFit::Cover)
                        .into()
                } else {
                    container(
                        text(item.format.display_name())
                            .size(11)
                            .color(tokens.text_secondary),
                    )
                    .width(Length::Fixed(thumb_px))
                    .height(Length::Fixed(thumb_px))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .into()
                };

            let fav_badge = if item.is_favorite { "★ " } else { "" };
            let title = format!("{fav_badge}{}", item.file_name);

            let card_content = column![
                thumb_area,
                row![
                    text(title).size(12),
                    Space::new().width(Length::Fill),
                    button(text(if is_selected { "✓" } else { "+" }).size(10))
                        .padding([2, 6])
                        .style(move |_t, s| pill_button_style(tokens, is_selected, s))
                        .on_press(Message::GalleryToggleSelect(display_idx, item.path.clone())),
                    button(text("View").size(10))
                        .padding([2, 6])
                        .style(move |_t, s| pill_button_style(tokens, false, s))
                        .on_press(Message::GalleryOpenViewer(item.path.clone())),
                ]
                .spacing(4)
                .align_y(Alignment::Center)
                .width(Length::Fixed(thumb_px)),
            ]
            .spacing(6);

            let path_for_select = item.path.clone();
            let card_btn = button(card_content)
                .padding(8)
                .width(Length::Fixed(cell_w))
                .style(move |_t, status| {
                    let border_color = if is_selected {
                        tokens.accent
                    } else if matches!(status, button::Status::Hovered) {
                        Color {
                            a: 0.45,
                            ..tokens.accent
                        }
                    } else {
                        tokens.border_subtle
                    };
                    button::Style {
                        background: Some(Background::Color(if is_selected {
                            tokens.accent_soft
                        } else {
                            tokens.bg_surface
                        })),
                        text_color: tokens.text_primary,
                        border: Border {
                            color: border_color,
                            width: if is_selected { 2.0 } else { 1.0 },
                            radius: Radius::from(10.0),
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::GallerySelectItem(display_idx, path_for_select));

            row_widget = row_widget.push(card_btn);
        }
        grid_col = grid_col.push(row_widget);
    }

    if bottom_spacer_rows > 0 {
        grid_col =
            grid_col.push(Space::new().height(bottom_spacer_rows as f32 * (cell_h + 12.0)));
    }

    let mut header_bar = row![
        text(format!("{total_items} photos")).size(13).color(tokens.text_secondary),
        Space::new().width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if !state.selection.selected.is_empty() {
        header_bar = header_bar
            .push(
                text(format!("{} selected", state.selection.selected.len()))
                    .size(12)
                    .color(tokens.accent),
            )
            .push(
                button(text("★ Favorite").size(12))
                    .padding([5, 10])
                    .style(move |_t, s| pill_button_style(tokens, false, s))
                    .on_press(Message::ToggleFavoriteSelected),
            )
            .push(
                button(text("Move to Trash").size(12))
                    .padding([5, 10])
                    .style(move |_t, s| pill_button_style(tokens, false, s))
                    .on_press(Message::MoveSelectedToTrash),
            )
            .push(
                button(text("Clear").size(12))
                    .padding([5, 10])
                    .style(move |_t, s| pill_button_style(tokens, false, s))
                    .on_press(Message::ClearSelection),
            );
    }

    let grid_scroll = scrollable(container(grid_col).padding([8, 24]))
        .height(Length::Fill)
        .on_scroll(|vp| Message::GalleryScrolled(vp.absolute_offset().y));

    column![
        container(header_bar)
            .padding([8, 24])
            .style(move |_t| card_container_style(tokens)),
        grid_scroll,
    ]
    .spacing(8)
    .height(Length::Fill)
    .into()
}
