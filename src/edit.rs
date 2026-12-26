//! Opt-in Quick Edit state: active tool, image-space coordinate mapping,
//! pointer/touch interaction, crop and brush input, and export tracking.

pub mod encode;
pub mod view;

#[cfg(test)]
mod tests;

use std::{path::PathBuf, sync::Arc};

use meridian_toolkit::{
    Cursor, Image, Phase, Pixels, Task, Touch,
    annotate::{self, Brush, CropRect, Document, Size},
    canvas::Color,
};

use crate::zoom::{Shown, Zoom};

/// Pointer movement threshold in logical pixels before a press becomes a drag.
const MIN_DRAG: f32 = 4.0;
/// Logical-pixel hit radius around each of the eight crop resize handles.
const HANDLE_REACH: f32 = 12.0;
/// Minimum crop side in image pixels when resizing via a handle.
const MIN_CROP_SIDE: f32 = 8.0;

/// Active tool in Quick Edit mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditTool {
    Crop,
    Brush(Brush),
}

/// Active text annotation popover anchored in image-space coordinates.
#[derive(Debug, Clone)]
pub struct WritingText {
    pub at: (f32, f32),
    pub text: String,
}

/// What triggered an unsaved-changes confirmation prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmIntent {
    ExitEdit,
    CloseWindow,
}

/// Export action queued while full-resolution source pixels finish loading.
#[derive(Debug, Clone)]
pub enum PendingExport {
    Copy,
    SaveCopy(PathBuf),
    SaveOverwrite,
}

#[derive(Debug, Clone, Copy)]
enum DragKind {
    CropNew {
        from: (f32, f32),
    },
    CropMove {
        start: CropRect,
        from: (f32, f32),
    },
    CropResize {
        handle: (i8, i8),
        start: CropRect,
        from: (f32, f32),
    },
    Paint,
    Pan {
        start: Zoom,
    },
}

#[derive(Debug, Clone, Copy)]
struct ActiveDrag {
    from_local: (f32, f32),
    far: bool,
    kind: DragKind,
}

/// In-memory Quick Edit session for the currently opened picture.
pub struct EditSession {
    pub path: PathBuf,
    pub own: (u32, u32),
    pub animated: bool,
    pub drawing: bool,
    pub can_overwrite: bool,
    pub tool: Option<EditTool>,
    pub color: usize,
    pub size: Size,
    pub doc: Document,
    pub source_pixels: Option<Arc<Pixels>>,
    pub source_image: Option<Image>,
    pub loading: Option<(u64, Task)>,
    pub exporting: Option<Task>,
    pub pending_export: Option<PendingExport>,
    pub saved_revision: Option<u64>,
    pub writing: Option<WritingText>,
    pub confirming: Option<ConfirmIntent>,
    pub exit_after_save: Option<ConfirmIntent>,
    pub cursor: Cursor,
    drag: Option<ActiveDrag>,
}

impl EditSession {
    pub fn new(path: PathBuf, own: (u32, u32), drawing: bool, animated: bool) -> Self {
        Self {
            path,
            own,
            animated,
            drawing,
            can_overwrite: false,
            tool: Some(EditTool::Brush(Brush::Pen)),
            color: 0,
            size: Size::Medium,
            doc: Document::new(),
            source_pixels: None,
            source_image: None,
            loading: None,
            exporting: None,
            pending_export: None,
            saved_revision: None,
            writing: None,
            confirming: None,
            exit_after_save: None,
            cursor: Cursor::Crosshair,
            drag: None,
        }
    }

    /// Image-space scaling factor for stroke widths, text sizes, and badges so
    /// marks stay visually balanced on both small images and high-megapixel photos.
    pub fn mark_scale(&self) -> f32 {
        (self.own.0.max(self.own.1) as f32 / 900.0).max(1.0)
    }

    /// Currently selected palette RGBA color.
    pub fn color_value(&self) -> Color {
        annotate::COLORS[self.color.min(annotate::COLORS.len() - 1)].color
    }

    /// Whether unsaved edits exist since opening or the last completed save.
    pub fn is_dirty(&self) -> bool {
        self.doc.is_dirty() && self.saved_revision != Some(self.doc.revision())
    }

    /// Records the current document revision as saved to disk.
    pub fn mark_saved(&mut self) {
        self.saved_revision = Some(self.doc.revision());
    }

    /// Whether an interactive drag or text entry is currently in progress.
    pub fn has_pending_input(&self) -> bool {
        self.drag.is_some() || self.writing.is_some()
    }

    /// Toggles `tool` on or off (turning it off lets drags pan when zoomed in).
    pub fn toggle_tool(&mut self, tool: EditTool) {
        self.writing = None;
        self.tool = if self.tool == Some(tool) {
            None
        } else {
            Some(tool)
        };
        self.cursor = default_cursor_for(self.tool);
    }

    /// Selects `tool` unconditionally (used by keyboard shortcuts).
    pub fn select_tool(&mut self, tool: EditTool) {
        self.writing = None;
        self.tool = Some(tool);
        self.cursor = default_cursor_for(self.tool);
    }

