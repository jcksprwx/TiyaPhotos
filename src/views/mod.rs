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
use iced::widget::{column, container, row, rule};
use iced::{Element, Length};

pub fn render_shell(state: &AppState) -> Element<'_, Message> {
    let tokens = TiyaTokens::from_mode(state.settings.theme_mode, state.settings.accent_color);

    if state.in_editor {
        return editor::render_editor(state, tokens);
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

    row![nav, main_area].into()
}
