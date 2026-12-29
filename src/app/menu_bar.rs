//! Global menu bar definitions for Frame's viewer and Quick Edit modes,
//! published over `meridian-app-menu-v1` and folded into the in-window menu
//! when no panel host is active.

use meridian_toolkit::{
    MenuItem, TopMenu,
    annotate::{Brush, COLORS, Size},
};

use crate::{
    edit::{self, EditSession, EditTool},
    orientation::Turn,
    tr,
};

use super::{Frame, KEY_ZOOM, Message};

pub(super) fn quick_menu(frame: &Frame) -> Vec<Vec<MenuItem<Message>>> {
    if frame.edit.is_some() {
        return Vec::new();
    }
    let open = vec![MenuItem::new(tr!("menu-open"), Message::Choose)];
    if frame.current().is_none() {
        return vec![open];
    }
    let quick = vec![
        MenuItem::new(tr!("action-set-wallpaper"), Message::SetWallpaper)
            .enabled(frame.is_readable()),
        MenuItem::new(tr!("action-move-to-trash"), Message::Trash).destructive(),
    ];
    vec![open, quick]
}

pub(super) fn build(frame: &Frame, fullscreen: bool) -> Vec<TopMenu<Message>> {
    vec![
        viewer_file_menu(frame),
        viewer_edit_menu(frame),
        viewer_view_menu(frame, fullscreen),
        viewer_go_menu(frame),
    ]
}

pub(super) fn build_edit(edit: &EditSession) -> Vec<TopMenu<Message>> {
    vec![
        edit_file_menu(edit),
        edit_edit_menu(edit),
        edit_tools_menu(edit),
        edit_view_menu(),
    ]
}

fn viewer_file_menu(frame: &Frame) -> TopMenu<Message> {
    let has_picture = frame.current().is_some();
    let mut open_section =
        vec![MenuItem::new(tr!("menu-open"), Message::Choose).shortcut("<Control>o")];
    if has_picture && !frame.openers.is_empty() {
        let apps: Vec<_> = frame
            .openers
            .iter()
            .map(|app| MenuItem::new(app.name.clone(), Message::OpenWith(app.id.clone())))
            .collect();
        open_section.push(MenuItem::submenu(tr!("menu-open-with"), [apps]));
    }
    TopMenu::new(
        tr!("menu-file"),
        [
            open_section,
            vec![
                MenuItem::new(tr!("action-set-wallpaper"), Message::SetWallpaper)
                    .enabled(frame.is_readable()),
            ],
            vec![
                MenuItem::new(tr!("action-move-to-trash"), Message::Trash)
                    .shortcut("Delete")
                    .enabled(has_picture)
                    .destructive(),
            ],
        ],
    )
    .mnemonic('f')
}

fn viewer_edit_menu(frame: &Frame) -> TopMenu<Message> {
    let has_picture = frame.current().is_some();
    let turnable = frame.turnable();
    TopMenu::new(
        tr!("menu-edit"),
        [
            vec![
                MenuItem::new(tr!("action-copy"), Message::Copy)
                    .shortcut("<Control>c")
                    .enabled(has_picture),
            ],
            vec![
                MenuItem::new(tr!("menu-quick-edit"), Message::EditStart)
                    .shortcut("e")
                    .enabled(frame.is_readable()),
            ],
            vec![
                MenuItem::new(
                    tr!("action-rotate-left"),
                    Message::Turn(Turn::Anticlockwise),
                )
                .shortcut("<Control><Shift>r")
                .enabled(turnable),
                MenuItem::new(tr!("action-rotate-right"), Message::Turn(Turn::Clockwise))
                    .shortcut("<Control>r")
                    .enabled(turnable),
                MenuItem::new(
                    tr!("action-flip-horizontally"),
                    Message::Turn(Turn::Horizontally),
                )
                .enabled(turnable),
                MenuItem::new(
                    tr!("action-flip-vertically"),
                    Message::Turn(Turn::Vertically),
                )
                .enabled(turnable),
            ],
        ],
    )
    .mnemonic('e')
}

fn zoom_items(enabled: bool) -> Vec<MenuItem<Message>> {
    vec![
        MenuItem::new(tr!("shortcut-zoom-in"), Message::ZoomBy(KEY_ZOOM))
            .shortcut("<Control>plus")
            .enabled(enabled),
        MenuItem::new(tr!("shortcut-zoom-out"), Message::ZoomBy(1.0 / KEY_ZOOM))
            .shortcut("<Control>minus")
            .enabled(enabled),
        MenuItem::new(tr!("shortcut-whole-picture"), Message::Whole)
            .shortcut("<Control>0")
            .enabled(enabled),
        MenuItem::new(tr!("shortcut-actual-size"), Message::Actual)
            .shortcut("1")
            .enabled(enabled),
    ]
}

