use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use meridian_toolkit::{Pixels, Touch, files};

use crate::{
    decoded,
    edit::{
        ConfirmIntent, EditSession, EditTool, PendingExport,
        encode::{
            EncodeFormat, can_overwrite_in_place, encode_pixels, suggested_copy_name, write_copy,
            write_overwrite,
        },
    },
    folder, tr,
};

use super::{ActionError, Frame, Message, Picture, ReadFailure, name};

impl Frame {
    pub(super) fn apply_edit(&mut self, message: Message) -> bool {
        match message {
            Message::EditStart => self.start_edit(),
            Message::EditSourceLoaded(path, generation, loaded, writable) => {
                self.finish_edit_source(&path, generation, loaded, writable)
            }
            Message::EditToggleTool(tool) => self.edit_toggle_tool(tool),
            Message::EditSelectTool(tool) => self.edit_select_tool(tool),
            Message::EditColor(color) => self.edit_color(color),
            Message::EditSize(size) => self.edit_size(size),
            Message::EditUndo => self.edit.as_mut().is_some_and(|edit| edit.doc.undo()),
            Message::EditRedo => self.edit.as_mut().is_some_and(|edit| edit.doc.redo()),
            Message::EditTouched(touch) => self.edit_touched(touch),
            Message::EditPointed(at) => self.edit_pointed(at),
            Message::EditTextChanged(text) => self.edit_text_changed(text),
            Message::EditTextCommit => self.edit.as_mut().is_some_and(EditSession::commit_text),
            Message::EditTextCancel => self
                .edit
                .as_mut()
                .is_some_and(|edit| edit.writing.take().is_some()),
            Message::EditCopy => self.edit_copy(),
            Message::EditCopied(encoded) => self.finish_edit_copy(encoded),
            Message::EditSaveCopy => self.edit_save_copy_choose(None),
            Message::EditSaveCopyChosen(chosen) => self.finish_edit_save_copy_chosen(chosen),
            Message::EditSavedCopy(dest, rev, result) => {
                self.finish_edit_save_copy(dest, rev, result)
            }
            Message::EditSave => self.edit_save_overwrite(),
            Message::EditSavedOverwrite(path, revision, result) => {
                self.finish_edit_save_overwrite(&path, revision, result)
            }
            Message::EditCancel | Message::EditDone => {
                self.edit_request_exit(ConfirmIntent::ExitEdit)
            }
            Message::EditRequestClose => self.edit_request_exit(ConfirmIntent::CloseWindow),
            Message::EditDismissConfirm => self
                .edit
                .as_mut()
                .is_some_and(|edit| edit.confirming.take().is_some()),
            Message::EditDiscard => self.edit_discard(),
            Message::EditConfirmSaveCopy => {
                let intent = self.edit.as_ref().and_then(|edit| edit.confirming);
                self.edit_save_copy_choose(intent)
            }
            _ => false,
        }
    }

    fn edit_color(&mut self, color: usize) -> bool {
        let Some(edit) = self.edit.as_mut() else {
            return false;
        };
        if edit.color == color {
            return false;
        }
        edit.color = color;
        true
    }

    fn edit_size(&mut self, size: meridian_toolkit::annotate::Size) -> bool {
        let Some(edit) = self.edit.as_mut() else {
            return false;
        };
        if edit.size == size {
            return false;
        }
        edit.size = size;
        true
    }

    fn edit_text_changed(&mut self, text: String) -> bool {
        let Some(writing) = self.edit.as_mut().and_then(|edit| edit.writing.as_mut()) else {
            return false;
        };
        writing.text = text;
        true
    }

    pub(super) fn start_edit(&mut self) -> bool {
        if self.edit.is_some() {
            return false;
        }
        let Some(path) = self.current().map(Path::to_owned) else {
            return false;
        };
        let Some(Picture::Read {
            own,
            drawing,
            frames,
            ..
        }) = self.pictures.get(&path)
        else {
            return false;
        };
        let (own, drawing, frame_count) = (*own, *drawing, frames.len());
        let animated = frame_count > 1;
        let frame_index = if frame_count == 0 {
            0
        } else {
            self.played % frame_count
        };
        self.ticking = None;
        self.following = false;
        self.swipe = 0.0;
        let generation = self.next_generation();
        let read_path = path.clone();
        let task = self.sender.spawn(async move {
            let loaded =
                decoded::frame_pixels(read_path.clone(), own, frame_index, drawing, animated)
                    .await
                    .map(Arc::new)
                    .map_err(|error| ReadFailure::from_load_error(&error));
            let check_path = read_path.clone();
            let writable =
                blocking::unblock(move || can_overwrite_in_place(&check_path, drawing, animated))
                    .await;
            Message::EditSourceLoaded(read_path, generation, loaded, writable)
        });
        let mut session = EditSession::new(path, own, drawing, animated);
        session.loading = Some((generation, task));
        self.edit = Some(session);
        true
    }

