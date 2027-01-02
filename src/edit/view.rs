//! Declarative views for Quick Edit mode: floating edit pill bar, live
//! image-space annotations, crop overlay with handles, inline text popover,
//! and unsaved-changes confirmation dialog.

use meridian_toolkit::{
    annotate::{Beneath, Brush, COLORS, CropRect, Size, brush_icon, crop_icon, placed},
    canvas::Color,
    paint,
    prelude::*,
    style::{Style, Tier},
};

use super::{EditSession, EditTool, WritingText};
use crate::{
    app::{Message, name},
    tr,
};

const BUTTON: f32 = 32.0;
const PILL_PADDING: f32 = 6.0;
const PILL_HEIGHT: f32 = BUTTON + 2.0 * PILL_PADDING;
const PILL_SPACING: f32 = 2.0;
const PILL_BOTTOM: f32 = 16.0;
const PILL_SIDES: f32 = 12.0;
const SEPARATOR_SIDES: f32 = 4.0;
const SWATCH: f32 = 16.0;
const SYMBOL: f32 = 16.0;
const CROP_DIM: Color = [0.0, 0.0, 0.0, 0.45];
const WHITE: Color = [1.0; 4];
const HANDLE_RADIUS: f32 = 5.0;
const UNSAVED_ACTION_SPACING: f32 = 10.0;

/// Compact floating pill bar holding Crop, all seven brushes, five colors,
/// three sizes, and Undo/Redo.
pub fn edit_pill(edit: &EditSession) -> View<Message> {
    let mut items: Vec<View<Message>> = Vec::with_capacity(24);
    push_tool_buttons(edit, &mut items);
    items.push(separator());
    push_color_buttons(edit, &mut items);
    items.push(separator());
    push_size_buttons(edit, &mut items);
    items.push(separator());
    push_history_buttons(edit, &mut items);

    let strip = scroll(
        Axis::Across,
        row(items)
            .spacing(PILL_SPACING)
            .align(Align::Center, Align::Center),
    )
    .max_content_size(f32::INFINITY)
    .hide_scrollbar();
    let bar = floating_surface(strip, Insets::all(PILL_PADDING))
        .radius(meridian_toolkit::style::control_radius(PILL_HEIGHT))
        .role(Role::Group)
        .accessible_name(tr!("action-edit"))
        .key("quick-edit-pill");

    bar.align(Align::Center, Align::End)
        .margin(Insets {
            top: 0.0,
            right: PILL_SIDES,
            bottom: PILL_BOTTOM,
            left: PILL_SIDES,
        })
        .slide_fade_transition(Spring::SWIFT, 0.0, 16.0)
}

fn push_tool_buttons(edit: &EditSession, items: &mut Vec<View<Message>>) {
    items.push(
        pill_button(
            with_style(|style| crop_icon(pill_foreground(style))),
            tr!("edit-tool-crop"),
            tooltip_key(tr!("edit-tool-crop"), "C"),
            edit.tool == Some(EditTool::Crop),
            true,
            Message::EditToggleTool(EditTool::Crop),
        )
        .key("edit-crop"),
    );
    items.push(separator());
    for brush in Brush::ALL {
        let (title, key) = brush_meta(brush);
        items.push(
            pill_button(
                with_style(move |style| brush_icon(brush, pill_foreground(style))),
                title.clone(),
                tooltip_key(title, key),
                edit.tool == Some(EditTool::Brush(brush)),
                true,
                Message::EditToggleTool(EditTool::Brush(brush)),
            )
            .key(("edit-brush", brush)),
        );
    }
}

fn push_color_buttons(edit: &EditSession, items: &mut Vec<View<Message>>) {
    for (index, palette) in COLORS.into_iter().enumerate() {
        let title = color_label(palette.name);
        let swatch = empty()
            .min_size(SWATCH, SWATCH)
            .radius(meridian_toolkit::style::control_radius(SWATCH))
            .background(palette.color)
            .border(1.0, Paint::Foreground(0.3));
        items.push(
            pill_button(
                swatch,
                title.clone(),
                title,
                edit.color == index,
                true,
                Message::EditColor(index),
            )
            .key(("edit-color", index)),
        );
    }
}