fn viewer_view_menu(frame: &Frame, fullscreen: bool) -> TopMenu<Message> {
    let has_picture = frame.current().is_some();
    TopMenu::new(
        tr!("menu-view"),
        [
            zoom_items(frame.is_readable()),
            vec![
                MenuItem::new(tr!("menu-details"), Message::Details)
                    .checked(frame.details_open)
                    .shortcut("F8")
                    .enabled(has_picture),
                MenuItem::new(tr!("action-fullscreen"), Message::Fullscreen(!fullscreen))
                    .checked(fullscreen)
                    .shortcut("F11")
                    .enabled(has_picture || fullscreen),
            ],
        ],
    )
    .mnemonic('v')
}

fn viewer_go_menu(frame: &Frame) -> TopMenu<Message> {
    let has_picture = frame.current().is_some();
    let has_prev = has_picture && frame.at > 0;
    let has_next = has_picture && frame.at + 1 < frame.folder.len();
    TopMenu::new(
        tr!("menu-go"),
        [
            vec![
                MenuItem::new(tr!("action-previous-picture"), Message::Step(-1))
                    .shortcut("Left")
                    .enabled(has_prev),
                MenuItem::new(tr!("action-next-picture"), Message::Step(1))
                    .shortcut("Right")
                    .enabled(has_next),
            ],
            vec![
                MenuItem::new(tr!("shortcut-first-picture"), Message::First)
                    .shortcut("Home")
                    .enabled(has_prev),
                MenuItem::new(tr!("shortcut-last-picture"), Message::Last)
                    .shortcut("End")
                    .enabled(has_next),
            ],
        ],
    )
    .mnemonic('g')
}

fn edit_file_menu(edit: &EditSession) -> TopMenu<Message> {
    let idle = edit.exporting.is_none();
    let mut save_section = Vec::new();
    if edit.can_overwrite {
        save_section.push(
            MenuItem::new(tr!("action-save"), Message::EditSave)
                .shortcut("<Control>s")
                .enabled(idle),
        );
    }
    save_section.push(
        MenuItem::new(tr!("action-save-copy"), Message::EditSaveCopy)
            .shortcut("<Control><Shift>s")
            .enabled(idle),
    );
    TopMenu::new(
        tr!("menu-file"),
        [
            save_section,
            vec![
                MenuItem::new(tr!("action-done"), Message::EditDone),
                MenuItem::new(tr!("action-cancel"), Message::EditCancel).shortcut("Escape"),
            ],
        ],
    )
    .mnemonic('f')
}

fn edit_edit_menu(edit: &EditSession) -> TopMenu<Message> {
    let idle = edit.exporting.is_none();
    TopMenu::new(
        tr!("menu-edit"),
        [
            vec![
                MenuItem::new(tr!("action-undo"), Message::EditUndo)
                    .shortcut("<Control>z")
                    .enabled(edit.doc.can_undo()),
                MenuItem::new(tr!("action-redo"), Message::EditRedo)
                    .shortcut("<Control><Shift>z")
                    .enabled(edit.doc.can_redo()),
            ],
            vec![
                MenuItem::new(tr!("action-copy"), Message::EditCopy)
                    .shortcut("<Control>c")
                    .enabled(idle),
            ],
        ],
    )
    .mnemonic('e')
}

fn edit_tools_menu(edit: &EditSession) -> TopMenu<Message> {
    let mut tools = Vec::with_capacity(Brush::ALL.len() + 1);
    tools.push(
        MenuItem::new(
            tr!("edit-tool-crop"),
            Message::EditSelectTool(EditTool::Crop),
        )
        .radio(edit.tool == Some(EditTool::Crop))
        .shortcut("c"),
    );
    for brush in Brush::ALL {
        let (label, key) = edit::view::brush_meta(brush);
        tools.push(
            MenuItem::new(label, Message::EditSelectTool(EditTool::Brush(brush)))
                .radio(edit.tool == Some(EditTool::Brush(brush)))
                .shortcut(key),
        );
    }
    let colors: Vec<MenuItem<Message>> = COLORS
        .into_iter()
        .enumerate()
        .map(|(index, palette)| {
            MenuItem::new(
                edit::view::color_label(palette.name),
                Message::EditColor(index),
            )
            .radio(edit.color == index)
        })
        .collect();
    let sizes: Vec<MenuItem<Message>> = Size::ALL
        .into_iter()
        .map(|size| {
            MenuItem::new(edit::view::size_label(size), Message::EditSize(size))
                .radio(edit.size == size)
        })
        .collect();
    TopMenu::new(
        tr!("menu-tools"),
        [
            tools,
            vec![
                MenuItem::submenu(tr!("menu-color"), [colors]),
                MenuItem::submenu(tr!("menu-size"), [sizes]),
            ],
        ],
    )
    .mnemonic('t')
}

fn edit_view_menu() -> TopMenu<Message> {
    TopMenu::new(tr!("menu-view"), [zoom_items(true)]).mnemonic('v')
}

#[cfg(test)]
mod tests;
