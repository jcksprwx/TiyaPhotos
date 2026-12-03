//! Tiya Photos theme system — Fluent-inspired Dark & Light themes with Indigo & Violet accents.

use iced::border::Radius;
use iced::theme::Palette;
use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Theme};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
    #[default]
    System,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::System => "System",
        }
    }

    pub fn is_dark(self) -> bool {
        match self {
            Self::Dark => true,
            Self::Light => false,
            Self::System => tiya_windows::is_windows_dark_mode(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AccentColor {
    #[default]
    Indigo,
    Violet,
    RoyalBlue,
    Amethyst,
}

impl AccentColor {
    pub const ALL: [AccentColor; 4] = [
        AccentColor::Indigo,
        AccentColor::Violet,
        AccentColor::RoyalBlue,
        AccentColor::Amethyst,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Indigo => "Indigo",
            Self::Violet => "Violet",
            Self::RoyalBlue => "Royal Blue",
            Self::Amethyst => "Amethyst",
        }
    }

    pub fn primary(self) -> Color {
        match self {
            Self::Indigo => Color::from_rgb8(0x63, 0x66, 0xF1),
            Self::Violet => Color::from_rgb8(0x8B, 0x5C, 0xF6),
            Self::RoyalBlue => Color::from_rgb8(0x4F, 0x46, 0xE5),
            Self::Amethyst => Color::from_rgb8(0xA8, 0x55, 0xF7),
        }
    }

    pub fn soft(self, dark: bool) -> Color {
        let p = self.primary();
        if dark {
            Color { a: 0.18, ..p }
        } else {
            Color { a: 0.12, ..p }
        }
    }
}

/// Semantic surface & text tokens for Tiya Photos widgets.
#[derive(Debug, Clone, Copy)]
pub struct TiyaTokens {
    pub bg_base: Color,
    pub bg_sidebar: Color,
    pub bg_surface: Color,
    pub bg_elevated: Color,
    pub border_subtle: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub accent: Color,
    pub accent_soft: Color,
}

impl TiyaTokens {
    pub fn from_mode(mode: ThemeMode, accent: AccentColor) -> Self {
        let dark = mode.is_dark();
        if dark {
            Self {
                bg_base: Color::from_rgb8(0x0B, 0x0D, 0x14),
                bg_sidebar: Color::from_rgb8(0x10, 0x13, 0x1E),
                bg_surface: Color::from_rgb8(0x16, 0x1A, 0x29),
                bg_elevated: Color::from_rgb8(0x1E, 0x24, 0x38),
                border_subtle: Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.08),
                text_primary: Color::from_rgb8(0xF1, 0xF5, 0xF9),
                text_secondary: Color::from_rgb8(0x94, 0xA3, 0xB8),
                accent: accent.primary(),
                accent_soft: accent.soft(true),
            }
        } else {
            Self {
                bg_base: Color::from_rgb8(0xF8, 0xFA, 0xFC),
                bg_sidebar: Color::from_rgb8(0xF1, 0xF5, 0xF9),
                bg_surface: Color::from_rgb8(0xFF, 0xFF, 0xFF),
                bg_elevated: Color::from_rgb8(0xE2, 0xE8, 0xF0),
                border_subtle: Color::from_rgba8(0x0F, 0x17, 0x2A, 0.09),
                text_primary: Color::from_rgb8(0x0F, 0x17, 0x2A),
                text_secondary: Color::from_rgb8(0x47, 0x55, 0x69),
                accent: accent.primary(),
                accent_soft: accent.soft(false),
            }
        }
    }
}

pub fn build_iced_theme(mode: ThemeMode, accent: AccentColor) -> Theme {
    let tokens = TiyaTokens::from_mode(mode, accent);
    let name = if mode.is_dark() {
        "Tiya Dark"
    } else {
        "Tiya Light"
    };
    Theme::custom(
        name,
        Palette {
            background: tokens.bg_base,
            text: tokens.text_primary,
            primary: tokens.accent,
            success: Color::from_rgb8(0x10, 0xB9, 0x81),
            warning: Color::from_rgb8(0xF5, 0x9E, 0x0B),
            danger: Color::from_rgb8(0xEF, 0x44, 0x44),
        },
    )
}

pub fn sidebar_container_style(tokens: TiyaTokens) -> container::Style {
    container::Style {
        background: Some(Background::Color(tokens.bg_sidebar)),
        border: Border {
            color: tokens.border_subtle,
            width: 1.0,
            radius: Radius::from(0.0),
        },
        ..Default::default()
    }
}

pub fn card_container_style(tokens: TiyaTokens) -> container::Style {
    container::Style {
        background: Some(Background::Color(tokens.bg_surface)),
        border: Border {
            color: tokens.border_subtle,
            width: 1.0,
            radius: Radius::from(12.0),
        },
        ..Default::default()
    }
}

pub fn nav_button_style(
    tokens: TiyaTokens,
    active: bool,
    status: button::Status,
) -> button::Style {
    let bg = if active {
        tokens.accent_soft
    } else if matches!(status, button::Status::Hovered) {
        tokens.bg_elevated
    } else {
        Color::TRANSPARENT
    };

    let text_color = if active {
        tokens.accent
    } else {
        tokens.text_primary
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: if active {
                Color {
                    a: 0.35,
                    ..tokens.accent
                }
            } else {
                Color::TRANSPARENT
            },
            width: 1.0,
            radius: Radius::from(8.0),
        },
        ..Default::default()
    }
}

pub fn pill_button_style(
    tokens: TiyaTokens,
    selected: bool,
    status: button::Status,
) -> button::Style {
    let bg = if selected {
        tokens.accent
    } else if matches!(status, button::Status::Hovered) {
        tokens.bg_elevated
    } else {
        tokens.bg_surface
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: if selected {
            Color::WHITE
        } else {
            tokens.text_primary
        },
        border: Border {
            color: if selected {
                tokens.accent
            } else {
                tokens.border_subtle
            },
            width: 1.0,
            radius: Radius::from(8.0),
        },
        ..Default::default()
    }
}

pub fn search_input_style(tokens: TiyaTokens, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => tokens.accent,
        _ => tokens.border_subtle,
    };
    text_input::Style {
        background: Background::Color(tokens.bg_surface),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::from(8.0),
        },
        icon: tokens.text_secondary,
        placeholder: tokens.text_secondary,
        value: tokens.text_primary,
        selection: tokens.accent_soft,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_tokens_contrast_correctly() {
        let dark = TiyaTokens::from_mode(ThemeMode::Dark, AccentColor::Indigo);
        let light = TiyaTokens::from_mode(ThemeMode::Light, AccentColor::Violet);
        assert!(dark.bg_base.r < 0.1);
        assert!(light.bg_base.r > 0.9);
        assert_ne!(dark.accent, light.accent);
    }
}
