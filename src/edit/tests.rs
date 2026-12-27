use std::{fs, os::unix::fs::PermissionsExt as _, path::PathBuf};

use meridian_toolkit::{
    Cursor, Phase, Pixels,
    annotate::{Brush, CropRect, Size},
};

use super::{
    EditSession, EditTool,
    encode::{
        EditFileError, EncodeFormat, can_overwrite_in_place, encode_pixels, suggested_copy_name,
        write_copy, write_overwrite,
    },
};
use crate::zoom::{Shown, Zoom};

fn test_session(own: (u32, u32)) -> EditSession {
    EditSession::new(PathBuf::from("/tmp/sample.png"), own, false, false)
}

#[test]
fn room_and_image_coordinate_projection_round_trips_across_zoom_and_pan() {
    let session = test_session((1600, 1200));
    let room = (800.0, 600.0);
    let zoom = Zoom {
        scale: 0.75,
        x: 42.0,
        y: -18.5,
    };
    for img in [
        (0.0, 0.0),
        (800.0, 600.0),
        (1599.0, 1199.0),
        (123.5, 456.25),
    ] {
        let local = session.image_to_room(img, room, zoom);
        let back = session.room_to_image(local, room, zoom);
        assert!(
            (back.0 - img.0).abs() < 1e-3 && (back.1 - img.1).abs() < 1e-3,
            "expected {img:?}, got {back:?}"
        );
    }
}

#[test]
fn crop_drag_move_resize_undo_redo_and_dirty_state_work_in_image_space() {
    let mut session = test_session((200, 100));
    let room = (200.0, 100.0);
    let shown = Shown {
        own: (200.0, 100.0),
        room,
        screen: 1.0,
    };
    let mut zoom = shown.fitted();

    session.select_tool(EditTool::Crop);
    assert!(session.handle_pointer_phase(Phase::Down, (20.0, 10.0), room, &mut zoom, shown));
    assert!(session.handle_pointer_phase(Phase::Moved, (120.0, 70.0), room, &mut zoom, shown));
    assert!(session.handle_pointer_phase(Phase::Up, (120.0, 70.0), room, &mut zoom, shown));

    assert_eq!(
        session.doc.crop(),
        Some(CropRect::new(20.0, 10.0, 100.0, 60.0))
    );
    assert!(session.is_dirty());

    assert!(session.handle_hover(Some((120.0, 70.0)), room, zoom, shown));
    assert_eq!(session.cursor, Cursor::SouthEastResize);
    assert!(session.handle_hover(Some((60.0, 40.0)), room, zoom, shown));
    assert_eq!(session.cursor, Cursor::Move);

    // Move crop by (+10, +5).
    assert!(session.handle_pointer_phase(Phase::Down, (60.0, 40.0), room, &mut zoom, shown));
    assert!(session.handle_pointer_phase(Phase::Moved, (70.0, 45.0), room, &mut zoom, shown));
    assert!(session.handle_pointer_phase(Phase::Up, (70.0, 45.0), room, &mut zoom, shown));
    assert_eq!(
        session.doc.crop(),
        Some(CropRect::new(30.0, 15.0, 100.0, 60.0))
    );

    // Undo move, then undo initial crop -> clean again.
    assert!(session.doc.undo());
    assert_eq!(
        session.doc.crop(),
        Some(CropRect::new(20.0, 10.0, 100.0, 60.0))
    );
    assert!(session.doc.undo());
    assert_eq!(session.doc.crop(), None);
    assert!(!session.is_dirty());

    assert!(session.doc.redo());
    assert!(session.is_dirty());
}

#[test]
fn brush_strokes_steps_and_text_popover_commit_and_undo_cleanly() {
    let mut session = test_session((200, 120));
    let room = (200.0, 120.0);
    let shown = Shown {
        own: (200.0, 120.0),
        room,
        screen: 1.0,
    };
    let mut zoom = shown.fitted();

    session.select_tool(EditTool::Brush(Brush::Pen));
    session.color = 3;
    session.size = Size::Large;
    assert!(session.handle_pointer_phase(Phase::Down, (10.0, 20.0), room, &mut zoom, shown));
    assert!(session.handle_pointer_phase(Phase::Moved, (80.0, 20.0), room, &mut zoom, shown));
    assert!(session.handle_pointer_phase(Phase::Up, (80.0, 20.0), room, &mut zoom, shown));
    assert_eq!(session.doc.marks().len(), 1);

    session.select_tool(EditTool::Brush(Brush::Step));
    assert!(session.handle_pointer_phase(Phase::Down, (50.0, 50.0), room, &mut zoom, shown));
    assert!(session.handle_pointer_phase(Phase::Up, (50.0, 50.0), room, &mut zoom, shown));
    assert_eq!(session.doc.marks().len(), 2);

    session.select_tool(EditTool::Brush(Brush::Text));
    assert!(session.handle_pointer_phase(Phase::Down, (90.0, 60.0), room, &mut zoom, shown));
    assert!(session.handle_pointer_phase(Phase::Up, (90.0, 60.0), room, &mut zoom, shown));
    let writing = session.writing.as_mut().expect("text popover opened");
    writing.text = "Note".to_owned();
    assert!(session.commit_text());
    assert!(session.writing.is_none());
    assert_eq!(session.doc.marks().len(), 3);

    session.mark_saved();
    assert!(!session.is_dirty());
    assert!(session.doc.undo());
    assert!(session.is_dirty());
}

