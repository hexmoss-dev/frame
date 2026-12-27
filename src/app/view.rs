#[cfg(test)]
use std::{cell::Cell, rc::Rc};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use meridian_toolkit::{paint, prelude::*, style};

use crate::{
    details,
    edit::{self, EditSession},
    folder,
    orientation::Turn,
    tr,
};

use super::{DropState, Frame, Message, Picture, UnreadableReason, name};

/// Room around the details, and between their groups and rows.
const DETAILS_SIDES: f32 = 16.0;
const DETAILS_GROUPS: f32 = 12.0;
const DETAILS_ROWS: f32 = 10.0;
/// Concentric inset for the drag-and-drop halo inside the window frame.
const DROP_HALO_INSET: f32 = 8.0;
const DROP_HALO_SQUARE_RADIUS: f32 = 10.0;

#[derive(Clone)]
enum DetailsPanelKey {
    Closed,
    Open {
        path: PathBuf,
        own: Option<(u32, u32)>,
        details: Option<Arc<details::Details>>,
        details_rev: u64,
        clock_24h: bool,
        density: meridian_toolkit::style::Density,
        #[cfg(test)]
        builds: Rc<Cell<usize>>,
    },
}

impl PartialEq for DetailsPanelKey {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Closed, Self::Closed) => true,
            (
                Self::Open {
                    path: a_path,
                    own: a_own,
                    details_rev: a_rev,
                    clock_24h: a_clock,
                    density: a_density,
                    ..
                },
                Self::Open {
                    path: b_path,
                    own: b_own,
                    details_rev: b_rev,
                    clock_24h: b_clock,
                    density: b_density,
                    ..
                },
            ) => {
                a_path == b_path
                    && a_own == b_own
                    && a_rev == b_rev
                    && a_clock == b_clock
                    && a_density == b_density
            }
            _ => false,
        }
    }
}

impl Eq for DetailsPanelKey {}

impl Frame {
    pub(super) fn picture_room(&self, cx: &Context, resting: bool) -> View<Message> {
        if let Some(edit) = &self.edit {
            let text_anchor = edit.writing.as_ref().map(|writing| {
                let pos = edit.image_to_room(writing.at, self.room(), self.zoom);
                edit::view::text_popover(writing, pos)
            });
            return overlay![self.content(), ..text_anchor]
                .expand()
                .clip()
                .on_placed(Message::Placed)
                .on_pointer(Message::EditPointed)
                .on_scroll(Message::Scrolled)
                .on_pinch(Message::Pinched)
                .on_touch(|touch| Some(Message::EditTouched(touch)))
                .role(Role::Group)
                .accessible_name(tr!("picture-accessible-name"))
                .cursor(edit.cursor)
                .into();
        }
        let fullscreen = cx.fullscreen();
        let halo = (self.drop_state == DropState::Hovering).then(|| drop_halo(cx));
        let room = overlay![self.content(), ..halo]
            .expand()
            .clip()
            .on_placed(Message::Placed)
            .on_pointer(Message::Pointed)
            .on_scroll(Message::Scrolled)
            .on_pinch(Message::Pinched)
            .on_drag(Message::Dragged)
            .on_double_tap(Message::Toggle)
            .on_touch_press(Message::Tapped)
            .on_drop(dropped)
            .role(Role::Group)
            .accessible_name(tr!("picture-accessible-name"))
            .cursor(if resting {
                Cursor::Hidden
            } else {
                Cursor::Default
            });
        let room = if self.current().is_some() || fullscreen {
            room.on_double_click(Message::Fullscreen(!fullscreen))
        } else {
            room
        };
        room.into()
    }

    pub(super) fn uses_dark_canvas(&self, fullscreen: bool) -> bool {
        fullscreen
            && self.current().is_some_and(|path| {
                !matches!(self.pictures.get(path), Some(Picture::Unreadable(_)))
            })
    }