fn push_size_buttons(edit: &EditSession, items: &mut Vec<View<Message>>) {
    for size in Size::ALL {
        let title = size_label(size);
        let dot = empty()
            .min_size(size.dot(), size.dot())
            .radius(size.dot() * 0.5)
            .background(Paint::Foreground(1.0));
        items.push(
            pill_button(
                dot,
                title.clone(),
                title,
                edit.size == size,
                true,
                Message::EditSize(size),
            )
            .key(("edit-size", size)),
        );
    }
}

fn push_history_buttons(edit: &EditSession, items: &mut Vec<View<Message>>) {
    items.push(
        pill_button(
            icon("edit-undo-symbolic", SYMBOL).into(),
            tr!("action-undo"),
            tr!("edit-tooltip-undo"),
            false,
            edit.doc.can_undo(),
            Message::EditUndo,
        )
        .key("edit-undo"),
    );
    items.push(
        pill_button(
            icon("edit-redo-symbolic", SYMBOL).into(),
            tr!("action-redo"),
            tr!("edit-tooltip-redo"),
            false,
            edit.doc.can_redo(),
            Message::EditRedo,
        )
        .key("edit-redo"),
    );
}

/// Live annotations and crop overlay drawn inside the scaled picture frame.
pub fn canvas_overlay(
    edit: &EditSession,
    image: Option<&Image>,
    view_size: (f32, f32),
) -> View<Message> {
    let own = (edit.own.0 as f32, edit.own.1 as f32);
    let beneath = image.map(|picture| Beneath {
        picture,
        place: [0.0, 0.0, own.0, own.1],
    });
    let mut layers: Vec<View<Message>> = edit
        .doc
        .visible_marks()
        .map(|mark| mark.view_scaled(beneath.as_ref(), (0.0, 0.0), own, view_size))
        .collect();
    if let Some(crop) = edit.doc.effective_crop() {
        let show_handles = edit.tool == Some(EditTool::Crop);
        layers.extend(crop_overlay(crop, own, view_size, show_handles));
    }
    overlay(layers)
        .min_size(view_size.0, view_size.1)
        .max_width(view_size.0)
        .max_height(view_size.1)
        .clip()
        .into()
}

/// Inline text annotation entry popover anchored at `anchor` in `picture_room`
/// logical coordinates.
pub fn text_popover(writing: &WritingText, (x, y): (f32, f32)) -> View<Message> {
    let field = overlay![
        entry(&writing.text)
            .placeholder(tr!("edit-text-placeholder"))
            .on_input(Message::EditTextChanged)
            .on_submit(Message::EditTextCommit)
            .focus_on_show()
            .min_size(180.0, 0.0)
    ]
    .margin(Insets::all(PILL_PADDING));
    placed(
        empty()
            .min_size(1.0, 1.0)
            .popover(Side::Bottom, field)
            .on_popover_dismissed(Message::EditTextCancel),
        x,
        y,
    )
}

/// Modal unsaved-changes confirmation alert shown when canceling or finishing
/// with dirty edits.
pub fn unsaved_dialog(edit: &EditSession) -> View<Message> {
    let actions = col![
        button(tr!("action-save-copy"))
            .large()
            .suggested()
            .expand_width()
            .on_press(Message::EditConfirmSaveCopy)
            .key("unsaved-save-copy"),
        button(tr!("edit-discard"))
            .large()
            .destructive()
            .expand_width()
            .on_press(Message::EditDiscard)
            .key("unsaved-discard"),
    ]
    .spacing(UNSAVED_ACTION_SPACING);

    alert(tr!("edit-unsaved-title"))
        .body(tr!("edit-unsaved-body", name = name(&edit.path)))
        .content(actions)
        .answer(
            tr!("edit-keep-editing"),
            Answer::Plain,
            Message::EditDismissConfirm,
        )
        .escape(Message::EditDismissConfirm)
        .into()
}

