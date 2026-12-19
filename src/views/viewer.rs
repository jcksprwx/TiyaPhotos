use crate::components::filmstrip::render_filmstrip;
use crate::components::metadata_panel::render_metadata_panel;
use crate::messages::Message;
use crate::state::{AppState, ViewerTransition};
use crate::theme::TiyaTokens;
use iced::border::Radius;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Event, Frame, Geometry};
use iced::widget::{
    button, column, container, image as iced_image, mouse_area, row, rule, stack, svg, text,
    tooltip, Space,
};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Renderer, Shadow,
    Size, Theme, Vector,
};
use tiya_core::Dimensions;
use tiya_viewer::{ease_out_cubic, ViewerBackground, ViewportTransform};

#[derive(Debug, Default)]
pub struct CanvasInteraction {
    dragging: bool,
    last_cursor: Option<Point>,
    drag_distance: f32,
    shift_down: bool,
}

struct PhotoCanvas<'a> {
    handle: Option<&'a iced_image::Handle>,
    prev_snapshot: Option<&'a (iced_image::Handle, Dimensions, bool)>,
    backdrop_handle: Option<&'a iced_image::Handle>,
    dimensions: Dimensions,
    transform: ViewportTransform,
    background: ViewerBackground,
    open_progress: f32,
    app_open_progress: f32,
    transition: ViewerTransition,
    fit_to_window: bool,
    is_preview: bool,
    screen_fit: f32,
}