    pub(super) fn page(&self, cx: &Context, resting: bool) -> Page<Message> {
        if let Some(edit) = &self.edit {
            return self.edit_page(cx, edit);
        }
        let fullscreen = cx.fullscreen();
        let mut page = Page::new(self.picture_room(cx, resting))
            .key("picture")
            .under_toolbar()
            .toolbar_hidden(resting);
        if self.uses_dark_canvas(fullscreen) {
            page = page.background([0.0, 0.0, 0.0, 1.0]);
        }
        if let Some(path) = self.current() {
            page = page.title(name(path));
            if self.folder.len() > 1 {
                page = page.subtitle(tr!(
                    "picture-position",
                    current = self.at + 1,
                    total = self.folder.len()
                ));
            }
        }
        if self.current().is_some() {
            page = page
                .action(
                    icon_button("go-previous-symbolic", tr!("action-previous-picture"))
                        .enabled(self.at > 0)
                        .on_press(Message::Step(-1)),
                )
                .action(
                    icon_button("go-next-symbolic", tr!("action-next-picture"))
                        .enabled(self.at + 1 < self.folder.len())
                        .on_press(Message::Step(1)),
                );
            if self.is_readable() {
                page = page.action(
                    icon_button("document-edit-symbolic", tr!("action-edit"))
                        .on_press(Message::EditStart),
                );
            }
        }
        if self.current().is_some() || fullscreen {
            page = page.action(if fullscreen {
                icon_button("view-restore-symbolic", tr!("action-leave-fullscreen"))
                    .on_press(Message::Fullscreen(false))
            } else {
                icon_button("view-fullscreen-symbolic", tr!("action-fullscreen"))
                    .on_press(Message::Fullscreen(true))
            });
        }
        page
    }

    fn edit_page(&self, cx: &Context, edit: &EditSession) -> Page<Message> {
        let idle = edit.exporting.is_none();
        let mut page = Page::new(self.picture_room(cx, false))
            .key("picture")
            .under_toolbar()
            .title(name(&edit.path))
            .leading(button(tr!("action-cancel")).on_press(Message::EditCancel))
            .action(
                icon_button("edit-copy-symbolic", tr!("action-copy"))
                    .tooltip(tr!("edit-tooltip-copy"))
                    .enabled(idle)
                    .on_press(Message::EditCopy),
            )
            .action(
                button(tr!("action-save-copy"))
                    .enabled(idle)
                    .on_press(Message::EditSaveCopy),
            )
            .bottom_bar(edit::view::edit_pill(edit));
        if let Some(subtitle) = edit::view::crop_subtitle(edit) {
            page = page.subtitle(subtitle);
        }
        if edit.can_overwrite {
            page = page.action(
                button(tr!("action-save"))
                    .enabled(idle)
                    .on_press(Message::EditSave),
            );
        }
        page = page.action(
            button(tr!("action-done"))
                .suggested()
                .on_press(Message::EditDone),
        );
        if edit.confirming.is_some() {
            page = page.dialog(edit::view::unsaved_dialog(edit));
        }
        page
    }

