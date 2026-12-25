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