impl<'a> canvas::Program<Message> for PhotoCanvas<'a> {
    type State = CanvasInteraction;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        match event {
            Event::Keyboard(iced::keyboard::Event::ModifiersChanged(mods)) => {
                state.shift_down = mods.shift();
                None
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let pos = cursor.position_in(bounds)?;
                let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
                let rel_x = pos.x - center.x;
                let rel_y = pos.y - center.y;
                let scroll_y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                };
                let step = if state.shift_down { 1.04 } else { 1.15 };
                let factor = if scroll_y > 0.0 { step } else { 1.0 / step };
                Some(canvas::Action::publish(Message::ViewerZoomAt {
                    factor,
                    cursor_x: rel_x,
                    cursor_y: rel_y,
                }))
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    state.dragging = true;
                    state.drag_distance = 0.0;
                    state.last_cursor = Some(pos);
                }
                None
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let was_click = state.dragging && state.drag_distance < 4.0;
                state.dragging = false;
                state.last_cursor = None;
                if was_click {
                    if let Some(pos) = cursor.position_in(bounds) {
                        let img_w = self.dimensions.width.max(1) as f32;
                        let img_h = self.dimensions.height.max(1) as f32;
                        let eff_zoom = if self.fit_to_window {
                            let fit_w = self.screen_fit;
                            let fit_h = (self.screen_fit - 0.02).max(0.45);
                            let fit = ((bounds.width * fit_w) / img_w)
                                .min((bounds.height * fit_h) / img_h);
                            if self.is_preview { fit } else { fit.min(1.0) }
                        } else {
                            self.transform.zoom
                        };
                        let w = img_w * eff_zoom;
                        let h = img_h * eff_zoom;
                        let cx = bounds.width / 2.0 + self.transform.pan_x;
                        let cy = bounds.height / 2.0 + self.transform.pan_y;
                        let img_rect = Rectangle::new(
                            Point::new(cx - w / 2.0, cy - h / 2.0),
                            Size::new(w, h),
                        );
                        if !img_rect.contains(pos) {
                            return Some(canvas::Action::publish(Message::ViewerEnterWindowed));
                        }
                    }
                }
                None
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                let pos = cursor.position_in(bounds)?;
                if let Some(prev) = state.last_cursor {
                    let dx = pos.x - prev.x;
                    let dy = pos.y - prev.y;
                    state.drag_distance += dx.hypot(dy);
                    state.last_cursor = Some(pos);
                    return Some(canvas::Action::publish(Message::ViewerPan { dx, dy }));
                }
                state.last_cursor = Some(pos);
                None
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());

        // Draw viewer background (DarkBlur draws captured frosted-glass desktop backdrop)
        match self.background {
            ViewerBackground::DarkBlur => {
                if let Some(bg) = self.backdrop_handle {
                    frame.draw_image(Rectangle::new(Point::ORIGIN, bounds.size()), bg);
                } else {
                    frame.fill_rectangle(
                        Point::ORIGIN,
                        bounds.size(),
                        Color::from_rgba8(0xE2, 0xE8, 0xF0, 0.24),
                    );
                }
            }
            ViewerBackground::Obsidian => {
                frame.fill_rectangle(
                    Point::ORIGIN,
                    bounds.size(),
                    Color::from_rgb8(0x07, 0x09, 0x0E),
                );
            }
            ViewerBackground::Slate => {
                frame.fill_rectangle(
                    Point::ORIGIN,
                    bounds.size(),
                    Color::from_rgb8(0x1E, 0x24, 0x33),
                );
            }
            ViewerBackground::LightPaper => {
                frame.fill_rectangle(
                    Point::ORIGIN,
                    bounds.size(),
                    Color::from_rgb8(0xF1, 0xF5, 0xF9),
                );
            }
            ViewerBackground::Checkerboard => {
                let tile = 20.0;
                let cols = (bounds.width / tile).ceil() as usize;
                let rows = (bounds.height / tile).ceil() as usize;
                for r in 0..rows {
                    for c in 0..cols {
                        let color = if (r + c) % 2 == 0 {
                            Color::from_rgb8(0x1A, 0x1D, 0x28)
                        } else {
                            Color::from_rgb8(0x24, 0x28, 0x36)
                        };
                        frame.fill_rectangle(
                            Point::new(c as f32 * tile, r as f32 * tile),
                            Size::new(tile, tile),
                            color,
                        );
                    }
                }
            }
        }

        let eased = ease_out_cubic(self.open_progress);

        // Draw outgoing photo during Next/Prev slide for a smooth cross-slide dissolve
        if let Some((prev_handle, prev_dims, prev_fit)) = self.prev_snapshot {
            let is_distinct = self.handle.is_none_or(|h| h != prev_handle);
            if is_distinct
                && self.open_progress < 1.0
                && matches!(
                    self.transition,
                    ViewerTransition::SlideNext | ViewerTransition::SlidePrev
                )
            {
                let out_alpha = (1.0 - eased).clamp(0.0, 1.0);
                if out_alpha > 0.01 {
                    let out_dir = match self.transition {
                        ViewerTransition::SlideNext => -1.0,
                        ViewerTransition::SlidePrev => 1.0,
                        ViewerTransition::Zoom => 0.0,
                    };
                    let out_slide_x = out_dir * eased * (bounds.width * 0.14).min(150.0);
                    let pw = prev_dims.width.max(1) as f32;
                    let ph = prev_dims.height.max(1) as f32;
                    let p_zoom = if *prev_fit {
                        let fit_w = self.screen_fit;
                        let fit_h = (self.screen_fit - 0.02).max(0.45);
                        ((bounds.width * fit_w) / pw)
                            .min((bounds.height * fit_h) / ph)
                            .min(1.0)
                    } else {
                        self.transform.zoom
                    };
                    let dw = pw * p_zoom;
                    let dh = ph * p_zoom;
                    let ocx = bounds.width / 2.0 + out_slide_x;
                    let ocy = bounds.height / 2.0;
                    let rect = Rectangle::new(Point::new(ocx - dw / 2.0, ocy - dh / 2.0), Size::new(dw, dh));
                    frame.draw_image(rect, canvas::Image::new(prev_handle).opacity(out_alpha));
                }
            }
        }

        if let Some(handle) = self.handle {
            let (anim_scale, slide_x, slide_y, in_alpha) = match self.transition {
                ViewerTransition::Zoom => (
                    0.82 + 0.18 * eased,
                    0.0,
                    (1.0 - eased) * 16.0,
                    if self.open_progress < 1.0 {
                        0.25 + 0.75 * eased
                    } else {
                        1.0
                    },
                ),
                ViewerTransition::SlideNext => (
                    1.0,
                    (1.0 - eased) * (bounds.width * 0.18).min(200.0),
                    0.0,
                    if self.open_progress < 1.0 {
                        0.35 + 0.65 * eased
                    } else {
                        1.0
                    },
                ),
                ViewerTransition::SlidePrev => (
                    1.0,
                    -(1.0 - eased) * (bounds.width * 0.18).min(200.0),
                    0.0,
                    if self.open_progress < 1.0 {
                        0.35 + 0.65 * eased
                    } else {
                        1.0
                    },
                ),
            };
            let img_w = self.dimensions.width.max(1) as f32;
            let img_h = self.dimensions.height.max(1) as f32;
            let eff_zoom = if self.fit_to_window {
                let fit_w = self.screen_fit;
                let fit_h = (self.screen_fit - 0.02).max(0.45);
                let fit = ((bounds.width * fit_w) / img_w).min((bounds.height * fit_h) / img_h);
                if self.is_preview {
                    fit
                } else {
                    fit.min(1.0)
                }
            } else {
                self.transform.zoom
            };
            let w = img_w * eff_zoom * anim_scale;
            let h = img_h * eff_zoom * anim_scale;
            let cx = bounds.width / 2.0 + self.transform.pan_x + slide_x;
            let cy = bounds.height / 2.0 + self.transform.pan_y + slide_y;

            let rect = Rectangle::new(Point::new(cx - w / 2.0, cy - h / 2.0), Size::new(w, h));
            frame.draw_image(rect, canvas::Image::new(handle).opacity(in_alpha.clamp(0.0, 1.0)));
        }

        if self.app_open_progress < 1.0 {
            let veil_alpha = (1.0 - ease_out_cubic(self.app_open_progress)).clamp(0.0, 1.0);
            if veil_alpha > 0.005 {
                frame.fill_rectangle(
                    Point::ORIGIN,
                    bounds.size(),
                    Color::from_rgba(0.027, 0.035, 0.063, veil_alpha),
                );
            }
        }

        vec![frame.into_geometry()]
    }
}

