//! Frame: a picture at a time, and the others in its folder a key or a
//! swipe away.

mod decoded;
mod details;
mod folder;
mod i18n;
mod openers;
mod orientation;
mod zoom;

use std::{
    cell::Cell,
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::Duration,
};

use meridian_files::trash;
use meridian_toolkit::{Display, TOOLBAR, files, paint, prelude::*, style, wallpaper};

use crate::{
    decoded::Decoded,
    details::Details,
    openers::{Catalog, Opener},
    orientation::Turn,
    zoom::{Shown, Zoom},
};

const ID: &str = "io.github.meridian_de.frame";
/// How far a whole picture is dragged aside to go on to the one beside it.
const TURN: f32 = 80.0;
/// How much a notch of the wheel zooms, and a touchpad's pixel with Ctrl
/// held.
const NOTCH_ZOOM: f32 = 1.2;
const PIXEL_ZOOM: f32 = 1.01;
/// How much the keys zoom at a press.
const KEY_ZOOM: f32 = 1.5;
/// How long the pointer rests in a fullscreen window before the toolbar
/// and the pointer step aside.
const REST: Duration = Duration::from_secs(2);
/// The room a picture is read to cover before the window is laid out.
const FIRST_ROOM: (f32, f32) = (960.0, 680.0);
/// How much larger than what was read a picture shows before it is read
/// again larger.
const SHARP_ENOUGH: f32 = 1.1;
/// A drawing drawn again larger is drawn a whole number of these pixels on
/// its longest side, so that zooming draws it again only now and then.
const DRAWN_STEP: u32 = 512;
/// Room around the details, and between their groups and rows.
const DETAILS_SIDES: f32 = 16.0;
const DETAILS_GROUPS: f32 = 12.0;
const DETAILS_ROWS: f32 = 10.0;
/// Concentric inset for the drag-and-drop halo inside the window frame.
const DROP_HALO_INSET: f32 = 8.0;
const DROP_HALO_SQUARE_RADIUS: f32 = 10.0;

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::builder()
                .with_default_directive(tracing_subscriber::filter::LevelFilter::WARN.into())
                .from_env_lossy(),
        )
        .with_writer(std::io::stderr)
        .init();
    let translators = tr!("translator-credits");
    let translators = if translators == "translator-credits" {
        String::new()
    } else {
        translators
    };
    let about = About::default()
        .icon(ID)
        .name("Frame")
        .version(env!("CARGO_PKG_VERSION"))
        .developer("sachesi")
        .website("https://github.com/meridian-de/frame")
        .issues("https://github.com/meridian-de/frame/issues")
        .license("GPL-3.0-or-later")
        .copyright("© sachesi")
        .comments(tr!("about-summary"))
        .translators(translators);
    Program::new(ID)
        .name("Frame")
        .size(960, 680)
        .min_size(360, 300)
        .about(about)
        .on_open(open_targets)
        .run_on(|sender, display| Frame::new(sender, Some(display.clone())))
}

fn open_targets(targets: &[OpenTarget]) -> Vec<Message> {
    targets
        .iter()
        .find_map(|target| match target {
            OpenTarget::Path(path) => Some(if path.is_dir() {
                Message::OpenFolder(path.clone())
            } else {
                Message::Open(path.clone())
            }),
            OpenTarget::Uri(_) => None,
        })
        .into_iter()
        .collect()
}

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

#[derive(Debug, Clone)]
pub struct ReadFailure {
    reason: UnreadableReason,
    detail: String,
}

impl ReadFailure {
    fn from_load_error(error: &meridian_picture::LoadError) -> Self {
        Self {
            reason: UnreadableReason::from_load_error(error),
            detail: error.to_string(),
        }
    }
}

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
    Chosen(Result<Option<PathBuf>, String>),
    /// The pictures in the folder of the one opened.
    Listed(PathBuf, Vec<PathBuf>),
    /// A picture read to show, or why not.
    Read(PathBuf, u64, Result<Arc<Decoded>, ReadFailure>),
    /// A picture read larger, as it is zoomed into.
    ReadWhole(PathBuf, u64, Result<Arc<Decoded>, String>),
    Step(isize),
    First,
    Last,
    /// Where the picture's room is on the window.
    Placed(Placed),
    Pointed(Option<(f32, f32)>),
    /// Accepted file drag hovering over the picture room, or leaving it.
    DropHover(Option<(f32, f32)>),
    WindowChanged(WindowGeometry),
    /// The display scale changed, so the picture may need a sharper read.
    ScaleChanged(f32),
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
    Trashed(PathBuf, Result<PathBuf, String>),
    /// Puts a picture back from where it went in the trash, and where it
    /// came back to.
    PutBack(PathBuf),
    Returned(Result<PathBuf, String>),
    /// The apps a picture can be opened in, read.
    Catalogued(Arc<Catalog>),
    /// Opens the picture shown in the app of this id.
    OpenWith(String),
    /// Shows the picture shown as the wallpaper, and whether it was.
    SetWallpaper,
    WallpaperSet(PathBuf, Result<bool, String>),
    /// Turns or mirrors the picture shown, kept in its file, and whether
    /// it was.
    Turn(Turn),
    Turned(PathBuf, Turn, Result<(), String>),
}