    pub(super) fn shortcuts(&self) -> Vec<ShortcutSection> {
        let keys = |label: String, bindings: &[&str]| {
            (
                label,
                bindings.iter().map(|key| (*key).to_owned()).collect(),
            )
        };
        if let Some(edit) = &self.edit {
            let mut items = vec![
                keys(tr!("edit-tool-crop"), &["c"]),
                keys(tr!("edit-tool-pen"), &["p"]),
                keys(tr!("edit-tool-highlighter"), &["h"]),
                keys(tr!("edit-tool-arrow"), &["a"]),
                keys(tr!("edit-tool-box"), &["b"]),
                keys(tr!("edit-tool-text"), &["t"]),
                keys(tr!("edit-tool-redact"), &["r"]),
                keys(tr!("edit-tool-step"), &["n"]),
                keys(tr!("action-undo"), &["<Control>z"]),
                keys(tr!("action-redo"), &["<Control><Shift>z", "<Control>y"]),
                keys(tr!("action-copy"), &["<Control>c"]),
                keys(tr!("action-save-copy"), &["<Control><Shift>s"]),
            ];
            if edit.can_overwrite {
                items.push(keys(tr!("action-save"), &["<Control>s"]));
            }
            items.push(keys(tr!("action-cancel"), &["Escape"]));
            return vec![ShortcutSection {
                title: "Frame".to_owned(),
                shortcuts: items,
            }];
        }
        let fullscreen = self.fullscreen.get();
        let mut items = vec![keys(tr!("shortcut-open"), &["<Control>o"])];
        if self.current().is_some() {
            if self.is_readable() {
                items.push(keys(tr!("action-edit"), &["e"]));
            }
            items.push(keys(tr!("action-copy"), &["<Control>c"]));
            if self.turnable() {
                items.push(keys(tr!("action-rotate-right"), &["<Control>r"]));
                items.push(keys(tr!("action-rotate-left"), &["<Control><Shift>r"]));
            }
            items.extend([
                keys(tr!("action-move-to-trash"), &["Delete"]),
                keys(tr!("action-next-picture"), &["Right", "Page_Down"]),
                keys(tr!("action-previous-picture"), &["Left", "Page_Up"]),
                keys(tr!("shortcut-first-picture"), &["Home"]),
                keys(tr!("shortcut-last-picture"), &["End"]),
            ]);
            if self.is_readable() {
                items.extend([
                    keys(tr!("shortcut-zoom-in"), &["plus", "<Control>plus"]),
                    keys(tr!("shortcut-zoom-out"), &["minus", "<Control>minus"]),
                    keys(tr!("shortcut-whole-picture"), &["0", "<Control>0"]),
                    keys(tr!("shortcut-actual-size"), &["1"]),
                ]);
            }
            if fullscreen {
                items.push(keys(tr!("action-leave-fullscreen"), &["F11", "Escape"]));
            } else {
                items.push(keys(tr!("action-fullscreen"), &["F11"]));
            }
        } else if fullscreen {
            items.push(keys(tr!("action-leave-fullscreen"), &["F11", "Escape"]));
        }
        vec![ShortcutSection {
            title: "Frame".to_owned(),
            shortcuts: items,
        }]
    }

    /// The window menu's own sections.
    pub(super) fn menu(&self) -> Vec<Vec<MenuItem<Message>>> {
        if let Some(edit) = &self.edit {
            let idle = edit.exporting.is_none();
            let mut section = vec![
                MenuItem::new(tr!("action-copy"), Message::EditCopy).enabled(idle),
                MenuItem::new(tr!("action-save-copy"), Message::EditSaveCopy).enabled(idle),
            ];
            if edit.can_overwrite {
                section.push(MenuItem::new(tr!("action-save"), Message::EditSave).enabled(idle));
            }
            return vec![section];
        }
        let mut file_section = vec![MenuItem::new(tr!("menu-open"), Message::Choose)];
        if self.current().is_none() {
            return vec![file_section];
        }
        if !self.openers.is_empty() {
            let apps: Vec<_> = (self.openers.iter())
                .map(|app| MenuItem::new(app.name.clone(), Message::OpenWith(app.id.clone())))
                .collect();
            file_section.push(MenuItem::submenu(tr!("menu-open-with"), [apps]));
        }
        let turnable = self.turnable();
        let transform_section = vec![
            MenuItem::new(tr!("action-edit"), Message::EditStart).enabled(self.is_readable()),
            MenuItem::new(
                tr!("action-rotate-left"),
                Message::Turn(Turn::Anticlockwise),
            )
            .enabled(turnable),
            MenuItem::new(tr!("action-rotate-right"), Message::Turn(Turn::Clockwise))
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
        ];
        let share_section = vec![
            MenuItem::new(tr!("action-copy"), Message::Copy),
            MenuItem::new(tr!("action-set-wallpaper"), Message::SetWallpaper)
                .enabled(self.is_readable()),
        ];
        let trash_section =
            vec![MenuItem::new(tr!("action-move-to-trash"), Message::Trash).destructive()];
        vec![
            file_section,
            transform_section,
            share_section,
            trash_section,
        ]
    }

