use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use meridian_toolkit::Image;

use crate::{
    decoded::{self, Decoded},
    details::{self, Details},
};

use super::{Frame, FrameSlot, Larger, Message, Picture, ReadFailure, UnreadableReason};

/// How much larger than what was read a picture shows before it is read
/// again larger.
const SHARP_ENOUGH: f32 = 1.1;
/// A drawing drawn again larger is drawn a whole number of these pixels on
/// its longest side, so that zooming draws it again only now and then.
const DRAWN_STEP: u32 = 512;

pub(crate) fn target_drawn_side(wants: f32) -> u32 {
    if !wants.is_finite() || wants <= 0.0 {
        return DRAWN_STEP;
    }
    let rounded = wants.ceil();
    if rounded >= decoded::LARGEST as f32 {
        return decoded::LARGEST;
    }
    (rounded as u32)
        .div_ceil(DRAWN_STEP)
        .saturating_mul(DRAWN_STEP)
        .min(decoded::LARGEST)
}

impl Frame {
    /// Reads what the file of the picture shown says of it, while the
    /// details are shown.
    pub(super) fn read_details(&mut self) {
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

    pub(super) fn take_detailed(
        &mut self,
        path: PathBuf,
        generation: u64,
        details: Details,
    ) -> bool {
        let matches = self.current() == Some(path.as_path())
            && self
                .detailing
                .as_ref()
                .is_some_and(|(expected, _)| *expected == generation);
        if matches {
            self.detailing = None;
            self.details = Some((path, Arc::new(details)));
            self.details_rev = self.details_rev.wrapping_add(1);
        }
        matches
    }

    /// Lets go of what was read of the picture at `path`, which changed,
    /// and reads it again where it is shown.
    pub(super) fn changed(&mut self, path: &Path) {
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
            self.details_rev = self.details_rev.wrapping_add(1);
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

    pub(super) fn read(&mut self, path: PathBuf) {
        if self.pictures.contains_key(&path) || self.reading.contains_key(&path) {
            return;
        }
        self.read_anyway(path);
    }

    /// Reads the picture at `path` to cover its room, whether or not it
    /// was read before.
    pub(super) fn read_anyway(&mut self, path: PathBuf) {
        let (width, height) = self.room();
        let screen = self.screen;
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

    fn upload_frame(&self, (width, height): (u32, u32), pixels: &[u8]) -> Option<Image> {
        self.display
            .as_ref()
            .and_then(|display| display.image_from_pixels(width, height, width * 4, pixels))
    }

    pub(super) fn ensure_current_frame_uploaded(&mut self) {
        let Some(path) = self.current().map(Path::to_owned) else {
            return;
        };
        let Some(Picture::Read { size, frames, .. }) = self.pictures.get_mut(&path) else {
            return;
        };
        if frames.is_empty() {
            return;
        }
        let idx = self.played % frames.len();
        if !matches!(frames[idx].0, FrameSlot::Pending(_)) {
            return;
        }
        let size = *size;
        let slot = std::mem::replace(&mut frames[idx].0, FrameSlot::Uploaded(None));
        if let FrameSlot::Pending(pixels) = slot {
            let image = self
                .display
                .as_ref()
                .and_then(|display| display.image_from_pixels(size.0, size.1, size.0 * 4, &pixels));
            frames[idx].0 = FrameSlot::Uploaded(image);
        }
    }

    pub(super) fn take_read(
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
                let own = decoded.own;
                let size = decoded.size;
                let drawing = decoded.drawing;
                let raw_frames = match Arc::try_unwrap(decoded) {
                    Ok(owned) => owned.frames,
                    Err(shared) => shared.frames.clone(),
                };
                if raw_frames.len() == 1 {
                    let (pixels, delay) = &raw_frames[0];
                    let image = self.upload_frame(size, pixels);
                    if self.display.is_some() && image.is_none() {
                        tracing::warn!("cannot upload {} to display", path.display());
                        Picture::Unreadable(UnreadableReason::DamagedOrUnsupported)
                    } else {
                        Picture::Read {
                            own,
                            size,
                            drawing,
                            frames: vec![(FrameSlot::Uploaded(image), *delay)],
                        }
                    }
                } else {
                    let frames = raw_frames
                        .into_iter()
                        .map(|(pixels, delay)| (FrameSlot::Pending(pixels), delay))
                        .collect();
                    Picture::Read {
                        own,
                        size,
                        drawing,
                        frames,
                    }
                }
            }
            Err(failure) => {
                tracing::warn!("cannot read {}: {failure}", path.display());
                Picture::Unreadable(failure.reason)
            }
        };
        let current = self.current() == Some(path.as_path());
        self.pictures.insert(path, picture);
        if current {
            self.ensure_current_frame_uploaded();
            self.fit();
            self.tick();
            self.read_larger();
        }
        true
    }

    pub(super) fn take_larger(
        &mut self,
        path: &Path,
        generation: u64,
        read: Result<Arc<Decoded>, ReadFailure>,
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
                let next = decoded
                    .frames
                    .first()
                    .and_then(|(pixels, _)| self.upload_frame(decoded.size, pixels));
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
    pub(super) fn read_larger(&mut self) {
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
            target_drawn_side(wants)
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
        let screen = self.screen;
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
                decoded
                    .map(Arc::new)
                    .map_err(|error| ReadFailure::from_load_error(&error)),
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
}