    pub(super) fn finish_edit_source(
        &mut self,
        path: &Path,
        generation: u64,
        loaded: Result<Arc<Pixels>, ReadFailure>,
        can_overwrite: bool,
    ) -> bool {
        let matches = self.edit.as_ref().is_some_and(|edit| {
            edit.path == path
                && edit
                    .loading
                    .as_ref()
                    .is_some_and(|(expected, _)| *expected == generation)
        });
        if !matches {
            return false;
        }
        let uploaded = match &loaded {
            Ok(pixels) => self.display.as_ref().and_then(|display| {
                display.image_from_pixels(pixels.width, pixels.height, pixels.stride, &pixels.bytes)
            }),
            Err(_) => None,
        };
        let (resized, pending) = {
            let Some(edit) = self.edit.as_mut() else {
                return false;
            };
            edit.loading = None;
            match loaded {
                Ok(pixels) => {
                    let next_own = (pixels.width, pixels.height);
                    let resized = edit.own != next_own;
                    edit.own = next_own;
                    edit.source_pixels = Some(pixels);
                    edit.source_image = uploaded;
                    edit.can_overwrite = can_overwrite;
                    (resized, edit.pending_export.take())
                }
                Err(error) => {
                    tracing::warn!("cannot prepare {} for editing: {error}", path.display());
                    edit.pending_export = None;
                    self.sender
                        .toast(tr!("toast-cannot-load-edit", name = name(path)));
                    (false, None)
                }
            }
        };
        if resized {
            self.fit();
        }
        if let Some(export) = pending {
            self.run_pending_export(export);
        }
        true
    }

    pub(super) fn edit_touched(&mut self, touch: Touch) -> bool {
        let Some(shown) = self.shown() else {
            return false;
        };
        let room = self.room();
        let mut zoom = self.zoom;
        let Some(edit) = self.edit.as_mut() else {
            return false;
        };
        let changed = edit.handle_touch(touch, room, &mut zoom, shown);
        if zoom != self.zoom {
            self.following = true;
            self.zoom = zoom;
        }
        changed
    }

    pub(super) fn edit_pointed(&mut self, at: Option<(f32, f32)>) -> bool {
        self.pointer = at;
        let Some(shown) = self.shown() else {
            return false;
        };
        let local = at.map(|(x, y)| {
            self.place
                .map_or((x, y), |place| (x - place.x, y - place.y))
        });
        let room = self.room();
        let zoom = self.zoom;
        let Some(edit) = self.edit.as_mut() else {
            return false;
        };
        edit.handle_hover(local, room, zoom, shown)
    }

    pub(super) fn edit_toggle_tool(&mut self, tool: EditTool) -> bool {
        let Some(edit) = self.edit.as_mut() else {
            return false;
        };
        edit.toggle_tool(tool);
        true
    }

    pub(super) fn edit_select_tool(&mut self, tool: EditTool) -> bool {
        let Some(edit) = self.edit.as_mut() else {
            return false;
        };
        edit.select_tool(tool);
        true
    }

    pub(super) fn edit_copy(&mut self) -> bool {
        let Some(edit) = self.edit.as_mut() else {
            return false;
        };
        if edit.exporting.is_some() {
            return false;
        }
        edit.commit_text();
        let Some(source) = edit.source_pixels.clone() else {
            if edit.loading.is_some() {
                edit.pending_export = Some(PendingExport::Copy);
            } else {
                self.sender
                    .toast(tr!("toast-cannot-load-edit", name = name(&edit.path)));
            }
            return true;
        };
        let doc = edit.doc.clone();
        let task = self.sender.spawn_blocking(move || {
            let encoded = doc
                .rasterize(&source)
                .map_err(|error| ActionError::CopyEdited(error.to_string()))
                .and_then(|pixels| {
                    encode_pixels(&pixels, EncodeFormat::Png)
                        .map_err(|error| ActionError::CopyEdited(error.to_string()))
                });
            Message::EditCopied(encoded)
        });
        edit.exporting = Some(task);
        true
    }

    pub(super) fn finish_edit_copy(&mut self, encoded: Result<Vec<u8>, ActionError>) -> bool {
        if let Some(edit) = self.edit.as_mut() {
            edit.exporting = None;
        }
        match encoded {
            Ok(png) => {
                self.sender.copy_image("image/png", png);
                self.sender.toast(tr!("toast-picture-copied"));
            }
            Err(error) => {
                tracing::warn!("cannot copy edited picture: {error}");
                self.sender
                    .toast(tr!("toast-cannot-copy-edited", error = error.to_string()));
            }
        }
        true
    }