const ICON_PREV: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#F1F5F9" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 18l-6-6 6-6"/></svg>"##;
const ICON_NEXT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#F1F5F9" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18l6-6-6-6"/></svg>"##;
const ICON_ROT_L: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#F1F5F9" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/></svg>"##;
const ICON_ROT_R: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#F1F5F9" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-3-6.7L21 8"/><path d="M21 3v5h-5"/></svg>"##;
const ICON_FLIP: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#F1F5F9" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v18"/><path d="M8 7l-5 5 5 5V7z"/><path d="M16 7l5 5-5 5V7z"/></svg>"##;
const ICON_CLOSE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#F1F5F9" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6L6 18"/><path d="M6 6l12 12"/></svg>"##;

fn hud_btn<'a>(
    label: &'a str,
    icon_svg: Option<&'static [u8]>,
    detail: &'a str,
    active: bool,
    is_danger: bool,
    tokens: TiyaTokens,
    msg: Message,
) -> Element<'a, Message> {
    let content: Element<'a, Message> = if let Some(bytes) = icon_svg {
        container(
            svg(svg::Handle::from_memory(bytes))
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0)),
        )
        .center_x(Length::Shrink)
        .center_y(Length::Shrink)
        .into()
    } else {
        text(label).size(12).into()
    };

    let btn = button(content)
        .padding(if icon_svg.is_some() { [7, 10] } else { [7, 11] })
        .style(move |_t, status| {
            let (bg, border_color, text_color, shadow) = if active {
                (
                    tokens.accent,
                    Color::from_rgba8(255, 255, 255, 0.28),
                    Color::WHITE,
                    Shadow {
                        color: Color {
                            a: 0.45,
                            ..tokens.accent
                        },
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 10.0,
                    },
                )
            } else if matches!(status, button::Status::Pressed) {
                (
                    if is_danger {
                        Color::from_rgb8(0xBE, 0x12, 0x3C)
                    } else {
                        Color {
                            a: 0.34,
                            ..tokens.accent
                        }
                    },
                    Color::from_rgba8(255, 255, 255, 0.24),
                    Color::WHITE,
                    Shadow::default(),
                )
            } else if matches!(status, button::Status::Hovered) {
                (
                    if is_danger {
                        Color::from_rgba8(0xE1, 0x1D, 0x48, 0.85)
                    } else {
                        Color {
                            a: 0.22,
                            ..tokens.accent
                        }
                    },
                    if is_danger {
                        Color::from_rgba8(255, 160, 180, 0.5)
                    } else {
                        Color {
                            a: 0.65,
                            ..tokens.accent
                        }
                    },
                    Color::WHITE,
                    Shadow {
                        color: if is_danger {
                            Color::from_rgba8(0xE1, 0x1D, 0x48, 0.35)
                        } else {
                            Color {
                                a: 0.30,
                                ..tokens.accent
                            }
                        },
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 8.0,
                    },
                )
            } else {
                (
                    Color::TRANSPARENT,
                    Color::TRANSPARENT,
                    Color::from_rgb8(0xE2, 0xE8, 0xF0),
                    Shadow::default(),
                )
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color,
                border: Border {
                    color: border_color,
                    width: 1.0,
                    radius: Radius::from(10.0),
                },
                shadow,
                ..Default::default()
            }
        })
        .on_press(msg);

    let tip = container(
        text(detail)
            .size(11)
            .color(Color::from_rgb8(0xF8, 0xFA, 0xFC)),
    )
    .padding([5, 10])
    .style(move |_t| container::Style {
        background: Some(Background::Color(Color::from_rgba8(12, 15, 24, 0.94))),
        border: Border {
            color: Color {
                a: 0.45,
                ..tokens.accent
            },
            width: 1.0,
            radius: Radius::from(8.0),
        },
        shadow: Shadow {
            color: Color::from_rgba8(0, 0, 0, 0.5),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
        ..Default::default()
    });

    tooltip(btn, tip, tooltip::Position::Top)
        .gap(8)
        .delay(iced::time::Duration::from_millis(120))
        .into()
}