    /// Maps a point in `picture_room`-local logical coordinates into image pixels.
    pub fn room_to_image(
        &self,
        (lx, ly): (f32, f32),
        (rw, rh): (f32, f32),
        zoom: Zoom,
    ) -> (f32, f32) {
        let scale = zoom.scale.max(f32::EPSILON);
        (
            (lx - (rw * 0.5 + zoom.x)) / scale + self.own.0 as f32 * 0.5,
            (ly - (rh * 0.5 + zoom.y)) / scale + self.own.1 as f32 * 0.5,
        )
    }

    /// Maps an image-space pixel coordinate into `picture_room`-local logical coordinates.
    pub fn image_to_room(
        &self,
        (ix, iy): (f32, f32),
        (rw, rh): (f32, f32),
        zoom: Zoom,
    ) -> (f32, f32) {
        (
            rw * 0.5 + zoom.x + (ix - self.own.0 as f32 * 0.5) * zoom.scale,
            rh * 0.5 + zoom.y + (iy - self.own.1 as f32 * 0.5) * zoom.scale,
        )
    }

    /// Clamps an image-space coordinate to the source image rectangle.
    pub fn clamp_to_image(&self, (ix, iy): (f32, f32)) -> (f32, f32) {
        (
            ix.clamp(0.0, self.own.0 as f32),
            iy.clamp(0.0, self.own.1 as f32),
        )
    }

    /// Whether an image-space point lies inside the source image bounds.
    pub fn image_contains(&self, (ix, iy): (f32, f32)) -> bool {
        ix >= 0.0 && iy >= 0.0 && ix <= self.own.0 as f32 && iy <= self.own.1 as f32
    }

    /// Commits any active text annotation popover.
    pub fn commit_text(&mut self) -> bool {
        let Some(writing) = self.writing.take() else {
            return false;
        };
        let color = self.color_value();
        let scale = self.mark_scale();
        self.doc
            .add_text_scaled(writing.at, &writing.text, color, self.size, scale)
    }

    /// Updates cursor shape on pointer movement; returns `true` only when the
    /// cursor actually changed.
    pub fn handle_hover(
        &mut self,
        local: Option<(f32, f32)>,
        room: (f32, f32),
        zoom: Zoom,
        shown: Shown,
    ) -> bool {
        if self.drag.is_some() {
            return false;
        }
        let next = match local {
            Some(at) => self.cursor_at(at, room, zoom, shown),
            None => Cursor::Default,
        };
        if next == self.cursor {
            return false;
        }
        self.cursor = next;
        true
    }

    fn cursor_at(&self, local: (f32, f32), room: (f32, f32), zoom: Zoom, shown: Shown) -> Cursor {
        let img = self.room_to_image(local, room, zoom);
        if self.tool == Some(EditTool::Crop)
            && let Some(crop) = self.doc.effective_crop()
        {
            let reach = HANDLE_REACH / zoom.scale.max(f32::EPSILON);
            if let Some(handle) = crop.handle_at(img, reach) {
                return resize_cursor(handle);
            }
            if crop.contains(img) {
                return Cursor::Move;
            }
            return Cursor::Crosshair;
        }
        if !self.image_contains(img) {
            return Cursor::Default;
        }
        match self.tool {
            Some(EditTool::Brush(Brush::Text)) => Cursor::Text,
            Some(_) => Cursor::Crosshair,
            None if shown.zoomed_in(zoom) => Cursor::Move,
            None => Cursor::Default,
        }
    }

    /// Handles a pointer or finger touch event inside the picture room.
    pub fn handle_touch(
        &mut self,
        touch: Touch,
        room: (f32, f32),
        zoom: &mut Zoom,
        shown: Shown,
    ) -> bool {
        self.handle_pointer_phase(touch.phase, (touch.x, touch.y), room, zoom, shown)
    }

    /// Handles a single pointer/touch phase at `local` room coordinates.
    pub fn handle_pointer_phase(
        &mut self,
        phase: Phase,
        local: (f32, f32),
        room: (f32, f32),
        zoom: &mut Zoom,
        shown: Shown,
    ) -> bool {
        match phase {
            Phase::Down => self.touch_down(local, room, *zoom),
            Phase::Moved => self.touch_moved(local, room, zoom, shown),
            Phase::Up => self.touch_up(local, room, *zoom),
            Phase::Canceled => self.cancel_drag(),
        }
    }

    fn touch_down(&mut self, local: (f32, f32), room: (f32, f32), zoom: Zoom) -> bool {
        if self.writing.is_some() {
            self.commit_text();
        }
        let img = self.room_to_image(local, room, zoom);
        let kind = match self.tool {
            Some(EditTool::Crop) => Some(self.begin_crop_drag(img, zoom)),
            Some(EditTool::Brush(brush)) => self.begin_brush_drag(brush, img),
            None => Some(DragKind::Pan { start: zoom }),
        };
        self.drag = kind.map(|kind| ActiveDrag {
            from_local: local,
            far: false,
            kind,
        });
        self.drag.is_some()
    }