#[test]
fn can_overwrite_in_place_checks_format_writability_animation_and_svg() {
    let dir = tempfile::tempdir().expect("temp dir");
    let png = dir.path().join("photo.png");
    let jpg = dir.path().join("photo.jpg");
    let webp = dir.path().join("photo.webp");
    let readonly_png = dir.path().join("locked.png");

    fs::write(&png, b"stub").expect("write png");
    fs::write(&jpg, b"stub").expect("write jpg");
    fs::write(&webp, b"stub").expect("write webp");
    fs::write(&readonly_png, b"stub").expect("write locked");
    let mut perms = fs::metadata(&readonly_png).expect("meta").permissions();
    perms.set_readonly(true);
    fs::set_permissions(&readonly_png, perms).expect("set readonly");

    assert!(can_overwrite_in_place(&png, false, false));
    assert!(can_overwrite_in_place(&jpg, false, false));
    assert!(
        !can_overwrite_in_place(&png, true, false),
        "SVG never overwrites"
    );
    assert!(
        !can_overwrite_in_place(&png, false, true),
        "animated never overwrites"
    );
    assert!(
        !can_overwrite_in_place(&webp, false, false),
        "unsupported encoder"
    );
    assert!(
        !can_overwrite_in_place(&readonly_png, false, false),
        "read-only file"
    );
    assert!(!can_overwrite_in_place(
        &dir.path().join("missing.png"),
        false,
        false
    ));

    fs::set_permissions(&readonly_png, fs::Permissions::from_mode(0o644))
        .expect("restore writable");
}

#[test]
fn suggested_copy_name_and_atomic_encode_writers_handle_png_jpeg_and_errors() {
    assert_eq!(
        suggested_copy_name(std::path::Path::new("/a/pic.jpg"), false, false),
        "pic-edited.jpg"
    );
    assert_eq!(
        suggested_copy_name(std::path::Path::new("/a/anim.gif"), false, true),
        "anim-edited.png"
    );
    assert_eq!(
        suggested_copy_name(std::path::Path::new("/a/vector.svg"), true, false),
        "vector-edited.png"
    );

    let rgba = [
        200, 100, 50, 128, 10, 20, 30, 255, 255, 0, 0, 255, 0, 255, 0, 255,
    ];
    let pixels = Pixels::from_straight_rgba(2, 2, &rgba).expect("pixels");

    let png_bytes = encode_pixels(&pixels, EncodeFormat::Png).expect("png encode");
    assert_eq!(Pixels::from_png(&png_bytes).expect("decode png"), pixels);

    let jpg_bytes = encode_pixels(&pixels, EncodeFormat::Jpeg).expect("jpeg encode");
    assert!(jpg_bytes.starts_with(&[0xff, 0xd8]), "JPEG SOI marker");

    let dir = tempfile::tempdir().expect("temp dir");
    let copy_path = dir.path().join("copy.png");
    write_copy(&copy_path, &pixels).expect("write copy");
    let decoded_copy = Pixels::from_png(&fs::read(&copy_path).expect("read copy")).expect("png");
    assert_eq!(decoded_copy, pixels);

    let overwrite_path = dir.path().join("orig.png");
    fs::write(&overwrite_path, b"old").expect("seed original");
    write_overwrite(&overwrite_path, &pixels).expect("overwrite");
    let decoded_over =
        Pixels::from_png(&fs::read(&overwrite_path).expect("read over")).expect("png");
    assert_eq!(decoded_over, pixels);

    let bad_ext = dir.path().join("photo.webp");
    fs::write(&bad_ext, b"webp").expect("seed webp");
    assert!(matches!(
        write_overwrite(&bad_ext, &pixels),
        Err(EditFileError::UnsupportedFormat)
    ));

    let locked = dir.path().join("ro.png");
    fs::write(&locked, b"ro").expect("seed ro");
    let mut perms = fs::metadata(&locked).expect("meta").permissions();
    perms.set_readonly(true);
    fs::set_permissions(&locked, perms).expect("lock");
    assert!(matches!(
        write_overwrite(&locked, &pixels),
        Err(EditFileError::ReadOnly)
    ));
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).expect("unlock");
}

#[test]
fn checked_pixel_byte_len_rejects_dimension_overflow() {
    assert!(matches!(
        super::encode::checked_pixel_byte_len(u32::MAX, u32::MAX, 4),
        Err(EditFileError::Encode(_))
    ));
    assert_eq!(
        super::encode::checked_pixel_byte_len(10, 20, 3).unwrap(),
        600
    );
}

#[test]
fn single_pass_premultiplied_white_composite_matches_straight_blend() {
    let mut straight_rgba = Vec::with_capacity(256 * 4);
    for alpha in 0..=255_u8 {
        straight_rgba.extend_from_slice(&[200, 110, 45, alpha]);
    }
    let pixels = Pixels::from_straight_rgba(256, 1, &straight_rgba).expect("valid pixels");
    let fast = super::encode::premultiplied_argb_to_white_rgb(&pixels).expect("fast rgb");

    let straight = pixels.straight();
    let mut reference = Vec::with_capacity(256 * 3);
    for rgba in straight.as_chunks::<4>().0 {
        let [red, green, blue, alpha] = *rgba;
        let a = u16::from(alpha);
        let inv = 255 - a;
        let blend = |c: u8| ((u16::from(c) * a + 255 * inv + 127) / 255) as u8;
        reference.extend_from_slice(&[blend(red), blend(green), blend(blue)]);
    }

    assert_eq!(fast.len(), reference.len());
    for (idx, (&got, &expected)) in fast.iter().zip(reference.iter()).enumerate() {
        assert!(
            got.abs_diff(expected) <= 1,
            "channel mismatch at byte {idx}: got {got}, expected {expected}"
        );
    }
}