    /// What the picture's room shows: the picture, or what stands for it.
    fn content(&self) -> View<Message> {
        let Some(path) = self.current() else {
            return empty_state("image-x-generic-symbolic", tr!("empty-no-picture-title"))
                .description(tr!("empty-no-picture-description"))
                .action(tr!("menu-open"), Message::Choose)
                .into();
        };
        match self.pictures.get(path) {
            None => spinner().center(),
            Some(Picture::Unreadable(reason)) => {
                let description = match reason {
                    UnreadableReason::NotFound => tr!("empty-unreadable-not-found"),
                    UnreadableReason::PermissionDenied => tr!("empty-unreadable-permission"),
                    UnreadableReason::DamagedOrUnsupported => tr!("empty-unreadable-description"),
                };
                empty_state("image-missing-symbolic", tr!("empty-unreadable-title"))
                    .description(description)
                    .into()
            }
            Some(Picture::Read { frames, .. }) => {
                let edit_image = self
                    .edit
                    .as_ref()
                    .and_then(|edit| edit.source_image.as_ref());
                let larger = (self.larger.as_ref())
                    .filter(|larger| larger.path == path)
                    .and_then(|larger| larger.image.as_ref());
                let frame = edit_image
                    .or(larger)
                    .or_else(|| frames[self.played % frames.len()].0.image());
                self.picture(path, frame)
            }
        }
    }

    /// `image` laid out whole in the picture's room and drawn as it is
    /// zoomed, so that zooming and moving it lays nothing out again.
    fn picture(&self, path: &Path, image: Option<&Image>) -> View<Message> {
        let Some(shown) = self.shown() else {
            return empty();
        };
        let fit = shown.fit();
        let (width, height) = (shown.own.0 * fit, shown.own.1 * fit);
        let base: View<Message> = match image {
            Some(image) => meridian_toolkit::image(image),
            None => empty(),
        };
        let drawn: View<Message> = match &self.edit {
            Some(edit) => overlay![
                base,
                edit::view::canvas_overlay(edit, image, (width, height))
            ]
            .into(),
            None => base,
        };
        let picture = drawn
            .min_size(width, height)
            .max_width(width)
            .max_height(height)
            .center()
            .scale(self.zoom.scale / fit)
            .offset(self.zoom.x + self.swipe, self.zoom.y)
            .accessible_name(name(path))
            .key(path);
        if self.following || self.edit.is_some() {
            picture
        } else {
            picture.animate(Spring::QUICK)
        }
    }

    /// What is known of the picture at `path`: what it shows, of its file,
    /// and of the camera it was taken with.
    pub(super) fn details_panel(&self, path: &Path, cx: &Context) -> View<Message> {
        let key = if self.details_open {
            let own = match self.pictures.get(path) {
                Some(Picture::Read { own, .. }) => Some(*own),
                _ => None,
            };
            let details = self
                .details
                .as_ref()
                .filter(|(read, _)| read == path)
                .map(|(_, details)| Arc::clone(details));
            DetailsPanelKey::Open {
                path: path.to_path_buf(),
                own,
                details,
                details_rev: self.details_rev,
                clock_24h: cx.clock_24h(),
                density: cx.style().density,
                #[cfg(test)]
                builds: Rc::clone(&self.details_builds),
            }
        } else {
            DetailsPanelKey::Closed
        };
        memo(key, render_details_panel)
    }
}

fn render_details_panel(key: &DetailsPanelKey) -> View<Message> {
    let DetailsPanelKey::Open {
        path,
        own,
        details,
        clock_24h,
        #[cfg(test)]
        builds,
        ..
    } = key
    else {
        return empty();
    };
    #[cfg(test)]
    builds.set(builds.get() + 1);
    build_details_panel(path, *own, details.as_deref(), *clock_24h)
}

