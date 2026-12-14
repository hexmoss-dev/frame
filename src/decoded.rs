//! Pictures read to be shown, their pixels made ready for a window's
//! images away from the main loop.

use std::{path::PathBuf, time::Duration};

use meridian_picture::{Frames, LoadError, Picture};

/// The longest side a picture is read at whole: as large as images go on
/// most graphics cards.
const LARGEST: u32 = 16_384;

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
    let mut chunks = pixels.chunks_exact_mut(256);
    for block in &mut chunks {
        if block.chunks_exact(4).all(|pixel| pixel[3] == 255) {
            swizzle_opaque(block);
        } else {
            premultiply_block(block);
        }
    }
    premultiply_block(chunks.into_remainder());
    pixels
}

fn swizzle_opaque(block: &mut [u8]) {
    #[cfg(target_endian = "little")]
    {
        for pixel in block.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
    }
    #[cfg(not(target_endian = "little"))]
    {
        for pixel in block.chunks_exact_mut(4) {
            let word = 0xff00_0000
                | (u32::from(pixel[0]) << 16)
                | (u32::from(pixel[1]) << 8)
                | u32::from(pixel[2]);
            pixel.copy_from_slice(&word.to_ne_bytes());
        }
    }
}

fn premultiply_block(block: &mut [u8]) {
    for pixel in block.chunks_exact_mut(4) {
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
        pixel.copy_from_slice(&word.to_ne_bytes());
    }
}

#[inline]
const fn premultiply_channel(channel: u8, alpha: u32) -> u32 {
    let prod = channel as u32 * alpha + 128;
    (prod + (prod >> 8)) >> 8
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use meridian_picture::{Frames, Picture};

    use super::{Decoded, premultiply_channel};

    #[test]
    fn pixels_are_premultiplied_in_the_machine_s_order_and_quick_frames_slowed() {
        let picture = |pixels: Vec<u8>| Picture {
            width: 1,
            height: 1,
            pixels,
            drawing: false,
        };
        let read = Frames {
            frames: vec![
                (picture(vec![255, 128, 0, 128]), Duration::ZERO),
                (picture(vec![0, 0, 255, 255]), Duration::from_millis(60)),
            ],
            own: (2, 2),
        };
        let decoded = Decoded::of(read);
        let word = u32::from_ne_bytes(decoded.frames[0].0.clone().try_into().unwrap());
        assert_eq!(word, 0x8080_4000);
        assert_eq!(decoded.frames[0].1, Duration::from_millis(100));
        assert_eq!(decoded.frames[1].1, Duration::from_millis(60));
        assert_eq!((decoded.own, decoded.size), ((2, 2), (1, 1)));
    }

    #[test]
    fn premultiply_channel_matches_rounded_division_for_every_byte_pair() {
        for alpha in 0u32..=255 {
            for channel in 0u8..=255 {
                let expected = (u32::from(channel) * alpha + 127) / 255;
                assert_eq!(premultiply_channel(channel, alpha), expected);
            }
        }
    }

    #[test]
    fn argb_handles_opaque_and_transparent_blocks_across_block_boundaries() {
        let mut pixels = Vec::with_capacity(70 * 4);
        for i in 0u8..64 {
            pixels.extend_from_slice(&[i, i.wrapping_add(1), i.wrapping_add(2), 255]);
        }
        pixels.extend_from_slice(&[200, 100, 50, 0]);
        pixels.extend_from_slice(&[255, 128, 0, 128]);
        let read = Frames {
            frames: vec![(
                Picture {
                    width: 66,
                    height: 1,
                    pixels,
                    drawing: false,
                },
                Duration::ZERO,
            )],
            own: (66, 1),
        };
        let out = &Decoded::of(read).frames[0].0;
        let first = u32::from_ne_bytes(out[0..4].try_into().unwrap());
        assert_eq!(first, 0xff00_0102);
        let sixty_fourth = u32::from_ne_bytes(out[63 * 4..64 * 4].try_into().unwrap());
        assert_eq!(sixty_fourth, 0xff3f_4041);
        let clear = u32::from_ne_bytes(out[64 * 4..65 * 4].try_into().unwrap());
        assert_eq!(clear, 0);
        let half = u32::from_ne_bytes(out[65 * 4..66 * 4].try_into().unwrap());
        assert_eq!(half, 0x8080_4000);
    }
}
