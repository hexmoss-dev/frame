use std::path::{Path, PathBuf};

use meridian_files::trash;
use meridian_toolkit::{files, wallpaper};

use crate::{
    folder,
    orientation::{self, Turn},
    tr,
};

use super::{ActionError, DropState, DroppedTarget, Frame, Message, Picture, name};

impl Frame {
    pub(super) fn open_folder(&mut self, folder: PathBuf) {
        self.drop_state = DropState::Idle;
        self.listing = Some(self.sender.spawn_blocking(move || {
            let pictures = folder::within(&folder);
            Message::Within(folder, pictures)
        }));
    }

    pub(super) fn open_within(&mut self, folder: &Path, pictures: Vec<PathBuf>) {
        if pictures.is_empty() {
            self.sender
                .toast(tr!("toast-no-pictures-in-folder", name = name(folder)));
        } else {
            self.folder = pictures;
            self.at = 0;
            self.show();
        }
    }

    pub(super) fn open_dropped(&mut self, paths: Vec<PathBuf>) {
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

    pub(super) fn resolve_dropped(&mut self, target: DroppedTarget) {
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

    pub(super) fn choose(&mut self) {
        self.choosing = Some(self.sender.spawn(async {
            let asked = files::Asked::new(tr!("dialog-open-picture"))
                .filter(tr!("filter-pictures"), ["image/*"]);
            match files::open(asked).await {
                Ok(chosen) => Message::Chosen(Ok(chosen.into_iter().next())),
                Err(error) => {
                    tracing::warn!("cannot ask for a picture: {error}");
                    Message::Chosen(Err(ActionError::Choose(error.to_string())))
                }
            }
        }));
    }

    pub(super) fn finish_choose(&mut self, chosen: Result<Option<PathBuf>, ActionError>) -> bool {
        self.choosing = None;
        match chosen {
            Ok(Some(path)) => self.open(path),
            Ok(None) => return false,
            Err(error) => self.sender.toast(tr!(
                "toast-cannot-choose-picture",
                error = error.to_string()
            )),
        }
        true
    }

    pub(super) fn listed(&mut self, path: &Path, folder: Vec<PathBuf>) {
        self.listing = None;
        if self.current() == Some(path)
            && let Some(at) = folder.iter().position(|listed| listed == path)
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

    /// Whether the picture shown can be turned: a still picture, not a
    /// drawing, in a file that keeps its orientation.
    pub(super) fn turnable(&self) -> bool {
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
                let turned = orientation::turn(&path, turn)
                    .map_err(|error| ActionError::Turn(error.to_string()));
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
                let went = trash::put(&path).map_err(|error| ActionError::Trash(error.to_string()));
                Message::Trashed(path, went)
            })
            .detach();
    }

    pub(super) fn request_trash(&mut self) -> bool {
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

    pub(super) fn finish_trash(&mut self, path: &Path, went: Result<PathBuf, ActionError>) {
        self.trashing.remove(path);
        match went {
            Ok(went) => {
                self.trashed(path);
                self.sender.toast_action(
                    tr!("toast-moved-to-trash", name = name(path)),
                    tr!("action-undo"),
                    Message::PutBack(went),
                );
            }
            Err(error) => {
                tracing::warn!("{error}");
                self.sender
                    .toast(tr!("toast-cannot-trash", name = name(path)));
            }
        }
    }

    pub(super) fn put_back(&self, went: PathBuf) {
        (self.sender)
            .spawn_blocking(move || {
                Message::Returned(
                    trash::put_back(&went).map_err(|error| ActionError::Restore(error.to_string())),
                )
            })
            .detach();
    }

    pub(super) fn finish_return(&mut self, back: Result<PathBuf, ActionError>) {
        match back {
            Ok(path) => self.returned(path),
            Err(error) => {
                tracing::warn!("{error}");
                self.sender.toast(tr!("toast-cannot-restore"));
            }
        }
    }

    pub(super) fn request_turn(&mut self, turn: Turn) -> bool {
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

    pub(super) fn finish_turn(
        &mut self,
        path: PathBuf,
        turn: Turn,
        turned: Result<(), ActionError>,
    ) {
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

    pub(super) fn copy_current(&self) {
        if let (Some(path), Some(display)) = (self.current(), &self.display) {
            let uri = meridian_desktop::exec::uri_of_path(path);
            display.copy_files(vec![uri], false);
            self.sender.toast(tr!("toast-picture-copied"));
        }
    }

    pub(super) fn open_with(&self, app_id: String) {
        if let Some(path) = self.current() {
            let uri = meridian_desktop::exec::uri_of_path(path);
            self.sender.open_in(app_id, uri);
        }
    }

    pub(super) fn set_wallpaper(&mut self) {
        if self.is_readable()
            && let Some(path) = self.current().map(Path::to_owned)
        {
            self.wallpapering = Some(self.sender.spawn(async move {
                let set = wallpaper::set(&path).await;
                Message::WallpaperSet(
                    path,
                    set.map_err(|error| ActionError::Wallpaper(error.to_string())),
                )
            }));
        }
    }

    pub(super) fn finish_wallpaper(&mut self, path: &Path, set: Result<bool, ActionError>) {
        self.wallpapering = None;
        match set {
            Ok(true) => self.sender.toast(tr!("toast-wallpaper-set")),
            Ok(false) => {}
            Err(error) => {
                tracing::warn!("cannot set {} as the wallpaper: {error}", path.display());
                self.sender
                    .toast(tr!("toast-cannot-set-wallpaper", name = name(path)));
            }
        }
    }
}
