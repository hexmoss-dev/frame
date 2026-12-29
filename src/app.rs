mod actions;
mod decode;
mod edit;
mod input;
mod menu_bar;
mod view;

#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
use std::rc::Rc;
use std::{
    cell::Cell,
    collections::{HashMap, HashSet, VecDeque},
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use meridian_toolkit::{
    Display, Pixels, Touch,
    annotate::{Brush, Size},
    prelude::*,
};

use crate::{
    ID,
    decoded::Decoded,
    details::Details,
    edit::{EditSession, EditTool},
    folder,
    openers::{Catalog, Opener},
    orientation::Turn,
    tr,
    zoom::{Shown, Zoom},
};

/// How much the keys zoom at a press.
const KEY_ZOOM: f32 = 1.5;
/// How long the pointer rests in a fullscreen window before the toolbar
/// and the pointer step aside.
const REST: Duration = Duration::from_secs(2);
/// The room a picture is read to cover before the window is laid out.
const FIRST_ROOM: (f32, f32) = (960.0, 680.0);

#[derive(Clone)]
pub enum DroppedTarget {
    Folder(PathBuf, Vec<PathBuf>),
    Unsupported(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreadableReason {
    NotFound,
    PermissionDenied,
    DamagedOrUnsupported,
}

impl UnreadableReason {
    fn from_load_error(error: &meridian_picture::LoadError) -> Self {
        match error {
            meridian_picture::LoadError::File(io_error) => match io_error.kind() {
                std::io::ErrorKind::NotFound => Self::NotFound,
                std::io::ErrorKind::PermissionDenied => Self::PermissionDenied,
                _ => Self::DamagedOrUnsupported,
            },
            _ => Self::DamagedOrUnsupported,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadFailure {
    pub(super) reason: UnreadableReason,
    pub(super) detail: String,
}

impl ReadFailure {
    pub(super) fn new(reason: UnreadableReason, detail: impl Into<String>) -> Self {
        Self {
            reason,
            detail: detail.into(),
        }
    }

    pub(super) fn from_load_error(error: &meridian_picture::LoadError) -> Self {
        Self::new(UnreadableReason::from_load_error(error), error.to_string())
    }
}

impl fmt::Display for ReadFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for ReadFailure {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionError {
    Choose(String),
    Trash(String),
    Restore(String),
    Wallpaper(String),
    Turn(String),
    Save(String),
    CopyEdited(String),
}

impl fmt::Display for ActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Choose(detail)
            | Self::Trash(detail)
            | Self::Restore(detail)
            | Self::Wallpaper(detail)
            | Self::Turn(detail)
            | Self::Save(detail)
            | Self::CopyEdited(detail) => f.write_str(detail),
        }
    }
}

impl std::error::Error for ActionError {}

#[derive(Clone)]
pub enum Message {
    Open(PathBuf),
    /// Opens the first picture in a folder, among the others in it.
    OpenFolder(PathBuf),
    /// Resolves non-picture paths dropped on the window off the UI thread.
    OpenDropped(Vec<PathBuf>),
    DroppedResolved(DroppedTarget),
    /// The pictures in a folder asked to be opened.
    Within(PathBuf, Vec<PathBuf>),
    /// Asks which picture to open.
    Choose,
    Chosen(Result<Option<PathBuf>, ActionError>),
    /// The pictures in the folder of the one opened.
    Listed(PathBuf, Vec<PathBuf>),
    /// A picture read to show, or why not.
    Read(PathBuf, u64, Result<Arc<Decoded>, ReadFailure>),
    /// A picture read larger, as it is zoomed into.
    ReadWhole(PathBuf, u64, Result<Arc<Decoded>, ReadFailure>),
    Step(isize),
    First,
    Last,
    /// Where the picture's room is on the window.
    Placed(Placed),
    Pointed(Option<(f32, f32)>),
    /// Accepted file drag hovering over the picture room, or leaving it.
    DropHover(Option<(f32, f32)>),
    WindowChanged(WindowGeometry),
    Scrolled(ScrollDelta),
    Pinched(Pinch),
    Dragged(Drag),
    /// Zooms to actual size, or back to the whole picture.
    Toggle,
    ZoomBy(f32),
    Whole,
    Actual,
    Fullscreen(bool),
    /// The pointer rested this long, as the count of times it moved says.
    Rested(u64),
    Tapped,
    /// The next frame of a moving picture is due, for the picture shown
    /// as the count of pictures shown says.
    Tick(u64),
    /// Shows or hides the details of the picture shown.
    Details,
    Detailed(PathBuf, u64, Details),
    /// Puts the file of the picture shown on the clipboard.
    Copy,
    /// Moves the picture shown to the trash, and where it went.
    Trash,
    Trashed(PathBuf, Result<PathBuf, ActionError>),
    /// Puts a picture back from where it went in the trash, and where it
    /// came back to.
    PutBack(PathBuf),
    Returned(Result<PathBuf, ActionError>),
    /// The apps a picture can be opened in, read.
    Catalogued(Arc<Catalog>),
    /// Opens the picture shown in the app of this id.
    OpenWith(String),
    /// Shows the picture shown as the wallpaper, and whether it was.
    SetWallpaper,
    WallpaperSet(PathBuf, Result<bool, ActionError>),
    /// Turns or mirrors the picture shown, kept in its file, and whether
    /// it was.
    Turn(Turn),
    Turned(PathBuf, Turn, Result<(), ActionError>),
    /// Enters Quick Edit mode on the current readable picture.
    EditStart,
    EditSourceLoaded(PathBuf, u64, Result<Arc<Pixels>, ReadFailure>, bool),
    EditToggleTool(EditTool),
    EditSelectTool(EditTool),
    EditColor(usize),
    EditSize(Size),
    EditUndo,
    EditRedo,
    EditTouched(Touch),
    EditPointed(Option<(f32, f32)>),
    EditTextChanged(String),
    EditTextCommit,
    EditTextCancel,
    EditCopy,
    EditCopied(Result<Vec<u8>, ActionError>),
    EditSaveCopy,
    EditSaveCopyChosen(Result<Option<PathBuf>, ActionError>),
    EditSavedCopy(PathBuf, u64, Result<(), ActionError>),
    EditSave,
    EditSavedOverwrite(PathBuf, u64, Result<Arc<Pixels>, ActionError>),
    EditCancel,
    EditDone,
    EditRequestClose,
    EditDismissConfirm,
    EditDiscard,
    EditConfirmSaveCopy,
}

enum FrameSlot {
    Pending(Vec<u8>),
    Uploaded(Option<Image>),
}

impl FrameSlot {
    fn image(&self) -> Option<&Image> {
        match self {
            Self::Pending(_) => None,
            Self::Uploaded(image) => image.as_ref(),
        }
    }
}

/// A picture read to show: its own size, the size it was read at, and its
/// frames, each with how long it shows.
enum Picture {
    Read {
        own: (u32, u32),
        size: (u32, u32),
        drawing: bool,
        frames: Vec<(FrameSlot, Duration)>,
    },
    Unreadable(UnreadableReason),
}

/// The picture shown read larger than to show it whole: as many pixels
/// on its longest side.
struct Larger {
    path: PathBuf,
    side: u32,
    loaded_side: u32,
    image: Option<Image>,
    reading: Option<(u64, Task)>,
}

/// Whether an accepted file drag currently hovers over the picture room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropState {
    Idle,
    Hovering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowMode {
    Windowed,
    Fullscreen,
}

pub(crate) struct Frame {
    sender: Sender<Message>,
    /// What the pictures' images are made on; none under a test's driver.
    display: Option<Display>,
    folder: Vec<PathBuf>,
    at: usize,
    /// Monotonic token tagging async reads and metadata lookups so stale
    /// completions are ignored.
    generation: u64,
    /// The pictures read, of the one shown and those beside it.
    pictures: HashMap<PathBuf, Picture>,
    reading: HashMap<PathBuf, (u64, Task)>,
    larger: Option<Larger>,
    zoom: Zoom,
    /// The picture follows the fingers or the pointer, not gliding.
    following: bool,
    /// How it was zoomed as a pinch began, and where.
    pinch: Option<(Zoom, (f32, f32))>,
    /// How it was zoomed as a drag began.
    drag: Option<Zoom>,
    /// How far a whole picture is dragged aside.
    swipe: f32,
    place: Option<Placed>,
    pointer: Option<(f32, f32)>,
    /// The display scale factor reported by `WindowChanged`.
    screen: f32,
    /// Whether the window is fullscreen, as last described.
    fullscreen: Cell<bool>,
    /// Last fullscreen state observed via `WindowChanged`, used to detect
    /// compositor fullscreen transitions even after `body` updates `fullscreen`.
    window_mode: WindowMode,
    /// How many frames of a moving picture were shown, and the count of
    /// pictures shown, which tells a tick for one left behind.
    played: usize,
    shown: u64,
    ticking: Option<Timer>,
    choosing: Option<Task>,
    listing: Option<Task>,
    /// Whether the toolbar and pointer stepped aside in a fullscreen
    /// window; how many times the pointer moved, and the wait for it to
    /// rest.
    resting: bool,
    moves: u64,
    last_activity: Option<Instant>,
    rest: Option<Timer>,
    #[cfg(test)]
    rest_timers_armed: usize,
    /// Whether an accepted file drag is currently hovering over the room.
    drop_state: DropState,
    /// Whether the window is currently suspended by the compositor.
    suspended: Cell<bool>,
    /// Whether the details are shown, and those of the picture shown,
    /// read only while they are.
    details_open: bool,
    details: Option<(PathBuf, Arc<Details>)>,
    details_rev: u64,
    detailing: Option<(u64, Task)>,
    #[cfg(test)]
    details_builds: Rc<Cell<usize>>,
    /// The apps pictures can be opened in, once read, and those for the
    /// picture shown.
    catalog: Option<Arc<Catalog>>,
    cataloguing: Option<Task>,
    openers: Vec<Opener>,
    wallpapering: Option<Task>,
    /// The picture whose turn is being written, and the turns waiting for
    /// it, each written once the one before is.
    turning: Option<(PathBuf, Turn)>,
    turns: VecDeque<(PathBuf, Turn)>,
    /// Pictures currently moving to the trash, and trash requests waiting
    /// for an in-flight turn on the same file to finish first.
    trashing: HashSet<PathBuf>,
    pending_trash: VecDeque<PathBuf>,
    /// Active opt-in Quick Edit session, if open.
    edit: Option<EditSession>,
}

impl Frame {
    pub(crate) fn new(sender: Sender<Message>, display: Option<Display>) -> Self {
        let cataloguing = sender.spawn_blocking(|| Message::Catalogued(Arc::new(Catalog::load())));
        Self {
            sender,
            display,
            folder: Vec::new(),
            at: 0,
            generation: 0,
            pictures: HashMap::new(),
            reading: HashMap::new(),
            larger: None,
            zoom: Zoom {
                scale: 1.0,
                x: 0.0,
                y: 0.0,
            },
            following: false,
            pinch: None,
            drag: None,
            swipe: 0.0,
            place: None,
            pointer: None,
            screen: 1.0,
            fullscreen: Cell::new(false),
            window_mode: WindowMode::Windowed,
            played: 0,
            shown: 0,
            ticking: None,
            choosing: None,
            listing: None,
            resting: false,
            moves: 0,
            last_activity: None,
            rest: None,
            #[cfg(test)]
            rest_timers_armed: 0,
            drop_state: DropState::Idle,
            suspended: Cell::new(false),
            details_open: false,
            details: None,
            details_rev: 0,
            detailing: None,
            #[cfg(test)]
            details_builds: Rc::new(Cell::new(0)),
            catalog: None,
            cataloguing: Some(cataloguing),
            openers: Vec::new(),
            wallpapering: None,
            turning: None,
            turns: VecDeque::new(),
            trashing: HashSet::new(),
            pending_trash: VecDeque::new(),
            edit: None,
        }
    }

    fn next_generation(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }

    /// Brings the toolbar and the pointer back until the pointer rests.
    fn wake(&mut self) {
        self.resting = false;
        self.last_activity = Some(Instant::now());
        if self.rest.is_none() {
            self.moves += 1;
            self.arm_rest(REST);
        }
    }

    pub(super) fn arm_rest(&mut self, delay: Duration) {
        #[cfg(test)]
        {
            self.rest_timers_armed += 1;
        }
        self.rest = Some(self.sender.after(delay, Message::Rested(self.moves)));
    }

    fn current(&self) -> Option<&Path> {
        self.folder.get(self.at).map(PathBuf::as_path)
    }

    fn room(&self) -> (f32, f32) {
        self.place
            .map_or(FIRST_ROOM, |place| (place.width, place.height))
    }

    /// How the picture shown fits its room, once it is read.
    fn shown(&self) -> Option<Shown> {
        let own = if let Some(edit) = &self.edit {
            edit.own
        } else {
            let Some(Picture::Read { own, .. }) =
                self.current().and_then(|path| self.pictures.get(path))
            else {
                return None;
            };
            *own
        };
        Some(Shown {
            own: (own.0 as f32, own.1 as f32),
            room: self.room(),
            screen: self.screen,
        })
    }

    fn open(&mut self, path: PathBuf) {
        let listed = path.clone();
        self.listing = Some(
            self.sender
                .spawn_blocking(move || Message::Listed(listed.clone(), folder::beside(&listed))),
        );
        self.folder = vec![path];
        self.at = 0;
        self.show();
    }

    /// Shows the picture at `self.at` whole, reading it and those beside
    /// it as needed, and lets go of the rest.
    fn show(&mut self) {
        self.edit = None;
        self.shown += 1;
        self.played = 0;
        self.ticking = None;
        self.larger = None;
        self.swipe = 0.0;
        let kept: Vec<PathBuf> = [self.at.checked_sub(1), Some(self.at), Some(self.at + 1)]
            .into_iter()
            .flatten()
            .filter_map(|at| self.folder.get(at).cloned())
            .collect();
        self.pictures.retain(|path, _| kept.contains(path));
        self.reading.retain(|path, _| kept.contains(path));
        // The picture shown first, then those beside it.
        if let Some(path) = self.current().map(Path::to_owned) {
            self.read(path);
        }
        for path in kept {
            self.read(path);
        }
        self.ensure_current_frame_uploaded();
        self.fit();
        self.tick();
        self.detailing = None;
        self.read_details();
        self.find_openers();
    }

    /// The apps the picture shown can be opened in.
    fn find_openers(&mut self) {
        self.openers = match (&self.catalog, self.current()) {
            (Some(catalog), Some(path)) => catalog.openers(path, ID),
            _ => Vec::new(),
        };
    }

    fn is_readable(&self) -> bool {
        self.current()
            .is_some_and(|path| matches!(self.pictures.get(path), Some(Picture::Read { .. })))
    }

    fn fit(&mut self) {
        if let Some(shown) = self.shown() {
            self.zoom = shown.fitted();
        }
    }

    /// Shows the next frame of a moving picture after the one shown.
    fn tick(&mut self) {
        if self.suspended.get() || self.edit.is_some() {
            self.ticking = None;
            return;
        }
        let Some(Picture::Read { frames, .. }) =
            self.current().and_then(|path| self.pictures.get(path))
        else {
            return;
        };
        if frames.len() < 2 {
            return;
        }
        let delay = frames[self.played % frames.len()].1;
        self.ticking = Some(self.sender.after(delay, Message::Tick(self.shown)));
    }

    fn step(&mut self, to: usize) -> bool {
        if to < self.folder.len() && to != self.at {
            self.at = to;
            self.show();
            true
        } else {
            false
        }
    }

    fn apply(&mut self, message: Message) -> bool {
        match message {
            Message::Open(path) => {
                self.drop_state = DropState::Idle;
                self.open(path);
            }
            Message::OpenFolder(folder) => self.open_folder(folder),
            Message::OpenDropped(paths) => self.open_dropped(paths),
            Message::DroppedResolved(target) => self.resolve_dropped(target),
            Message::Within(folder, pictures) => {
                self.listing = None;
                self.open_within(&folder, pictures);
            }
            Message::Choose => self.choose(),
            Message::Chosen(chosen) => return self.finish_choose(chosen),
            Message::Listed(path, folder) => self.listed(&path, folder),
            Message::Read(path, generation, read) => return self.take_read(path, generation, read),
            Message::ReadWhole(path, generation, read) => {
                return self.take_larger(&path, generation, read);
            }
            Message::Step(by) => {
                return self
                    .at
                    .checked_add_signed(by)
                    .is_some_and(|to| self.step(to));
            }
            Message::First => return self.step(0),
            Message::Last => return self.step(self.folder.len().saturating_sub(1)),
            Message::Placed(place) => return self.placed(place),
            Message::Pointed(at) => return self.pointed(at),
            Message::DropHover(at) => return self.drop_hover(at),
            Message::WindowChanged(geometry) => return self.window_changed(&geometry),
            Message::Scrolled(scroll) => return self.handle_scroll(scroll),
            Message::Pinched(pinch) => return self.handle_pinch(pinch),
            Message::Dragged(drag) => return self.handle_drag(drag),
            Message::Toggle => return self.toggle_zoom(),
            Message::ZoomBy(factor) => return self.zoom_by(factor),
            Message::Whole => {
                self.following = false;
                self.fit();
            }
            Message::Actual => return self.zoom_actual(),
            Message::Fullscreen(fullscreen) => self.set_fullscreen(fullscreen),
            Message::Rested(moves) => return self.rested(moves),
            Message::Tapped => return self.tapped(),
            Message::Tick(shown) => {
                if shown == self.shown {
                    self.played += 1;
                    self.ensure_current_frame_uploaded();
                    self.tick();
                } else {
                    return false;
                }
            }
            Message::Details => {
                self.details_open = !self.details_open;
                self.read_details();
            }
            Message::Detailed(path, generation, details) => {
                return self.take_detailed(path, generation, details);
            }
            Message::Copy => self.copy_current(),
            Message::Trash => return self.request_trash(),
            Message::Trashed(path, went) => self.finish_trash(&path, went),
            Message::PutBack(went) => self.put_back(went),
            Message::Catalogued(catalog) => {
                self.cataloguing = None;
                self.catalog = Some(catalog);
                self.find_openers();
            }
            Message::OpenWith(app_id) => self.open_with(app_id),
            Message::SetWallpaper => self.set_wallpaper(),
            Message::WallpaperSet(path, set) => self.finish_wallpaper(&path, set),
            Message::Turn(turn) => return self.request_turn(turn),
            Message::Turned(path, turn, turned) => self.finish_turn(path, turn, turned),
            Message::Returned(back) => self.finish_return(back),
            edit_msg => return self.apply_edit(edit_msg),
        }
        true
    }

    fn edit_body(&self, cx: &Context, edit: &EditSession) -> Body<Message> {
        let save_primary = if edit.can_overwrite {
            Message::EditSave
        } else {
            Message::EditSaveCopy
        };
        let mut body = Body::page(self.page(cx, false))
            .window_title(tr!("window-title", name = name(&edit.path)))
            .menu(menu_bar::quick_menu(self))
            .menu_bar(menu_bar::build_edit(edit))
            .on_window_change(Message::WindowChanged)
            .shortcuts(self.shortcuts())
            .shortcut("<Control>z", Message::EditUndo)
            .shortcut("<Control><Shift>z", Message::EditRedo)
            .shortcut("<Control>y", Message::EditRedo)
            .shortcut("<Control>c", Message::EditCopy)
            .shortcut("<Control><Shift>s", Message::EditSaveCopy)
            .shortcut("<Control>s", save_primary)
            .shortcut("<Control>plus", Message::ZoomBy(KEY_ZOOM))
            .shortcut("<Control>equal", Message::ZoomBy(KEY_ZOOM))
            .shortcut("<Control>minus", Message::ZoomBy(1.0 / KEY_ZOOM))
            .shortcut("<Control>0", Message::Whole)
            .shortcut("Escape", Message::EditCancel);
        if edit.writing.is_none() {
            body = body
                .shortcut("c", Message::EditSelectTool(EditTool::Crop))
                .shortcut("p", Message::EditSelectTool(EditTool::Brush(Brush::Pen)))
                .shortcut(
                    "h",
                    Message::EditSelectTool(EditTool::Brush(Brush::Highlighter)),
                )
                .shortcut("a", Message::EditSelectTool(EditTool::Brush(Brush::Arrow)))
                .shortcut("b", Message::EditSelectTool(EditTool::Brush(Brush::Box)))
                .shortcut("t", Message::EditSelectTool(EditTool::Brush(Brush::Text)))
                .shortcut("r", Message::EditSelectTool(EditTool::Brush(Brush::Redact)))
                .shortcut("n", Message::EditSelectTool(EditTool::Brush(Brush::Step)))
                .shortcut("plus", Message::ZoomBy(KEY_ZOOM))
                .shortcut("equal", Message::ZoomBy(KEY_ZOOM))
                .shortcut("minus", Message::ZoomBy(1.0 / KEY_ZOOM))
                .shortcut("0", Message::Whole)
                .shortcut("1", Message::Actual);
        }
        if edit.is_dirty() {
            body = body.on_close(Message::EditRequestClose);
        }
        body
    }
}

impl App for Frame {
    type Message = Message;

    fn update(&mut self, message: Message) {
        let _ = self.apply(message);
    }

    fn update_changed(&mut self, message: Message) -> bool {
        self.apply(message)
    }

    fn body(&self, cx: &Context) -> Body<Message> {
        self.fullscreen.set(cx.fullscreen());
        if let Some(edit) = &self.edit {
            return self.edit_body(cx, edit);
        }
        let fullscreen = cx.fullscreen();
        let resting = self.resting && fullscreen;
        let window_title = self.current().map_or_else(
            || tr!("app-title"),
            |path| tr!("window-title", name = name(path)),
        );
        let mut body = Body::page(self.page(cx, resting))
            .window_title(window_title)
            .menu(menu_bar::quick_menu(self))
            .menu_bar(menu_bar::build(self, fullscreen))
            .on_window_change(Message::WindowChanged)
            .shortcuts(self.shortcuts())
            .shortcut("<Control>o", Message::Choose)
            .shortcut("<Control>c", Message::Copy)
            .shortcut("<Control>r", Message::Turn(Turn::Clockwise))
            .shortcut("<Control><Shift>r", Message::Turn(Turn::Anticlockwise))
            .shortcut("Delete", Message::Trash)
            .shortcut("Right", Message::Step(1))
            .shortcut("Page_Down", Message::Step(1))
            .shortcut("Left", Message::Step(-1))
            .shortcut("Page_Up", Message::Step(-1))
            .shortcut("Home", Message::First)
            .shortcut("End", Message::Last)
            .shortcut("plus", Message::ZoomBy(KEY_ZOOM))
            .shortcut("<Control>plus", Message::ZoomBy(KEY_ZOOM))
            .shortcut("equal", Message::ZoomBy(KEY_ZOOM))
            .shortcut("<Control>equal", Message::ZoomBy(KEY_ZOOM))
            .shortcut("minus", Message::ZoomBy(1.0 / KEY_ZOOM))
            .shortcut("<Control>minus", Message::ZoomBy(1.0 / KEY_ZOOM))
            .shortcut("0", Message::Whole)
            .shortcut("<Control>0", Message::Whole)
            .shortcut("1", Message::Actual)
            .shortcut("F11", Message::Fullscreen(!fullscreen));
        if self.is_readable() {
            body = body.shortcut("e", Message::EditStart);
        }
        let body = match self.current() {
            Some(path) => body
                .info(self.details_panel(path, cx))
                .info_open(self.details_open, Message::Details),
            None => body,
        };
        if fullscreen {
            body.shortcut("Escape", Message::Fullscreen(false))
        } else {
            body
        }
    }
}

pub(crate) fn name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}