/// A picture read to show: its own size, the size it was read at, and its
/// frames, each with how long it shows.
enum Picture {
    Read {
        own: (u32, u32),
        size: (u32, u32),
        drawing: bool,
        frames: Vec<(Option<Image>, Duration)>,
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

struct Frame {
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
    /// The window's scale and whether it is fullscreen, as last described.
    screen: Cell<f32>,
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
    rest: Option<Timer>,
    /// Whether an accepted file drag is currently hovering over the room.
    drop_state: DropState,
    /// Whether the window is currently suspended by the compositor.
    suspended: Cell<bool>,
    /// Whether the details are shown, and those of the picture shown,
    /// read only while they are.
    details_open: bool,
    details: Option<(PathBuf, Details)>,
    detailing: Option<(u64, Task)>,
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
}

impl Frame {
    fn new(sender: Sender<Message>, display: Option<Display>) -> Self {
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
            screen: Cell::new(1.0),
            fullscreen: Cell::new(false),
            window_mode: WindowMode::Windowed,
            played: 0,
            shown: 0,
            ticking: None,
            choosing: None,
            listing: None,
            resting: false,
            moves: 0,
            rest: None,
            drop_state: DropState::Idle,
            suspended: Cell::new(false),
            details_open: false,
            details: None,
            detailing: None,
            catalog: None,
            cataloguing: Some(cataloguing),
            openers: Vec::new(),
            wallpapering: None,
            turning: None,
            turns: VecDeque::new(),
            trashing: HashSet::new(),
            pending_trash: VecDeque::new(),
        }
    }

    fn next_generation(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }

    /// Brings the toolbar and the pointer back until the pointer rests.
    fn wake(&mut self) {
        self.resting = false;
        self.moves += 1;
        self.rest = Some(self.sender.after(REST, Message::Rested(self.moves)));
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
        let Some(Picture::Read { own, .. }) =
            self.current().and_then(|path| self.pictures.get(path))
        else {
            return None;
        };
        Some(Shown {
            own: (own.0 as f32, own.1 as f32),
            room: self.room(),
            screen: self.screen.get(),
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

    /// Reads what the file of the picture shown says of it, while the
    /// details are shown.
    fn read_details(&mut self) {
        let Some(path) = self.current().map(Path::to_owned) else {
            self.detailing = None;
            return;
        };
        if !self.details_open || self.details.as_ref().is_some_and(|(read, _)| *read == path) {
            return;
        }
        let generation = self.next_generation();
        let task = self.sender.spawn_blocking(move || {
            let details = details::read(&path);
            Message::Detailed(path, generation, details)
        });
        self.detailing = Some((generation, task));
    }

    /// Lets go of a picture moved to the trash, showing the one after it.
    fn trashed(&mut self, path: &Path) {
        let Some(at) = self.folder.iter().position(|listed| listed == path) else {
            return;
        };
        self.folder.remove(at);
        self.pictures.remove(path);
        self.reading.remove(path);
        if at < self.at {
            self.at -= 1;
        } else if at == self.at {
            self.at = self.at.min(self.folder.len().saturating_sub(1));
            self.show();
        }
    }

    /// Shows a picture put back from the trash in its place in the folder.
    fn returned(&mut self, path: PathBuf) {
        let same_folder = (self.folder.first()).is_none_or(|first| first.parent() == path.parent());
        if !same_folder {
            self.open(path);
            return;
        }
        if let Some(at) = self.folder.iter().position(|listed| *listed == path) {
            self.at = at;
            self.show();
            return;
        }
        let at = (self.folder).partition_point(|listed| folder::ordered(listed, &path).is_lt());
        self.folder.insert(at, path);
        self.at = at;
        self.show();
    }

    fn is_readable(&self) -> bool {
        self.current()
            .is_some_and(|path| matches!(self.pictures.get(path), Some(Picture::Read { .. })))
    }

    /// Whether the picture shown can be turned: a still picture, not a
    /// drawing, in a file that keeps its orientation.
    fn turnable(&self) -> bool {
        let Some(path) = self.current() else {
            return false;
        };
        let still = matches!(
            self.pictures.get(path),
            Some(Picture::Read { drawing: false, frames, .. }) if frames.len() == 1
        );
        still && orientation::keeps_orientation(path)
    }

    /// Writes the next turn waiting, unless one is being written.
    fn write_turn(&mut self) {
        if self.turning.is_some() {
            return;
        }
        let Some((path, turn)) = self.turns.pop_front() else {
            return;
        };
        self.turning = Some((path.clone(), turn));
        // Told however long it takes, so that the next turn starts from
        // what this one wrote.
        (self.sender)
            .spawn_blocking(move || {
                let turned = orientation::turn(&path, turn).map_err(|error| error.to_string());
                Message::Turned(path, turn, turned)
            })
            .detach();
    }

    fn start_trash(&mut self, path: PathBuf) {
        if !self.trashing.insert(path.clone()) {
            return;
        }
        // Told however long it takes, so that the folder never lists a
        // picture gone to the trash.
        (self.sender)
            .spawn_blocking(move || {
                let went = trash::put(&path).map_err(|error| error.to_string());
                Message::Trashed(path, went)
            })
            .detach();
    }

    fn request_trash(&mut self) -> bool {
        let Some(path) = self.current().map(Path::to_owned) else {
            return false;
        };
        if self.trashing.contains(&path) || self.pending_trash.contains(&path) {
            return false;
        }
        self.turns.retain(|(waiting, _)| *waiting != path);
        if self
            .turning
            .as_ref()
            .is_some_and(|(turning, _)| *turning == path)
        {
            self.pending_trash.push_back(path);
        } else {
            self.start_trash(path);
        }
        true
    }

    fn request_turn(&mut self, turn: Turn) -> bool {
        let Some(path) = self.current().map(Path::to_owned) else {
            return false;
        };
        if !self.turnable() || self.trashing.contains(&path) || self.pending_trash.contains(&path) {
            return false;
        }
        self.turns.push_back((path, turn));
        self.write_turn();
        true
    }

    fn finish_turn(&mut self, path: PathBuf, turn: Turn, turned: Result<(), String>) {
        self.turning = None;
        if let Some(pos) = self.pending_trash.iter().position(|queued| *queued == path) {
            self.pending_trash.remove(pos);
            self.start_trash(path);
            self.write_turn();
            return;
        }
        match turned {
            Ok(()) => self.changed(&path),
            Err(error) => {
                tracing::warn!("cannot turn {}: {error}", path.display());
                self.turns.retain(|(waiting, _)| *waiting != path);
                let toast = match turn {
                    Turn::Clockwise | Turn::Anticlockwise => {
                        tr!("toast-cannot-rotate", name = name(&path))
                    }
                    Turn::Horizontally | Turn::Vertically => {
                        tr!("toast-cannot-flip", name = name(&path))
                    }
                };
                self.sender.toast(toast);
            }
        }
        self.write_turn();
    }

    fn open_within(&mut self, folder: &Path, pictures: Vec<PathBuf>) {
        if pictures.is_empty() {
            self.sender
                .toast(tr!("toast-no-pictures-in-folder", name = name(folder)));
        } else {
            self.folder = pictures;
            self.at = 0;
            self.show();
        }
    }

    fn open_dropped(&mut self, paths: Vec<PathBuf>) {
        self.drop_state = DropState::Idle;
        self.listing = Some(self.sender.spawn_blocking(move || {
            if let Some(folder) = paths.iter().find(|path| path.is_dir()).cloned() {
                let pictures = folder::within(&folder);
                Message::DroppedResolved(DroppedTarget::Folder(folder, pictures))
            } else {
                let first = paths.into_iter().next().unwrap_or_default();
                Message::DroppedResolved(DroppedTarget::Unsupported(first))
            }
        }));
    }

    /// Lets go of what was read of the picture at `path`, which changed,
    /// and reads it again where it is shown.
    fn changed(&mut self, path: &Path) {
        self.reading.remove(path);
        if self
            .larger
            .as_ref()
            .is_some_and(|larger| larger.path == path)
        {
            self.larger = None;
        }
        if self.details.as_ref().is_some_and(|(read, _)| read == path) {
            self.details = None;
        }
        if self.current() == Some(path) {
            // What shows stays until the picture is read again.
            self.detailing = None;
            self.read_anyway(path.to_owned());
            self.read_details();
        } else {
            self.pictures.remove(path);
        }
    }

    fn read(&mut self, path: PathBuf) {
        if self.pictures.contains_key(&path) || self.reading.contains_key(&path) {
            return;
        }
        self.read_anyway(path);
    }

    /// Reads the picture at `path` to cover its room, whether or not it
    /// was read before.
    fn read_anyway(&mut self, path: PathBuf) {
        let (width, height) = self.room();
        let screen = self.screen.get();
        let cover = (
            ((width * screen).ceil() as u32).max(1),
            ((height * screen).ceil() as u32).max(1),
        );
        let read = path.clone();
        let generation = self.next_generation();
        let task = self.sender.spawn(async move {
            let decoded = decoded::covering(read.clone(), cover).await;
            Message::Read(
                read,
                generation,
                decoded
                    .map(Arc::new)
                    .map_err(|error| ReadFailure::from_load_error(&error)),
            )
        });
        self.reading.insert(path, (generation, task));
    }

    fn images(&self, decoded: &Decoded) -> Vec<(Option<Image>, Duration)> {
        let (width, height) = decoded.size;
        (decoded.frames.iter())
            .map(|(pixels, delay)| {
                let image = self.display.as_ref().and_then(|display| {
                    display.image_from_pixels(width, height, width * 4, pixels)
                });
                (image, *delay)
            })
            .collect()
    }

    fn take_read(
        &mut self,
        path: PathBuf,
        generation: u64,
        read: Result<Arc<Decoded>, ReadFailure>,
    ) -> bool {
        if self
            .reading
            .get(&path)
            .is_none_or(|(expected, _)| *expected != generation)
        {
            return false;
        }
        self.reading.remove(&path);
        let picture = match read {
            Ok(decoded) if decoded.frames.is_empty() => {
                tracing::warn!("cannot read {}: no frames decoded", path.display());
                Picture::Unreadable(UnreadableReason::DamagedOrUnsupported)
            }
            Ok(decoded) => {
                let frames = self.images(&decoded);
                if self.display.is_some() && frames.iter().all(|(image, _)| image.is_none()) {
                    tracing::warn!("cannot upload {} to display", path.display());
                    Picture::Unreadable(UnreadableReason::DamagedOrUnsupported)
                } else {
                    Picture::Read {
                        own: decoded.own,
                        size: decoded.size,
                        drawing: decoded.drawing,
                        frames,
                    }
                }
            }
            Err(failure) => {
                tracing::warn!("cannot read {}: {}", path.display(), failure.detail);
                Picture::Unreadable(failure.reason)
            }
        };
        let current = self.current() == Some(path.as_path());
        self.pictures.insert(path, picture);
        if current {
            self.fit();
            self.tick();
            self.read_larger();
        }
        true
    }

    fn take_larger(
        &mut self,
        path: &Path,
        generation: u64,
        read: Result<Arc<Decoded>, String>,
    ) -> bool {
        let matches = self.larger.as_ref().is_some_and(|larger| {
            larger.path == path
                && larger
                    .reading
                    .as_ref()
                    .is_some_and(|(expected, _)| *expected == generation)
        });
        if !matches {
            return false;
        }
        let uploaded = match read {
            Ok(decoded) => {
                let next = self
                    .images(&decoded)
                    .into_iter()
                    .next()
                    .and_then(|(image, _)| image);
                (self.display.is_none() || next.is_some()).then_some(next)
            }
            Err(error) => {
                tracing::warn!("cannot read {} larger: {error}", path.display());
                None
            }
        };
        let Some(larger) = self.larger.as_mut() else {
            return false;
        };
        larger.reading = None;
        if let Some(image) = uploaded {
            larger.image = image;
            larger.loaded_side = larger.side;
        } else if larger.image.is_some() {
            larger.side = larger.loaded_side;
        } else {
            self.larger = None;
        }
        true
    }

    /// Reads the picture shown again larger where it shows larger than it
    /// was read: a photo at its own size, a drawing at the size it shows.
    fn read_larger(&mut self) {
        let (Some(path), Some(shown)) = (self.current().map(Path::to_owned), self.shown()) else {
            return;
        };
        let Some(Picture::Read {
            own,
            size,
            drawing,
            frames,
        }) = self.pictures.get(&path)
        else {
            return;
        };
        if frames.len() > 1 {
            return;
        }
        let (own, drawing, base_side) = (*own, *drawing, size.0.max(size.1));
        let has = (self.larger.as_ref())
            .filter(|larger| larger.path == path)
            .map_or(base_side, |larger| larger.side);
        let wants = shown.drawn_side(self.zoom);
        if wants <= has as f32 * SHARP_ENOUGH {
            return;
        }
        let zoomed_in = shown.zoomed_in(self.zoom);
        let side = if drawing {
            (wants.ceil() as u32).div_ceil(DRAWN_STEP) * DRAWN_STEP
        } else if zoomed_in {
            own.0.max(own.1)
        } else {
            (wants.ceil() as u32).min(own.0.max(own.1))
        };
        if side <= has {
            return;
        }
        let read = path.clone();
        let generation = self.next_generation();
        let (width, height) = self.room();
        let screen = self.screen.get();
        let cover = (
            ((width * screen).ceil() as u32).max(1),
            ((height * screen).ceil() as u32).max(1),
        );
        let reading = self.sender.spawn(async move {
            let decoded = if !drawing && !zoomed_in {
                decoded::covering(read.clone(), cover).await
            } else {
                decoded::whole(read.clone(), own, drawing.then_some(side)).await
            };
            Message::ReadWhole(
                read,
                generation,
                decoded.map(Arc::new).map_err(|error| error.to_string()),
            )
        });
        let (image, loaded_side) = (self.larger.take())
            .filter(|larger| larger.path == path)
            .map_or((None, base_side), |larger| {
                (larger.image, larger.loaded_side)
            });
        self.larger = Some(Larger {
            path,
            side,
            loaded_side,
            image,
            reading: Some((generation, reading)),
        });
    }

    fn fit(&mut self) {
        if let Some(shown) = self.shown() {
            self.zoom = shown.fitted();
        }
    }

    /// Shows the next frame of a moving picture after the one shown.
    fn tick(&mut self) {
        if self.suspended.get() {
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

    /// `(x, y)` on the window, from the middle of the picture's room.
    fn in_room(&self, (x, y): (f32, f32)) -> (f32, f32) {
        self.place.map_or((0.0, 0.0), |place| {
            (
                x - (place.x + place.width / 2.0),
                y - (place.y + place.height / 2.0),
            )
        })
    }

    fn zoom_to(&mut self, zoom: Zoom) {
        self.zoom = zoom;
        self.read_larger();
    }

    fn scrolled(&mut self, scroll: ScrollDelta) {
        let Some(shown) = self.shown() else {
            return;
        };
        let at = self.in_room((scroll.x, scroll.y));
        if scroll.notches {
            self.following = false;
            self.zoom_to(shown.zoomed(self.zoom, NOTCH_ZOOM.powf(-scroll.dy), at));
        } else if scroll.keys.control {
            self.following = true;
            self.zoom_to(shown.zoomed(self.zoom, PIXEL_ZOOM.powf(-scroll.dy), at));
        } else if shown.zoomed_in(self.zoom) {
            self.following = true;
            self.zoom = shown.moved(self.zoom, (-scroll.dx, -scroll.dy));
        }
    }

    fn pinched(&mut self, pinch: Pinch) {
        let Some(shown) = self.shown() else {
            return;
        };
        let at = self.in_room((pinch.x, pinch.y));
        match pinch.phase {
            Phase::Down => {
                self.following = true;
                self.pinch = Some((self.zoom, at));
            }
            Phase::Moved => {}
            Phase::Up | Phase::Canceled => {
                self.following = false;
                self.pinch = None;
                self.zoom_to(shown.held(self.zoom));
                return;
            }
        }
        if let Some((from, began)) = self.pinch {
            let zoomed = shown.zoomed(from, pinch.scale, began);
            self.zoom = shown.moved(zoomed, (at.0 - began.0, at.1 - began.1));
        }
    }

    fn dragged(&mut self, drag: Drag) {
        let Some(shown) = self.shown() else {
            return;
        };
        match drag.phase {
            DragPhase::Began => {
                self.following = true;
                self.drag = Some(self.zoom);
            }
            DragPhase::Moved => {}
            DragPhase::Ended | DragPhase::Refused => {
                self.following = false;
                self.drag = None;
                let swiped = std::mem::take(&mut self.swipe);
                if swiped.abs() > TURN {
                    let to = if swiped < 0.0 {
                        Some(self.at + 1)
                    } else {
                        self.at.checked_sub(1)
                    };
                    if let Some(to) = to {
                        self.step(to);
                    }
                }
                self.read_larger();
                return;
            }
        }
        let Some(from) = self.drag else {
            return;
        };
        if shown.zoomed_in(from) {
            self.zoom = shown.moved(from, (drag.dx, drag.dy));
        } else {
            self.swipe = drag.dx;
        }
    }
    fn apply(&mut self, message: Message) -> bool {
        match message {
            Message::Open(path) => {
                self.drop_state = DropState::Idle;
                self.open(path);
            }
            Message::OpenFolder(folder) => {
                self.drop_state = DropState::Idle;
                self.listing = Some(self.sender.spawn_blocking(move || {
                    let pictures = folder::within(&folder);
                    Message::Within(folder, pictures)
                }));
            }
            Message::OpenDropped(paths) => self.open_dropped(paths),
            Message::DroppedResolved(target) => {
                self.listing = None;
                match target {
                    DroppedTarget::Folder(folder, pictures) => {
                        self.open_within(&folder, pictures);
                    }
                    DroppedTarget::Unsupported(path) => self
                        .sender
                        .toast(tr!("toast-unsupported-file", name = name(&path))),
                }
            }
            Message::Within(folder, pictures) => {
                self.listing = None;
                self.open_within(&folder, pictures);
            }
            Message::Choose => {
                self.choosing = Some(self.sender.spawn(async {
                    let asked = files::Asked::new(tr!("dialog-open-picture"))
                        .filter(tr!("filter-pictures"), ["image/*"]);
                    match files::open(asked).await {
                        Ok(chosen) => Message::Chosen(Ok(chosen.into_iter().next())),
                        Err(error) => {
                            tracing::warn!("cannot ask for a picture: {error}");
                            Message::Chosen(Err(error.to_string()))
                        }
                    }
                }));
            }
            Message::Chosen(chosen) => {
                self.choosing = None;
                match chosen {
                    Ok(Some(path)) => self.open(path),
                    Ok(None) => return false,
                    Err(error) => self
                        .sender
                        .toast(tr!("toast-cannot-choose-picture", error = error)),
                }
            }
            Message::Listed(path, folder) => {
                self.listing = None;
                if self.current() == Some(path.as_path())
                    && let Some(at) = folder.iter().position(|listed| *listed == path)
                {
                    self.folder = folder;
                    self.at = at;
                    for at in [self.at.checked_sub(1), Some(self.at + 1)]
                        .into_iter()
                        .flatten()
                    {
                        if let Some(path) = self.folder.get(at).cloned() {
                            self.read(path);
                        }
                    }
                }
            }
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
            Message::Placed(place) => {
                if !place.width.is_finite()
                    || !place.height.is_finite()
                    || place.width <= 0.0
                    || place.height <= 0.0
                {
                    return false;
                }
                let resized = self
                    .place
                    .is_none_or(|was| (was.width, was.height) != (place.width, place.height));
                // Whether it was zoomed in is told by the room it was in.
                let zoomed_in = self.shown().is_some_and(|was| was.zoomed_in(self.zoom));
                self.place = Some(place);
                if resized && let Some(shown) = self.shown() {
                    self.zoom = if zoomed_in {
                        shown.held(self.zoom)
                    } else {
                        shown.fitted()
                    };
                    self.read_larger();
                }
                return resized;
            }
            Message::Pointed(at) => {
                let was_resting = self.resting;
                self.pointer = at;
                if at.is_some() && (self.fullscreen.get() || self.resting) {
                    self.wake();
                }
                return self.resting != was_resting;
            }
            Message::DropHover(at) => {
                let next = if at.is_some() {
                    DropState::Hovering
                } else {
                    DropState::Idle
                };
                let was_hover = self.drop_state;
                let was_resting = self.resting;
                self.drop_state = next;
                self.pointer = at;
                if at.is_some() && (self.fullscreen.get() || self.resting) {
                    self.wake();
                }
                return self.drop_state != was_hover || self.resting != was_resting;
            }
            Message::WindowChanged(geometry) => {
                let was_suspended = self.suspended.replace(geometry.state.suspended);
                if geometry.state.suspended != was_suspended {
                    if geometry.state.suspended {
                        self.ticking = None;
                    } else {
                        self.tick();
                    }
                }
                let next_mode = if geometry.state.fullscreen {
                    WindowMode::Fullscreen
                } else {
                    WindowMode::Windowed
                };
                let fullscreen_changed = next_mode != self.window_mode;
                if fullscreen_changed {
                    self.window_mode = next_mode;
                    self.fullscreen.set(geometry.state.fullscreen);
                    if geometry.state.fullscreen {
                        self.wake();
                    } else {
                        self.resting = false;
                        self.rest = None;
                    }
                }
                return fullscreen_changed;
            }
            Message::ScaleChanged(scale) => {
                if !scale.is_finite() || scale <= 0.0 {
                    return false;
                }
                self.screen.set(scale);
                self.read_larger();
                return false;
            }
            Message::Scrolled(scroll) => {
                let before = (self.zoom, self.following);
                self.scrolled(scroll);
                return (self.zoom, self.following) != before;
            }
            Message::Pinched(pinch) => {
                let before = (self.zoom, self.following);
                self.pinched(pinch);
                return (self.zoom, self.following) != before;
            }
            Message::Dragged(drag) => {
                let before = (self.zoom, self.swipe, self.following, self.at);
                self.dragged(drag);
                return (self.zoom, self.swipe, self.following, self.at) != before;
            }
            Message::Toggle => {
                if let Some(shown) = self.shown() {
                    self.following = false;
                    let at = self.pointer.map_or((0.0, 0.0), |at| self.in_room(at));
                    self.zoom_to(shown.toggled(self.zoom, at));
                } else {
                    return false;
                }
            }
            Message::ZoomBy(factor) => {
                if let Some(shown) = self.shown() {
                    self.following = false;
                    self.zoom_to(shown.zoomed(self.zoom, factor, (0.0, 0.0)));
                } else {
                    return false;
                }
            }
            Message::Whole => {
                self.following = false;
                self.fit();
            }
            Message::Actual => {
                if let Some(shown) = self.shown() {
                    self.following = false;
                    let base = if self.zoom.scale.is_finite() && self.zoom.scale > 0.0 {
                        self.zoom
                    } else {
                        shown.fitted()
                    };
                    let factor = shown.actual() / base.scale;
                    self.zoom_to(shown.zoomed(base, factor, (0.0, 0.0)));
                } else {
                    return false;
                }
            }
            Message::Fullscreen(fullscreen) => {
                self.sender.fullscreen(fullscreen);
                if fullscreen {
                    self.wake();
                } else {
                    self.resting = false;
                    self.rest = None;
                }
            }
            Message::Rested(moves) => {
                let was_resting = self.resting;
                let on_toolbar = self.pointer.is_some_and(|(_, y)| y < TOOLBAR);
                self.resting = moves == self.moves && self.fullscreen.get() && !on_toolbar;
                return self.resting != was_resting;
            }
            Message::Tapped => {
                let was_resting = self.resting;
                if self.resting {
                    self.wake();
                } else if self.fullscreen.get() {
                    self.resting = true;
                }
                return self.resting != was_resting;
            }
            Message::Tick(shown) => {
                if shown == self.shown {
                    self.played += 1;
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
                let matches = self.current() == Some(path.as_path())
                    && self
                        .detailing
                        .as_ref()
                        .is_some_and(|(expected, _)| *expected == generation);
                if matches {
                    self.detailing = None;
                    self.details = Some((path, details));
                } else {
                    return false;
                }
            }
            Message::Copy => {
                if let (Some(path), Some(display)) = (self.current(), &self.display) {
                    let uri = meridian_desktop::exec::uri_of_path(path);
                    display.copy_files(vec![uri], false);
                    self.sender.toast(tr!("toast-picture-copied"));
                }
            }
            Message::Trash => return self.request_trash(),
            Message::Trashed(path, went) => {
                self.trashing.remove(&path);
                match went {
                    Ok(went) => {
                        self.trashed(&path);
                        self.sender.toast_action(
                            tr!("toast-moved-to-trash", name = name(&path)),
                            tr!("action-undo"),
                            Message::PutBack(went),
                        );
                    }
                    Err(error) => {
                        tracing::warn!("{error}");
                        self.sender
                            .toast(tr!("toast-cannot-trash", name = name(&path)));
                    }
                }
            }
            Message::PutBack(went) => {
                (self.sender)
                    .spawn_blocking(move || {
                        Message::Returned(trash::put_back(&went).map_err(|error| error.to_string()))
                    })
                    .detach();
            }
            Message::Catalogued(catalog) => {
                self.cataloguing = None;
                self.catalog = Some(catalog);
                self.find_openers();
            }
            Message::OpenWith(app_id) => {
                if let Some(path) = self.current() {
                    let uri = meridian_desktop::exec::uri_of_path(path);
                    self.sender.open_in(app_id, uri);
                }
            }
            Message::SetWallpaper => {
                if self.is_readable()
                    && let Some(path) = self.current().map(Path::to_owned)
                {
                    self.wallpapering = Some(self.sender.spawn(async move {
                        let set = wallpaper::set(&path).await;
                        Message::WallpaperSet(path, set.map_err(|error| error.to_string()))
                    }));
                }
            }
            Message::WallpaperSet(path, set) => {
                self.wallpapering = None;
                match set {
                    Ok(true) => self.sender.toast(tr!("toast-wallpaper-set")),
                    Ok(false) => {}
                    Err(error) => {
                        tracing::warn!("cannot set {} as the wallpaper: {error}", path.display());
                        self.sender
                            .toast(tr!("toast-cannot-set-wallpaper", name = name(&path)));
                    }
                }
            }
            Message::Turn(turn) => return self.request_turn(turn),
            Message::Turned(path, turn, turned) => self.finish_turn(path, turn, turned),
            Message::Returned(back) => match back {
                Ok(path) => self.returned(path),
                Err(error) => {
                    tracing::warn!("{error}");
                    self.sender.toast(tr!("toast-cannot-restore"));
                }
            },
        }
        true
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
        let scale = cx.scale();
        let prev_scale = self.screen.replace(scale);
        if (scale - prev_scale).abs() > f32::EPSILON {
            self.sender.send(Message::ScaleChanged(scale));
        }
        self.fullscreen.set(cx.fullscreen());
        let fullscreen = cx.fullscreen();
        let resting = self.resting && fullscreen;
        let window_title = self.current().map_or_else(
            || "Frame".to_owned(),
            |path| tr!("window-title", name = name(path)),
        );
        let body = Body::page(self.page(cx, resting))
            .window_title(window_title)
            .menu(self.menu())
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
        let body = match self.current() {
            Some(path) => body
                .info(self.details_panel(path, cx.clock_24h()))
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

impl Frame {
    fn picture_room(&self, cx: &Context, resting: bool) -> View<Message> {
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

    fn uses_dark_canvas(&self, fullscreen: bool) -> bool {
        fullscreen
            && self.current().is_some_and(|path| {
                !matches!(self.pictures.get(path), Some(Picture::Unreadable(_)))
            })
    }

    fn page(&self, cx: &Context, resting: bool) -> Page<Message> {
        let fullscreen = cx.fullscreen();
        let mut page = Page::new(self.picture_room(cx, resting))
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

    fn shortcuts(&self) -> Vec<ShortcutSection> {
        let keys = |label: String, bindings: &[&str]| {
            (
                label,
                bindings.iter().map(|key| (*key).to_owned()).collect(),
            )
        };
        let fullscreen = self.fullscreen.get();
        let mut items = vec![keys(tr!("shortcut-open"), &["<Control>o"])];
        if self.current().is_some() {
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
    fn menu(&self) -> Vec<Vec<MenuItem<Message>>> {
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
                let larger = (self.larger.as_ref())
                    .filter(|larger| larger.path == path)
                    .and_then(|larger| larger.image.as_ref());
                let frame = larger.or_else(|| frames[self.played % frames.len()].0.as_ref());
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
        let drawn: View<Message> = match image {
            Some(image) => meridian_toolkit::image(image),
            None => empty(),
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
        if self.following {
            picture
        } else {
            picture.animate(Spring::QUICK)
        }
    }
}

impl Frame {
    /// What is known of the picture at `path`: what it shows, of its file,
    /// and of the camera it was taken with.
    fn details_panel(&self, path: &Path, clock_24h: bool) -> View<Message> {
        let mut file = Vec::new();
        if let Some(Picture::Read { own, .. }) = self.pictures.get(path) {
            file.push(detail(
                tr!("detail-dimensions"),
                tr!("detail-dimensions-value", width = own.0, height = own.1),
            ));
        }
        let mut camera = Vec::new();
        if let Some((_, details)) = self.details.as_ref().filter(|(read, _)| read == path) {
            file.extend(
                (details.bytes).map(|bytes| detail(tr!("detail-size"), details::size(bytes))),
            );
            file.extend(
                (details.modified)
                    .map(|at| detail(tr!("detail-modified"), details::written(at, clock_24h))),
            );
            camera.extend(
                (details.taken)
                    .map(|at| detail(tr!("detail-taken"), details::written(at, clock_24h))),
            );
            camera.extend(
                (details.camera.clone()).map(|camera| detail(tr!("detail-camera"), camera)),
            );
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

fn name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests;
