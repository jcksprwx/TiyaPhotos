use crate::messages::Message;
use crate::state::AppState;
use crate::theme::{card_container_style, pill_button_style, TiyaTokens};
use iced::widget::{
    button, column, container, image as iced_image, row, rule, scrollable, slider, text, Space,
};
use iced::{Alignment, ContentFit, Element, Length};
use tiya_editor::CropRect;

pub fn render_editor(state: &AppState, tokens: TiyaTokens) -> Element<'_, Message> {
    let adj = *state.edit_history.current();

    let toolbar = container(
        row![
            button(text("← Viewer").size(12))
                .padding([6, 12])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::ExitEditor),
            text("Photo Editor").size(16),
            Space::new().width(Length::Fill),
            button(text("Undo").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press_maybe(state.edit_history.can_undo().then_some(Message::EditorUndo)),
            button(text("Redo").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press_maybe(state.edit_history.can_redo().then_some(Message::EditorRedo)),
            button(
                text(if state.editor_show_before {
                    "Showing: Before"
                } else {
                    "Before / After"
                })
                .size(12),
            )
            .padding([6, 10])
            .style(move |_t, s| pill_button_style(tokens, state.editor_show_before, s))
            .on_press(Message::EditorToggleBeforeAfter),
            button(text("Reset").size(12))
                .padding([6, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press(Message::EditorReset),
            button(text("Save Copy / Export...").size(12))
                .padding([6, 14])
                .style(move |_t, s| pill_button_style(tokens, true, s))
                .on_press(Message::EditorSaveCopyDialog),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .padding([10, 16]),
    )
    .width(Length::Fill);

    let preview_handle = if state.editor_show_before {
        state.active_image_handle.as_ref()
    } else {
        state
            .edited_image_handle
            .as_ref()
            .or(state.active_image_handle.as_ref())
    };

    let preview: Element<'_, Message> = if let Some(h) = preview_handle {
        container(
            iced_image(h.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Contain),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    } else {
        container(text("No photo loaded").size(14))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
    };

    let mut sliders = column![
        text("Light & Tone").size(14),
        adj_slider("Exposure", adj.exposure, -2.0..=2.0, 0.05, move |v| {
            let mut next = adj;
            next.exposure = v;
            Message::EditorUpdate(next)
        }),
        adj_slider("Brightness", adj.brightness, -1.0..=1.0, 0.02, move |v| {
            let mut next = adj;
            next.brightness = v;
            Message::EditorUpdate(next)
        }),
        adj_slider("Contrast", adj.contrast, -1.0..=1.0, 0.02, move |v| {
            let mut next = adj;
            next.contrast = v;
            Message::EditorUpdate(next)
        }),
        adj_slider("Highlights", adj.highlights, -1.0..=1.0, 0.02, move |v| {
            let mut next = adj;
            next.highlights = v;
            Message::EditorUpdate(next)
        }),
        adj_slider("Shadows", adj.shadows, -1.0..=1.0, 0.02, move |v| {
            let mut next = adj;
            next.shadows = v;
            Message::EditorUpdate(next)
        }),
        rule::horizontal(1),
        text("Color & White Balance").size(14),
        adj_slider("Saturation", adj.saturation, -1.0..=1.0, 0.02, move |v| {
            let mut next = adj;
            next.saturation = v;
            Message::EditorUpdate(next)
        }),
        adj_slider("Temperature", adj.temperature, -1.0..=1.0, 0.02, move |v| {
            let mut next = adj;
            next.temperature = v;
            Message::EditorUpdate(next)
        }),
        adj_slider("Tint", adj.tint, -1.0..=1.0, 0.02, move |v| {
            let mut next = adj;
            next.tint = v;
            Message::EditorUpdate(next)
        }),
        rule::horizontal(1),
        text("Detail").size(14),
        adj_slider("Sharpening", adj.sharpening, 0.0..=1.0, 0.02, move |v| {
            let mut next = adj;
            next.sharpening = v;
            Message::EditorUpdate(next)
        }),
        adj_slider(
            "Noise Reduction",
            adj.noise_reduction,
            0.0..=1.0,
            0.02,
            move |v| {
                let mut next = adj;
                next.noise_reduction = v;
                Message::EditorUpdate(next)
            }
        ),
        rule::horizontal(1),
        text("Geometry & Crop").size(14),
        row![
            button(text("Rot L").size(11))
                .padding([5, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press({
                    let mut next = adj;
                    next.rotation_quarters = (next.rotation_quarters + 3) % 4;
                    Message::EditorUpdate(next)
                }),
            button(text("Rot R").size(11))
                .padding([5, 10])
                .style(move |_t, s| pill_button_style(tokens, false, s))
                .on_press({
                    let mut next = adj;
                    next.rotation_quarters = (next.rotation_quarters + 1) % 4;
                    Message::EditorUpdate(next)
                }),
            button(text("Flip H").size(11))
                .padding([5, 10])
                .style(move |_t, s| pill_button_style(tokens, adj.flip_horizontal, s))
                .on_press({
                    let mut next = adj;
                    next.flip_horizontal = !next.flip_horizontal;
                    Message::EditorUpdate(next)
                }),
            button(text("Flip V").size(11))
                .padding([5, 10])
                .style(move |_t, s| pill_button_style(tokens, adj.flip_vertical, s))
                .on_press({
                    let mut next = adj;
                    next.flip_vertical = !next.flip_vertical;
                    Message::EditorUpdate(next)
                }),
        ]
        .spacing(6),
        row![
            crop_btn("Full", CropRect::default(), adj, tokens),
            crop_btn(
                "Center 80%",
                CropRect {
                    x: 0.1,
                    y: 0.1,
                    width: 0.8,
                    height: 0.8
                },
                adj,
                tokens
            ),
            crop_btn(
                "16:9",
                CropRect {
                    x: 0.0,
                    y: 0.125,
                    width: 1.0,
                    height: 0.75
                },
                adj,
                tokens
            ),
        ]
        .spacing(6),
    ]
    .spacing(10);

    if let Some(status) = &state.editor_status {
        sliders = sliders.push(text(status).size(12).color(tokens.accent));
    }

    let sidebar = container(scrollable(sliders).height(Length::Fill))
        .width(Length::Fixed(310.0))
        .height(Length::Fill)
        .padding(16)
        .style(move |_t| card_container_style(tokens));

    column![
        toolbar,
        rule::horizontal(1),
        row![preview, sidebar]
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn adj_slider<'a>(
    label: &'a str,
    val: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    column![
        row![
            text(label).size(12),
            Space::new().width(Length::Fill),
            text(format!("{val:+.2}")).size(12),
        ],
        slider(range, val, on_change).step(step),
    ]
    .spacing(2)
    .into()
}

fn crop_btn<'a>(
    label: &'a str,
    rect: CropRect,
    adj: tiya_editor::EditAdjustments,
    tokens: TiyaTokens,
) -> Element<'a, Message> {
    let active = adj.crop == rect;
    let mut next = adj;
    next.crop = rect;
    button(text(label).size(11))
        .padding([5, 10])
        .style(move |_t, s| pill_button_style(tokens, active, s))
        .on_press(Message::EditorUpdate(next))
        .into()
}