fn crop_overlay(
    crop: CropRect,
    own: (f32, f32),
    view_size: (f32, f32),
    show_handles: bool,
) -> Vec<View<Message>> {
    let sx = view_size.0 / own.0.max(1.0);
    let sy = view_size.1 / own.1.max(1.0);
    let left = (crop.x * sx).clamp(0.0, view_size.0);
    let top = (crop.y * sy).clamp(0.0, view_size.1);
    let width = (crop.width * sx).clamp(1.0, (view_size.0 - left).max(1.0));
    let height = (crop.height * sy).clamp(1.0, (view_size.1 - top).max(1.0));
    let right = (left + width).min(view_size.0);
    let bottom = (top + height).min(view_size.1);

    let mut views = Vec::with_capacity(if show_handles { 13 } else { 5 });
    let band =
        |x: f32, y: f32, w: f32, h: f32| placed(empty().min_size(w, h).background(CROP_DIM), x, y);
    if top > 0.0 {
        views.push(band(0.0, 0.0, view_size.0, top));
    }
    if bottom < view_size.1 {
        views.push(band(0.0, bottom, view_size.0, view_size.1 - bottom));
    }
    if left > 0.0 {
        views.push(band(0.0, top, left, bottom - top));
    }
    if right < view_size.0 {
        views.push(band(right, top, view_size.0 - right, bottom - top));
    }
    views.push(placed(
        empty().min_size(width, height).border(2.0, WHITE),
        left,
        top,
    ));
    if show_handles {
        let scaled_crop = CropRect::new(left, top, width, height);
        for (_, (hx, hy)) in scaled_crop.handle_points() {
            views.push(placed(
                empty()
                    .min_size(HANDLE_RADIUS * 2.0, HANDLE_RADIUS * 2.0)
                    .radius(HANDLE_RADIUS)
                    .background(WHITE)
                    .border(1.0, [0.0, 0.0, 0.0, 0.35]),
                hx - HANDLE_RADIUS,
                hy - HANDLE_RADIUS,
            ));
        }
    }
    views
}

fn pill_button(
    content: View<Message>,
    accessible: String,
    tooltip: String,
    active: bool,
    enabled: bool,
    pressed: Message,
) -> View<Message> {
    let base = overlay![content.align(Align::Center, Align::Center)]
        .min_size(BUTTON, BUTTON)
        .radius_within(
            meridian_toolkit::style::control_radius(PILL_HEIGHT),
            PILL_PADDING,
        )
        .hover_background(Paint::Foreground(0.1))
        .pressed_background(Paint::Foreground(0.2))
        .color_transition(Spring::QUICK)
        .role(Role::Button)
        .accessible_name(accessible)
        .tooltip(tooltip)
        .enabled(enabled)
        .on_press(pressed);
    if active {
        base.background(paint::ACCENT_SOFT)
            .border(1.5, paint::ACCENT)
            .into()
    } else {
        base.into()
    }
}

fn separator() -> View<Message> {
    empty()
        .min_size(1.0, 20.0)
        .background(Paint::Foreground(0.15))
        .margin(Insets {
            top: 0.0,
            right: SEPARATOR_SIDES,
            bottom: 0.0,
            left: SEPARATOR_SIDES,
        })
}

fn pill_foreground(style: &Style) -> Color {
    if style.glass || style.app_glass() {
        if style.app_glass() && !style.glass {
            style.app_glass_surface(Tier::Bar).foreground
        } else {
            style.glass(Tier::Bar).foreground
        }
    } else {
        style.sidebar.foreground
    }
}

fn tooltip_key(label: String, key: &str) -> String {
    tr!("edit-tooltip-key", label = label, key = key)
}

pub(crate) fn brush_meta(brush: Brush) -> (String, &'static str) {
    match brush {
        Brush::Pen => (tr!("edit-tool-pen"), "P"),
        Brush::Highlighter => (tr!("edit-tool-highlighter"), "H"),
        Brush::Arrow => (tr!("edit-tool-arrow"), "A"),
        Brush::Box => (tr!("edit-tool-box"), "B"),
        Brush::Text => (tr!("edit-tool-text"), "T"),
        Brush::Redact => (tr!("edit-tool-redact"), "R"),
        Brush::Step => (tr!("edit-tool-step"), "N"),
    }
}

pub(crate) fn color_label(color_name: &str) -> String {
    match color_name {
        "red" => tr!("edit-color-red"),
        "yellow" => tr!("edit-color-yellow"),
        "green" => tr!("edit-color-green"),
        "blue" => tr!("edit-color-blue"),
        _ => tr!("edit-color-black"),
    }
}

pub(crate) fn size_label(size: Size) -> String {
    match size {
        Size::Small => tr!("edit-size-small"),
        Size::Medium => tr!("edit-size-medium"),
        Size::Large => tr!("edit-size-large"),
    }
}

/// Crop dimension subtitle formatted as `W × H` when a crop is active.
pub fn crop_subtitle(edit: &EditSession) -> Option<String> {
    let crop = edit.doc.effective_crop()?;
    let (_, _, width, height) = crop.to_pixel_bounds(edit.own)?;
    Some(format!("{width} × {height}"))
}