    pub(super) fn edit_save_copy_choose(&mut self, exit_after: Option<ConfirmIntent>) -> bool {
        let Some(edit) = self.edit.as_mut() else {
            return false;
        };
        if edit.exporting.is_some() {
            return false;
        }
        edit.commit_text();
        edit.confirming = None;
        if exit_after.is_some() {
            edit.exit_after_save = exit_after;
        }
        let suggested = suggested_copy_name(&edit.path, edit.drawing, edit.animated);
        let folder = edit
            .path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_path_buf);
        let task = self.sender.spawn(async move {
            let mut saving = files::Saving::new(tr!("dialog-save-copy"), suggested)
                .filter(tr!("filter-png"), ["*.png", "image/png"])
                .filter(tr!("filter-jpeg"), ["*.jpg", "*.jpeg", "image/jpeg"]);
            if let Some(dir) = folder {
                saving = saving.folder(dir);
            }
            match files::save(saving).await {
                Ok(path) => Message::EditSaveCopyChosen(Ok(path)),
                Err(error) => {
                    tracing::warn!("cannot ask where to save copy: {error}");
                    Message::EditSaveCopyChosen(Err(ActionError::Save(error.to_string())))
                }
            }
        });
        edit.exporting = Some(task);
        true
    }

    pub(super) fn finish_edit_save_copy_chosen(
        &mut self,
        chosen: Result<Option<PathBuf>, ActionError>,
    ) -> bool {
        if let Some(edit) = self.edit.as_mut() {
            edit.exporting = None;
        }
        match chosen {
            Ok(Some(dest)) => self.edit_save_copy_to(dest),
            Ok(None) => {
                if let Some(edit) = self.edit.as_mut() {
                    edit.exit_after_save = None;
                }
                true
            }
            Err(error) => {
                let target = self
                    .edit
                    .as_ref()
                    .map_or_else(String::new, |edit| name(&edit.path));
                if let Some(edit) = self.edit.as_mut() {
                    edit.exit_after_save = None;
                }
                self.sender.toast(tr!(
                    "toast-cannot-save",
                    name = target,
                    error = error.to_string()
                ));
                true
            }
        }
    }

    pub(super) fn edit_save_copy_to(&mut self, dest: PathBuf) -> bool {
        let Some(edit) = self.edit.as_mut() else {
            return false;
        };
        if edit.exporting.is_some() {
            return false;
        }
        edit.commit_text();
        let Some(source) = edit.source_pixels.clone() else {
            if edit.loading.is_some() {
                edit.pending_export = Some(PendingExport::SaveCopy(dest));
            } else {
                edit.exit_after_save = None;
                self.sender
                    .toast(tr!("toast-cannot-load-edit", name = name(&edit.path)));
            }
            return true;
        };
        let doc = edit.doc.clone();
        let revision = edit.doc.revision();
        let written_path = dest.clone();
        let task = self.sender.spawn_blocking(move || {
            let result = doc
                .rasterize(&source)
                .map_err(|error| ActionError::Save(error.to_string()))
                .and_then(|pixels| {
                    write_copy(&written_path, &pixels)
                        .map_err(|error| ActionError::Save(error.to_string()))
                });
            Message::EditSavedCopy(written_path, revision, result)
        });
        edit.exporting = Some(task);
        true
    }

    pub(super) fn finish_edit_save_copy(
        &mut self,
        dest: PathBuf,
        revision: u64,
        result: Result<(), ActionError>,
    ) -> bool {
        let exit_intent = self.edit.as_mut().and_then(|edit| {
            edit.exporting = None;
            if result.is_ok() {
                if edit.doc.revision() == revision {
                    edit.mark_saved();
                }
                edit.exit_after_save.take()
            } else {
                edit.exit_after_save = None;
                None
            }
        });
        match result {
            Ok(()) => {
                let saved_name = name(&dest);
                self.insert_into_folder(dest);
                self.sender
                    .toast(tr!("toast-saved-copy", name = saved_name));
                if let Some(intent) = exit_intent {
                    self.leave_edit(intent == ConfirmIntent::CloseWindow);
                }
            }
            Err(error) => {
                tracing::warn!("cannot save copy {}: {error}", dest.display());
                self.sender.toast(tr!(
                    "toast-cannot-save",
                    name = name(&dest),
                    error = error.to_string()
                ));
            }
        }
        true
    }

    pub(super) fn edit_save_overwrite(&mut self) -> bool {
        let Some(edit) = self.edit.as_mut() else {
            return false;
        };
        if !edit.can_overwrite || edit.exporting.is_some() {
            return false;
        }
        edit.commit_text();
        let Some(source) = edit.source_pixels.clone() else {
            if edit.loading.is_some() {
                edit.pending_export = Some(PendingExport::SaveOverwrite);
            } else {
                self.sender
                    .toast(tr!("toast-cannot-load-edit", name = name(&edit.path)));
            }
            return true;
        };
        let doc = edit.doc.clone();
        let revision = edit.doc.revision();
        let path = edit.path.clone();
        let task = self.sender.spawn_blocking(move || {
            let saved = doc
                .rasterize(&source)
                .map_err(|error| ActionError::Save(error.to_string()))
                .and_then(|pixels| {
                    write_overwrite(&path, &pixels)
                        .map_err(|error| ActionError::Save(error.to_string()))?;
                    Ok(Arc::new(pixels))
                });
            Message::EditSavedOverwrite(path, revision, saved)
        });
        edit.exporting = Some(task);
        true
    }

    pub(super) fn finish_edit_save_overwrite(
        &mut self,
        path: &Path,
        revision: u64,
        result: Result<Arc<Pixels>, ActionError>,
    ) -> bool {
        match result {
            Ok(pixels) => {
                let matching_rev = self.edit.as_ref().is_some_and(|edit| {
                    edit.path == path
                        && edit.doc.revision() == revision
                        && !edit.has_pending_input()
                });
                let uploaded = if matching_rev {
                    self.display.as_ref().and_then(|display| {
                        display.image_from_pixels(
                            pixels.width,
                            pixels.height,
                            pixels.stride,
                            &pixels.bytes,
                        )
                    })
                } else {
                    None
                };
                if let Some(edit) = self.edit.as_mut().filter(|edit| edit.path == path) {
                    edit.exporting = None;
                    if edit.doc.revision() == revision && !edit.has_pending_input() {
                        edit.own = (pixels.width, pixels.height);
                        edit.source_pixels = Some(pixels);
                        edit.source_image = uploaded;
                        edit.doc.clear();
                        edit.mark_saved();
                    }
                }
                self.changed(path);
                if matching_rev {
                    self.fit();
                }
                self.sender.toast(tr!("toast-saved", name = name(path)));
            }
            Err(error) => {
                if let Some(edit) = self.edit.as_mut().filter(|edit| edit.path == path) {
                    edit.exporting = None;
                }
                tracing::warn!("cannot save {}: {error}", path.display());
                self.sender.toast(tr!(
                    "toast-cannot-save",
                    name = name(path),
                    error = error.to_string()
                ));
            }
        }
        true
    }

    pub(super) fn edit_request_exit(&mut self, intent: ConfirmIntent) -> bool {
        let Some(edit) = self.edit.as_mut() else {
            if intent == ConfirmIntent::CloseWindow {
                self.sender.close();
            }
            return false;
        };
        if intent == ConfirmIntent::ExitEdit && edit.writing.is_some() {
            edit.writing = None;
            return true;
        }
        if intent == ConfirmIntent::ExitEdit && edit.cancel_drag() {
            return true;
        }
        if edit.is_dirty() {
            edit.confirming = Some(intent);
            return true;
        }
        self.leave_edit(intent == ConfirmIntent::CloseWindow);
        true
    }

    pub(super) fn edit_discard(&mut self) -> bool {
        let close =
            self.edit.as_ref().and_then(|edit| edit.confirming) == Some(ConfirmIntent::CloseWindow);
        self.leave_edit(close);
        true
    }

    fn leave_edit(&mut self, close_window: bool) {
        self.edit = None;
        self.following = false;
        self.fit();
        self.tick();
        if close_window {
            self.sender.close();
        }
    }

    fn run_pending_export(&mut self, export: PendingExport) {
        match export {
            PendingExport::Copy => {
                let _ = self.edit_copy();
            }
            PendingExport::SaveCopy(dest) => {
                let _ = self.edit_save_copy_to(dest);
            }
            PendingExport::SaveOverwrite => {
                let _ = self.edit_save_overwrite();
            }
        }
    }

    fn insert_into_folder(&mut self, path: PathBuf) {
        let same_folder = self
            .current()
            .is_some_and(|current| current.parent() == path.parent());
        if !same_folder || self.folder.contains(&path) {
            return;
        }
        let pos = self
            .folder
            .partition_point(|listed| folder::ordered(listed, &path).is_lt());
        self.folder.insert(pos, path);
        if pos <= self.at {
            self.at += 1;
        }
    }
}