fn build_details_panel(
    path: &Path,
    own: Option<(u32, u32)>,
    details: Option<&details::Details>,
    clock_24h: bool,
) -> View<Message> {
    let mut file = Vec::new();
    if let Some(own) = own {
        file.push(detail(
            tr!("detail-dimensions"),
            tr!("detail-dimensions-value", width = own.0, height = own.1),
        ));
    }
    let mut camera = Vec::new();
    if let Some(details) = details {
        file.extend((details.bytes).map(|bytes| detail(tr!("detail-size"), details::size(bytes))));
        file.extend(
            (details.modified)
                .map(|at| detail(tr!("detail-modified"), details::written(at, clock_24h))),
        );
        camera.extend(
            (details.taken).map(|at| detail(tr!("detail-taken"), details::written(at, clock_24h))),
        );
        camera.extend((details.camera.clone()).map(|camera| detail(tr!("detail-camera"), camera)));
        camera.extend((details.lens.clone()).map(|lens| detail(tr!("detail-lens"), lens)));
        camera.extend(
            (details.exposure.clone()).map(|exposure| detail(tr!("detail-exposure"), exposure)),
        );
    }
    let folder = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    file.push(detail(
        tr!("detail-folder"),
        details::folder_display(folder),
    ));
    let content = col![
        label(name(path))
            .font(Font::HEADING)
            .wrap()
            .selectable()
            .align(Align::Start, Align::Center),
        divider(),
        column(file)
            .spacing(DETAILS_ROWS)
            .align(Align::Fill, Align::Start),
        ..(!camera.is_empty()).then(divider),
        ..(!camera.is_empty()).then(|| {
            column(camera)
                .spacing(DETAILS_ROWS)
                .align(Align::Fill, Align::Start)
        }),
    ]
    .spacing(DETAILS_GROUPS)
    .align(Align::Fill, Align::Start)
    .margin(Insets::all(DETAILS_SIDES));
    scroll(Axis::Down, content).expand().into()
}

/// `value` under its `title`, as the details show it.
fn detail(title: String, value: String) -> View<Message> {
    col![
        label(title)
            .font(Font::SMALL)
            .opacity(style::DIM)
            .align(Align::Start, Align::Center),
        label(value)
            .wrap()
            .selectable()
            .align(Align::Start, Align::Center),
    ]
    .spacing(2.0)
    .align(Align::Fill, Align::Start)
    .into()
}

/// A hairline between groups of details.
fn divider() -> View<Message> {
    empty()
        .min_size(0.0, 1.0)
        .background(Paint::Foreground(style::LINE))
        .expand_width()
}

fn drop_halo(cx: &Context) -> View<Message> {
    let ws = cx.window_state();
    let edge_snapped = ws.fullscreen || ws.maximized;
    let halo = empty()
        .expand()
        .background(paint::ACCENT_SOFT)
        .border(2.0, paint::ACCENT)
        .margin(Insets::all(DROP_HALO_INSET))
        .fade_transition(Spring::QUICK)
        .hidden_from_access()
        .key("drop-halo");
    if edge_snapped {
        halo.radius(DROP_HALO_SQUARE_RADIUS)
    } else {
        halo.radius_within(style::WINDOW_RADIUS, DROP_HALO_INSET)
    }
}

/// What files carried over the picture's room make of it: the pointer
/// still there under the drag, and the first picture let go of opened,
/// else the first picture in the first other file, as a folder.
fn dropped(carry: DropEvent) -> Option<Message> {
    match carry.phase {
        DropPhase::Over => (carry.carried == DragData::Files)
            .then_some(Message::DropHover(Some((carry.x, carry.y)))),
        DropPhase::Dropped(DropData::Files(uris)) => {
            let paths: Vec<PathBuf> = uris.iter().filter_map(|uri| folder::path_of(uri)).collect();
            if paths.is_empty() {
                return Some(Message::DropHover(None));
            }
            match paths.iter().find(|path| folder::is_picture(path)) {
                Some(picture) => Some(Message::Open(picture.clone())),
                None => Some(Message::OpenDropped(paths)),
            }
        }
        DropPhase::Left | DropPhase::Dropped(_) => Some(Message::DropHover(None)),
    }
}
