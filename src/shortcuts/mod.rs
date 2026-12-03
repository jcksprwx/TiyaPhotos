//! Keyboard shortcut mapping for the Tiya Photos viewer and shell.

use crate::messages::Message;
use iced::keyboard::{self, key::Named, Key};

pub fn handle_key_pressed(key: Key, modifiers: keyboard::Modifiers) -> Option<Message> {
    match key.as_ref() {
        Key::Named(Named::ArrowRight) => Some(Message::ViewerNext),
        Key::Named(Named::ArrowLeft) => Some(Message::ViewerPrev),
        Key::Named(Named::Home) => Some(Message::ViewerFirst),
        Key::Named(Named::End) => Some(Message::ViewerLast),
        Key::Named(Named::Escape) => Some(Message::ExitViewer),
        Key::Named(Named::F11) => Some(Message::ViewerToggleFullscreen),
        Key::Named(Named::Space) => Some(Message::ViewerToggleSlideshow),
        Key::Character("f") | Key::Character("F") => Some(Message::ViewerFit),
        Key::Character("a") | Key::Character("A") => Some(Message::ViewerActualSize),
        Key::Character("l") | Key::Character("L") => Some(Message::ViewerRotateLeft),
        Key::Character("r") | Key::Character("R") => Some(Message::ViewerRotateRight),
        Key::Character("h") | Key::Character("H") => Some(Message::ViewerFlipHorizontal),
        Key::Character("v") | Key::Character("V") => Some(Message::ViewerFlipVertical),
        Key::Character("i") | Key::Character("I") => Some(Message::ViewerToggleInfo),
        Key::Character("+") | Key::Character("=") if modifiers.control() => {
            Some(Message::ViewerZoomStep(1.25))
        }
        Key::Character("-") if modifiers.control() => Some(Message::ViewerZoomStep(0.8)),
        _ => None,
    }
}
