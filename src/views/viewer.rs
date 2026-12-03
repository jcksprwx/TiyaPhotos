use crate::components::filmstrip::render_filmstrip;
use crate::components::metadata_panel::render_metadata_panel;
use crate::messages::Message;
use crate::state::{AppState, ViewerTransition};
use crate::theme::TiyaTokens;
use iced::border::Radius;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Event, Frame, Geometry};
use iced::widget::{button, column, container, image as iced_image, row, stack, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};
use tiya_core::Dimensions;
use tiya_viewer::{ease_out_cubic, ViewerBackground, ViewportTransform};

#[derive(Debug, Default)]
pub struct CanvasInteraction {
    dragging: bool,
    last_cursor: Option<Point>,
}

struct PhotoCanvas<'a> {
    handle: Option<&'a iced_image::Handle>,
    backdrop_handle: Option<&'a iced_image::Handle>,
    dimensions: Dimensions,
    transform: ViewportTransform,
    background: ViewerBackground,
    open_progress: f32,
    transition: ViewerTransition,
    fit_to_window: bool,
    is_preview: bool,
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
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let pos = cursor.position_in(bounds)?;
                let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
                let rel_x = pos.x - center.x;
                let rel_y = pos.y - center.y;
                let scroll_y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                };
                let factor = if scroll_y > 0.0 { 1.15 } else { 1.0 / 1.15 };
                Some(canvas::Action::publish(Message::ViewerZoomAt {
                    factor,
                    cursor_x: rel_x,
                    cursor_y: rel_y,
                }))
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    state.dragging = true;
                    state.last_cursor = Some(pos);
                }
                None
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.dragging = false;
                state.last_cursor = None;
                None
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                let pos = cursor.position_in(bounds)?;
                if let Some(prev) = state.last_cursor {
                    let dx = pos.x - prev.x;
                    let dy = pos.y - prev.y;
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
                        Color::from_rgb8(0x08, 0x0A, 0x10),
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

        if let Some(handle) = self.handle {
            let eased = ease_out_cubic(self.open_progress);
            let (anim_scale, slide_x, slide_y) = match self.transition {
                ViewerTransition::Zoom => (0.80 + 0.20 * eased, 0.0, (1.0 - eased) * 18.0),
                ViewerTransition::SlideNext => {
                    (1.0, (1.0 - eased) * (bounds.width * 0.22).min(240.0), 0.0)
                }
                ViewerTransition::SlidePrev => {
                    (1.0, -(1.0 - eased) * (bounds.width * 0.22).min(240.0), 0.0)
                }
            };
            let img_w = self.dimensions.width.max(1) as f32;
            let img_h = self.dimensions.height.max(1) as f32;
            let eff_zoom = if self.fit_to_window {
                let (rot_w, rot_h) = if self.transform.rotation_quarters.rem_euclid(2) == 1 {
                    (img_h, img_w)
                } else {
                    (img_w, img_h)
                };
                let fit = (bounds.width / rot_w).min(bounds.height / rot_h);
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

            frame.with_save(|frame| {
                frame.translate(iced::Vector::new(cx, cy));
                let angle = (self.transform.rotation_quarters as f32) * std::f32::consts::FRAC_PI_2;
                if angle != 0.0 {
                    frame.rotate(angle);
                }
                let sx = if self.transform.flip_horizontal { -1.0 } else { 1.0 };
                let sy = if self.transform.flip_vertical { -1.0 } else { 1.0 };
                if sx != 1.0 || sy != 1.0 {
                    frame.scale_nonuniform(iced::Vector::new(sx, sy));
                }
                let rect = Rectangle::new(Point::new(-w / 2.0, -h / 2.0), Size::new(w, h));
                frame.draw_image(rect, handle);
            });
        }

        vec![frame.into_geometry()]
    }
}

fn hud_btn<'a>(
    label: &'a str,
    active: bool,
    tokens: TiyaTokens,
    msg: Message,
) -> Element<'a, Message> {
    button(text(label).size(12))
        .padding([6, 10])
        .style(move |_t, status| {
            let bg = if active {
                tokens.accent
            } else if matches!(status, button::Status::Hovered) {
                Color::from_rgba8(255, 255, 255, 0.14)
            } else {
                Color::TRANSPARENT
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: Color::from_rgb8(0xF1, 0xF5, 0xF9),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: Radius::from(8.0),
                },
                ..Default::default()
            }
        })
        .on_press(msg)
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
        Canvas::new(PhotoCanvas {
            handle: state.active_image_handle.as_ref(),
            backdrop_handle: state.viewer_backdrop_handle.as_ref(),
            dimensions: dims,
            transform: session.transform,
            background: state.settings.viewer_background,
            open_progress: state.viewer_open_progress,
            transition: state.viewer_transition,
            fit_to_window: session.fit_to_window,
            is_preview,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    // Floating Picasa-style bottom pill toolbar
    let pill_bar = container(
        row![
            hud_btn("<", false, tokens, Message::ViewerPrev),
            hud_btn(">", false, tokens, Message::ViewerNext),
            hud_btn("Fit", false, tokens, Message::ViewerFit),
            hud_btn("1:1", false, tokens, Message::ViewerActualSize),
            hud_btn("Rot L", false, tokens, Message::ViewerRotateLeft),
            hud_btn("Rot R", false, tokens, Message::ViewerRotateRight),
            hud_btn("Flip", false, tokens, Message::ViewerFlipHorizontal),
            hud_btn(
                if session.slideshow_active { "Pause" } else { "Play" },
                session.slideshow_active,
                tokens,
                Message::ViewerToggleSlideshow
            ),
            hud_btn("Info", state.show_info_panel, tokens, Message::ViewerToggleInfo),
            hud_btn("Edit", false, tokens, Message::EnterEditor),
            hud_btn("Library", false, tokens, Message::ExitViewer),
            hud_btn("✕", false, tokens, Message::WindowClose),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(|_t| container::Style {
        background: Some(Background::Color(Color::from_rgba8(14, 17, 26, 0.86))),
        border: Border {
            color: Color::from_rgba8(255, 255, 255, 0.14),
            width: 1.0,
            radius: Radius::from(14.0),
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

    let mut bottom_hud = column![caption_pill, pill_bar]
        .spacing(6)
        .align_x(Alignment::Center);

    if session.show_filmstrip && !session.items.is_empty() {
        bottom_hud = bottom_hud.push(render_filmstrip(state, tokens));
    }

    let top_right_close = row![
        Space::new().width(Length::Fill),
        button(text("✕").size(14))
            .padding([6, 12])
            .style(|_t, status| {
                let bg = if matches!(status, button::Status::Hovered) {
                    Color::from_rgb8(0xE1, 0x1D, 0x48)
                } else {
                    Color::from_rgba8(14, 17, 26, 0.72)
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: Color::WHITE,
                    border: Border {
                        color: Color::from_rgba8(255, 255, 255, 0.14),
                        width: 1.0,
                        radius: Radius::from(10.0),
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::WindowClose),
    ]
    .width(Length::Fill);

    let hud_overlay = container(
        column![
            top_right_close,
            Space::new().height(Length::Fill),
            bottom_hud,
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