    fn begin_crop_drag(&self, img: (f32, f32), zoom: Zoom) -> DragKind {
        if let Some(crop) = self.doc.effective_crop() {
            let reach = HANDLE_REACH / zoom.scale.max(f32::EPSILON);
            if let Some(handle) = crop.handle_at(img, reach) {
                return DragKind::CropResize {
                    handle,
                    start: crop,
                    from: img,
                };
            }
            if crop.contains(img) {
                return DragKind::CropMove {
                    start: crop,
                    from: img,
                };
            }
        }
        DragKind::CropNew {
            from: self.clamp_to_image(img),
        }
    }

    fn begin_brush_drag(&mut self, brush: Brush, img: (f32, f32)) -> Option<DragKind> {
        if !self.image_contains(img) {
            return None;
        }
        match brush {
            Brush::Text | Brush::Step => Some(DragKind::Paint),
            _ => {
                let color = self.color_value();
                let scale = self.mark_scale();
                self.doc
                    .begin_mark_scaled(brush, self.clamp_to_image(img), color, self.size, scale)
                    .then_some(DragKind::Paint)
            }
        }
    }

    fn touch_moved(
        &mut self,
        local: (f32, f32),
        room: (f32, f32),
        zoom: &mut Zoom,
        shown: Shown,
    ) -> bool {
        let Some(mut active) = self.drag else {
            return false;
        };
        let (move_x, move_y) = (local.0 - active.from_local.0, local.1 - active.from_local.1);
        active.far |= move_x.hypot(move_y) >= MIN_DRAG;
        let bounds_f = (self.own.0 as f32, self.own.1 as f32);
        let img = self.room_to_image(local, room, *zoom);
        let changed = match active.kind {
            DragKind::CropNew { from } if active.far => {
                let to = self.clamp_to_image(img);
                let rect = CropRect::between(from, to);
                self.doc
                    .preview_crop((rect.width >= 1.0 && rect.height >= 1.0).then_some(rect));
                true
            }
            DragKind::CropMove { start, from } => {
                let delta = (img.0 - from.0, img.1 - from.1);
                self.doc.preview_crop(Some(start.moved(delta, bounds_f)));
                true
            }
            DragKind::CropResize {
                handle,
                start,
                from,
            } => {
                let delta = (img.0 - from.0, img.1 - from.1);
                let next = start.resized(handle, delta, bounds_f, MIN_CROP_SIDE);
                self.doc.preview_crop(Some(next));
                true
            }
            DragKind::Paint => self.doc.extend_mark(self.clamp_to_image(img)),
            DragKind::Pan { start } if shown.zoomed_in(start) => {
                *zoom = shown.moved(start, (move_x, move_y));
                true
            }
            _ => false,
        };
        self.drag = Some(active);
        changed
    }

    fn touch_up(&mut self, local: (f32, f32), room: (f32, f32), zoom: Zoom) -> bool {
        let Some(active) = self.drag.take() else {
            return false;
        };
        match active.kind {
            DragKind::CropNew { .. } => {
                if active.far {
                    self.doc.commit_crop(self.own)
                } else {
                    self.doc.clear_crop()
                }
            }
            DragKind::CropMove { .. } | DragKind::CropResize { .. } => {
                self.doc.commit_crop(self.own)
            }
            DragKind::Paint => self.finish_paint(local, room, zoom, active.far),
            DragKind::Pan { .. } => false,
        }
    }

    fn finish_paint(&mut self, local: (f32, f32), room: (f32, f32), zoom: Zoom, far: bool) -> bool {
        if self.doc.finish_mark() {
            return true;
        }
        if far {
            return false;
        }
        let img = self.clamp_to_image(self.room_to_image(local, room, zoom));
        match self.tool {
            Some(EditTool::Brush(Brush::Text)) => {
                self.writing = Some(WritingText {
                    at: img,
                    text: String::new(),
                });
                true
            }
            Some(EditTool::Brush(Brush::Step)) => {
                let color = self.color_value();
                let scale = self.mark_scale();
                self.doc.add_step_scaled(img, color, self.size, scale);
                true
            }
            _ => false,
        }
    }

    /// Cancels any active drag or in-progress stroke/crop preview.
    pub fn cancel_drag(&mut self) -> bool {
        let had_drag = self.drag.take().is_some();
        let had_mark = self.doc.cancel_mark();
        let had_crop = self.doc.cancel_crop_preview();
        had_drag || had_mark || had_crop
    }
}

const fn default_cursor_for(tool: Option<EditTool>) -> Cursor {
    match tool {
        Some(EditTool::Brush(Brush::Text)) => Cursor::Text,
        Some(_) => Cursor::Crosshair,
        None => Cursor::Default,
    }
}

const fn resize_cursor(handle: (i8, i8)) -> Cursor {
    match handle {
        (-1, -1) => Cursor::NorthWestResize,
        (0, -1) => Cursor::NorthResize,
        (1, -1) => Cursor::NorthEastResize,
        (1, 0) => Cursor::EastResize,
        (1, 1) => Cursor::SouthEastResize,
        (0, 1) => Cursor::SouthResize,
        (-1, 1) => Cursor::SouthWestResize,
        _ => Cursor::WestResize,
    }
}
