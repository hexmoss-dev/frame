//! Pictures read to be shown, their pixels made ready for a window's
//! images away from the main loop.

use std::{path::PathBuf, time::Duration};

use meridian_picture::{Frames, LoadError, Picture};
use meridian_toolkit::Pixels;

/// The longest side a picture is read at whole: as large as images go on
/// most graphics cards.
pub(crate) const LARGEST: u32 = 16_384;

/// How long a frame shows that says it shows for next to no time, as
/// moving pictures made for browsers expect.
const SHORTEST_FRAME: Duration = Duration::from_millis(20);
const NO_TIME_FRAME: Duration = Duration::from_millis(100);

/// A picture read: its own size, the size it was read at, whether it is a
/// drawing, and its frames as premultiplied ARGB8888 in the machine's byte
/// order, each with how long it shows.
#[derive(Debug)]
pub struct Decoded {
    pub own: (u32, u32),
    pub size: (u32, u32),
    pub drawing: bool,
    pub frames: Vec<(Vec<u8>, Duration)>,
}

/// The picture at `path` read to cover `cover` pixels, every frame of it.
///
/// # Errors
/// As [`meridian_picture::load_frames`].
pub async fn covering(path: PathBuf, cover: (u32, u32)) -> Result<Decoded, LoadError> {
    let read = meridian_picture::load_frames(&path, Some(cover)).await?;
    Ok(blocking::unblock(move || Decoded::of(read)).await)
}

/// The picture at `path` read at its own size, or a drawing drawn `side`
/// pixels on its longest side, `own` being its own size.
///
/// # Errors
/// As [`meridian_picture::load`].
pub async fn whole(
    path: PathBuf,
    own: (u32, u32),
    side: Option<u32>,
) -> Result<Decoded, LoadError> {
    let picture = match side {
        Some(side) => meridian_picture::load_drawn(&path, Some(LARGEST), Some(side)).await?,
        None => meridian_picture::load(&path, Some(LARGEST)).await?,
    };
    Ok(blocking::unblock(move || {
        let read = Frames {
            frames: vec![(picture, Duration::ZERO)],
            own,
        };
        Decoded::of(read)
    })
    .await)
}

/// Decodes the full-resolution pixels for editing: the current frame of an
/// animated picture, a rasterized drawing at its own dimensions, or a static
/// raster image at full size.
///
/// # Errors
/// As [`meridian_picture::load`] or [`meridian_picture::load_frames`].
pub async fn frame_pixels(
    path: PathBuf,
    own: (u32, u32),
    frame_index: usize,
    drawing: bool,
    animated: bool,
) -> Result<Pixels, LoadError> {
    let picture = if animated {
        let read = meridian_picture::load_frames(&path, None).await?;
        let count = read.frames.len();
        if count == 0 {
            return Err(LoadError::Refused("no frames decoded".to_owned()));
        }
        read.frames
            .into_iter()
            .nth(frame_index % count)
            .map(|(picture, _)| picture)
            .ok_or_else(|| LoadError::Refused("no frames decoded".to_owned()))?
    } else if drawing {
        let side = own.0.max(own.1).clamp(1, LARGEST);
        meridian_picture::load_drawn(&path, Some(LARGEST), Some(side)).await?
    } else {
        meridian_picture::load(&path, Some(LARGEST)).await?
    };
    Ok(blocking::unblock(move || {
        let width = picture.width;
        let height = picture.height;
        let stride = width.saturating_mul(4);
        Pixels {
            width,
            height,
            stride,
            bytes: argb(picture),
        }
    })
    .await)
}

impl Decoded {
    fn of(read: Frames) -> Self {
        let (size, drawing) = read.frames.first().map_or(((0, 0), false), |(picture, _)| {
            ((picture.width, picture.height), picture.drawing)
        });
        let moving = read.frames.len() > 1;
        let frames = read
            .frames
            .into_iter()
            .map(|(picture, delay)| {
                let delay = if moving && delay < SHORTEST_FRAME {
                    NO_TIME_FRAME
                } else {
                    delay
                };
                (argb(picture), delay)
            })
            .collect();
        Self {
            own: read.own,
            size,
            drawing,
            frames,
        }
    }
}

/// `picture`'s pixels premultiplied, as ARGB8888 in the machine's byte
/// order.
fn argb(picture: Picture) -> Vec<u8> {
    let mut pixels = picture.pixels;
    let (chunks, remainder) = pixels.as_chunks_mut::<256>();
    for block in chunks {
        if block.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255) {
            swizzle_opaque(block);
        } else {
            premultiply_block(block);
        }
    }
    premultiply_block(remainder);
    pixels
}

fn swizzle_opaque(block: &mut [u8]) {
    #[cfg(target_endian = "little")]
    {
        for pixel in block.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
    }
    #[cfg(not(target_endian = "little"))]
    {
        for pixel in block.as_chunks_mut::<4>().0 {
            let word = 0xff00_0000
                | (u32::from(pixel[0]) << 16)
                | (u32::from(pixel[1]) << 8)
                | u32::from(pixel[2]);
            *pixel = word.to_ne_bytes();
        }
    }
}

fn premultiply_block(block: &mut [u8]) {
    for pixel in block.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        let word = if alpha == 255 {
            0xff00_0000
                | (u32::from(pixel[0]) << 16)
                | (u32::from(pixel[1]) << 8)
                | u32::from(pixel[2])
        } else if alpha == 0 {
            0
        } else {
            (alpha << 24)
                | (premultiply_channel(pixel[0], alpha) << 16)
                | (premultiply_channel(pixel[1], alpha) << 8)
                | premultiply_channel(pixel[2], alpha)
        };
        *pixel = word.to_ne_bytes();
    }
}

#[inline]
const fn premultiply_channel(channel: u8, alpha: u32) -> u32 {
    let prod = channel as u32 * alpha + 128;
    (prod + (prod >> 8)) >> 8
}

#[cfg(test)]
mod tests;
