use crate::components::filmstrip::render_filmstrip;
use crate::components::metadata_panel::render_metadata_panel;
use crate::messages::Message;
use crate::state::AppState;
use crate::theme::{pill_button_style, TiyaTokens};
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Event, Frame, Geometry};
use iced::widget::{button, column, container, image as iced_image, row, text, Space};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};
use tiya_core::Dimensions;
use tiya_viewer::{ViewerBackground, ViewportTransform};

#[derive(Debug, Default)]
pub struct CanvasInteraction {
    dragging: bool,
    last_cursor: Option<Point>,
}

struct PhotoCanvas<'a> {
    handle: Option<&'a iced_image::Handle>,
    dimensions: Dimensions,
    transform: ViewportTransform,
    background: ViewerBackground,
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

        // Draw viewer background
        match self.background {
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
            let w = self.dimensions.width.max(1) as f32 * self.transform.zoom;
            let h = self.dimensions.height.max(1) as f32 * self.transform.zoom;
            let cx = bounds.width / 2.0 + self.transform.pan_x;
            let cy = bounds.height / 2.0 + self.transform.pan_y;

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

pub fn render_viewer(state: &AppState, tokens: TiyaTokens) -> Element<'_, Message> {
    let session = &state.viewer_session;
    let file_name = session
        .current_path()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("No image loaded");

    let zoom_pct = (session.transform.zoom * 100.0).round() as u32;
    let dims_label = state
        .active_photo
        .as_ref()
        .map(|p| {
            format!(
                "{} • {}×{}",
                p.format.display_name(),
                p.dimensions.width,
                p.dimensions.height
            )
        })
        .unwrap_or_else(|| "—".to_string());

    let toolbar = container(
        row![
            button(text("← Library").size(12))
                .padding([6, 12])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ExitViewer),
            text(file_name).size(14),
            text(dims_label).size(12).color(tokens.text_secondary),
            text(format!("{zoom_pct}%")).size(12).color(tokens.accent),
            Space::new().width(Length::Fill),
            button(text("Prev").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerPrev),
            button(text("Next").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerNext),
            button(text("Fit").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerFit),
            button(text("1:1").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerActualSize),
            button(text("Rot L").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerRotateLeft),
            button(text("Rot R").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerRotateRight),
            button(text("Flip H").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ViewerFlipHorizontal),
            button(text(if session.slideshow_active { "Pause" } else { "Slideshow" }).size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, session.slideshow_active, s))
                .on_press(Message::ViewerToggleSlideshow),
            button(text("Filmstrip").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, session.show_filmstrip, s))
                .on_press(Message::ViewerToggleFilmstrip),
            button(text("Info (I)").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, state.show_info_panel, s))
                .on_press(Message::ViewerToggleInfo),
            button(text("Edit").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::EnterEditor),
            button(text("Fullscreen").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, session.is_fullscreen, s))
                .on_press(Message::ViewerToggleFullscreen),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .padding([10, 14]),
    )
    .width(Length::Fill);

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
        let dims = state
            .active_photo
            .as_ref()
            .map(|p| p.dimensions)
            .unwrap_or(Dimensions::new(1, 1));
        Canvas::new(PhotoCanvas {
            handle: state.active_image_handle.as_ref(),
            dimensions: dims,
            transform: session.transform,
            background: state.settings.viewer_background,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    let main_body: Element<'_, Message> = if state.show_info_panel {
        if let Some(photo) = &state.active_photo {
            row![
                canvas_widget,
                render_metadata_panel(&photo.metadata, tokens),
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            canvas_widget
        }
    } else {
        canvas_widget
    };

    let mut layout = column![toolbar, main_body];
    if session.show_filmstrip && !session.items.is_empty() {
        layout = layout.push(render_filmstrip(session, tokens));
    }

    layout.width(Length::Fill).height(Length::Fill).into()
}