fn hud_divider<'a>() -> Element<'a, Message> {
    container(rule::vertical(1))
        .height(Length::Fixed(18.0))
        .padding([0, 3])
        .into()
}

pub fn render_viewer(state: &AppState, tokens: TiyaTokens) -> Element<'_, Message> {
    let session = &state.viewer_session;
    let total = session.items.len();
    let idx_num = if total == 0 { 0 } else { session.current_index + 1 };
    let file_name = session
        .current_path()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("No image loaded");

    let zoom_pct = (session.transform.zoom * 100.0).round() as u32;
    let caption = if let Some(photo) = &state.active_photo {
        format!(
            "[{idx_num}/{total}] {file_name} ({} × {}) • {zoom_pct}%",
            photo.dimensions.width, photo.dimensions.height
        )
    } else {
        file_name.to_string()
    };

    let canvas_widget: Element<'_, Message> = if let Some(err) = &state.viewer_error {
        container(
            column![
                text("Could not display image").size(18),
                text(err).size(13).color(tokens.text_secondary),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    } else {
        let dims = state.active_image_dimensions;
        let is_preview = state.active_photo.as_ref().map(|p| p.path.as_path())
            != session.current_path();
        let screen_fit = (state.settings.viewer_screen_fit_percent.clamp(50, 100) as f32) / 100.0;
        Canvas::new(PhotoCanvas {
            handle: state.active_image_handle.as_ref(),
            prev_snapshot: state.prev_viewer_snapshot.as_ref(),
            backdrop_handle: state.viewer_backdrop_handle.as_ref(),
            dimensions: dims,
            transform: session.transform,
            background: state.settings.viewer_background,
            open_progress: state.viewer_open_progress,
            app_open_progress: state.app_open_progress,
            transition: state.viewer_transition,
            fit_to_window: session.fit_to_window,
            is_preview,
            screen_fit,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    let is_actual_size =
        !session.fit_to_window && (session.transform.zoom - 1.0).abs() < 0.01;

    // Floating Picasa-style bottom pill toolbar
    let pill_bar = container(
        row![
            hud_btn("<", Some(ICON_PREV), "Previous Photo (←)", false, false, tokens, Message::ViewerPrev),
            hud_btn(">", Some(ICON_NEXT), "Next Photo (→)", false, false, tokens, Message::ViewerNext),
            hud_divider(),
            hud_btn(
                "Fit",
                None,
                "Fit to Window (F)",
                session.fit_to_window,
                false,
                tokens,
                Message::ViewerFit
            ),
            hud_btn(
                "1:1",
                None,
                "Actual Size 100% (A)",
                is_actual_size,
                false,
                tokens,
                Message::ViewerActualSize
            ),
            hud_divider(),
            hud_btn("Rot L", Some(ICON_ROT_L), "Rotate Left 90° (L)", false, false, tokens, Message::ViewerRotateLeft),
            hud_btn("Rot R", Some(ICON_ROT_R), "Rotate Right 90° (R)", false, false, tokens, Message::ViewerRotateRight),
            hud_btn(
                "Flip",
                Some(ICON_FLIP),
                "Flip Horizontal (H)",
                session.transform.flip_horizontal,
                false,
                tokens,
                Message::ViewerFlipHorizontal
            ),
            hud_divider(),
            hud_btn(
                if session.slideshow_active { "Pause" } else { "Play" },
                None,
                if session.slideshow_active {
                    "Pause Slideshow (Space)"
                } else {
                    "Start Slideshow (Space)"
                },
                session.slideshow_active,
                false,
                tokens,
                Message::ViewerToggleSlideshow
            ),
            hud_btn(
                "Info",
                None,
                "EXIF & Camera Inspector (I)",
                state.show_info_panel,
                false,
                tokens,
                Message::ViewerToggleInfo
            ),
            hud_btn("Edit", None, "Open Photo Studio Editor", false, false, tokens, Message::EnterEditor),
            hud_btn("Library", None, "Back to Photo Library (Esc)", false, false, tokens, Message::ExitViewer),
            hud_divider(),
            hud_btn("✕", Some(ICON_CLOSE), "Close Tiya Photos", false, true, tokens, Message::WindowClose),
        ]
        .spacing(3)
        .align_y(Alignment::Center),
    )
    .padding([6, 10])
    .style(|_t| container::Style {
        background: Some(Background::Color(Color::from_rgba8(14, 17, 26, 0.90))),
        border: Border {
            color: Color::from_rgba8(255, 255, 255, 0.16),
            width: 1.0,
            radius: Radius::from(18.0),
        },
        shadow: Shadow {
            color: Color::from_rgba8(0, 0, 0, 0.45),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    });

    let caption_pill = container(
        text(caption)
            .size(12)
            .color(Color::from_rgba8(241, 245, 249, 0.88)),
    )
    .padding([4, 12])
    .style(|_t| container::Style {
        background: Some(Background::Color(Color::from_rgba8(10, 12, 18, 0.72))),
        border: Border {
            color: Color::from_rgba8(255, 255, 255, 0.08),
            width: 1.0,
            radius: Radius::from(10.0),
        },
        ..Default::default()
    });

    let hud_eased = ease_out_cubic(state.viewer_hud_progress);
    let mut bottom_hud = column![].spacing(6).align_x(Alignment::Center);

    if hud_eased > 0.01 {
        bottom_hud = bottom_hud.push(caption_pill).push(pill_bar);
    }

    let has_any_tile = state.active_image_handle.is_some() || !state.thumbnails.is_empty();
    if session.show_filmstrip && !session.items.is_empty() && has_any_tile {
        bottom_hud = bottom_hud.push(render_filmstrip(state, tokens, hud_eased));
    }

    let bottom_zone: Element<'_, Message> = mouse_area(
        container(bottom_hud)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .on_enter(Message::ViewerHudHover(true))
    .on_exit(Message::ViewerHudHover(false))
    .into();

    let win_ctrl_btn = |label: &'static str, is_close: bool, msg: Message| {
        button(text(label).size(13))
            .padding([5, 11])
            .style(move |_t, status| {
                let bg = if matches!(status, button::Status::Hovered) {
                    if is_close {
                        Color::from_rgb8(0xE1, 0x1D, 0x48)
                    } else {
                        Color::from_rgba8(255, 255, 255, 0.14)
                    }
                } else {
                    Color::TRANSPARENT
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: Color::from_rgba8(241, 245, 249, 0.90),
                    border: Border {
                        radius: Radius::from(6.0),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .on_press(msg)
    };

    let top_right_close = row![
        mouse_area(Space::new().width(Length::Fill).height(Length::Fixed(32.0)))
            .on_press(Message::WindowDrag),
        win_ctrl_btn("—", false, Message::WindowMinimize),
        win_ctrl_btn("□", false, Message::WindowToggleMaximize),
        win_ctrl_btn("✕", true, Message::WindowClose),
    ]
    .spacing(2)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let edge_nav_btn = |icon_bytes: &'static [u8], msg: Message| -> Element<'_, Message> {
        button(
            container(
                svg(svg::Handle::from_memory(icon_bytes))
                    .width(Length::Fixed(20.0))
                    .height(Length::Fixed(20.0)),
            )
            .center_x(Length::Shrink)
            .center_y(Length::Shrink),
        )
        .padding([16, 10])
        .style(move |_t, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hovered {
                    Color::from_rgba8(14, 17, 26, 0.82)
                } else {
                    Color::from_rgba8(14, 17, 26, 0.14)
                })),
                text_color: Color::WHITE,
                border: Border {
                    color: if hovered {
                        Color {
                            a: 0.55,
                            ..tokens.accent
                        }
                    } else {
                        Color::from_rgba8(255, 255, 255, 0.08)
                    },
                    width: 1.0,
                    radius: Radius::from(14.0),
                },
                shadow: if hovered {
                    Shadow {
                        color: Color::from_rgba8(0, 0, 0, 0.45),
                        offset: Vector::new(0.0, 4.0),
                        blur_radius: 14.0,
                    }
                } else {
                    Shadow::default()
                },
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
    };

    let edge_nav_row = row![
        edge_nav_btn(ICON_PREV, Message::ViewerPrev),
        Space::new().width(Length::Fill),
        edge_nav_btn(ICON_NEXT, Message::ViewerNext),
    ]
    .width(Length::Fill)
    .align_y(Alignment::Center);

    let hud_overlay = container(
        column![
            top_right_close,
            Space::new().height(Length::Fill),
            edge_nav_row,
            Space::new().height(Length::Fill),
            bottom_zone,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .padding([0, 16]),
    )
    .padding(14)
    .width(Length::Fill)
    .height(Length::Fill);

    let viewer_stack: Element<'_, Message> = stack![canvas_widget, hud_overlay]
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

    if state.show_info_panel {
        if let Some(photo) = &state.active_photo {
            return row![
                viewer_stack,
                render_metadata_panel(&photo.metadata, tokens),
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        }
    }

    viewer_stack
}
