use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use meridian_toolkit::{
    Pixels,
    annotate::{Brush, CropRect},
    testing::AppDriver,
};

use super::{Frame, Message, Picture};
use crate::edit::EditTool;

fn png(folder: &Path, name: &str, (width, height): (u32, u32), rgba: [u8; 4]) -> PathBuf {
    let path = folder.join(name);
    image::RgbaImage::from_pixel(width, height, image::Rgba(rgba))
        .save(&path)
        .expect("save png");
    path
}

fn opened(path: &Path) -> AppDriver<Frame> {
    let mut frame = AppDriver::new(|sender| Frame::new(sender, None));
    frame.send(Message::Open(path.to_owned()));
    frame.run_until("the picture read", |frame| {
        frame.with(|frame| {
            frame.listing.is_none()
                && frame
                    .current()
                    .is_some_and(|path| frame.pictures.contains_key(path))
        })
    });
    frame
}

pub(super) fn wait_edit_loaded(frame: &mut AppDriver<Frame>) {
    frame.run_until("edit source pixels loaded", |driver| {
        driver.with(|app| {
            app.edit
                .as_ref()
                .is_some_and(|edit| edit.loading.is_none() && edit.source_pixels.is_some())
        })
    });
}

#[test]
fn viewer_chrome_scopes_edit_button_to_readable_pictures_and_enters_quick_edit() {
    let empty_frame = AppDriver::new(|sender| Frame::new(sender, None));
    assert!(!empty_frame.shows("Edit"));

    let dir = tempfile::tempdir().expect("temp dir");
    let broken = dir.path().join("broken.png");
    fs::write(&broken, b"not a png").expect("write broken");
    let unreadable = opened(&broken);
    assert!(!unreadable.shows("Edit"));

    let path = png(dir.path(), "pic.png", (120, 80), [40, 120, 200, 255]);
    let mut frame = opened(&path);
    assert!(frame.shows("Edit"));
    assert!(
        !frame.shows("Save a Copy"),
        "edit pill hidden in viewer mode"
    );

    frame.shortcut("e");
    wait_edit_loaded(&mut frame);
    assert!(frame.with(|app| app.edit.is_some()));
    for expected in [
        "Cancel",
        "Copy",
        "Save a Copy",
        "Save",
        "Done",
        "Crop",
        "Pen",
        "Highlighter",
        "Arrow",
        "Box",
        "Text",
        "Redact",
        "Numbered Step",
        "Undo",
        "Redo",
    ] {
        assert!(
            frame.shows(expected),
            "missing {expected} in {:?}",
            frame.texts()
        );
    }

    // Clean Cancel exits immediately back to viewer chrome.
    frame.press("Cancel");
    assert!(frame.with(|app| app.edit.is_none()));
    assert!(frame.shows("Edit"));
    assert!(!frame.shows("Save a Copy"));

    // Toolbar Edit button also enters Quick Edit cleanly.
    frame.press("Edit");
    wait_edit_loaded(&mut frame);
    assert!(frame.with(|app| app.edit.is_some()));
    frame.press("Done");
    assert!(frame.with(|app| app.edit.is_none()));
}

fn to_surface(frame: &AppDriver<Frame>, img: (f32, f32)) -> (f32, f32) {
    frame.with(|app| {
        let place = app.place.expect("picture room placed");
        let local = app.edit.as_ref().expect("edit session").image_to_room(
            img,
            (place.width, place.height),
            app.zoom,
        );
        (place.x + local.0, place.y + local.1)
    })
}

#[test]
fn quick_edit_draw_crop_text_step_and_copy_rasterizes_png_to_clipboard() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = png(dir.path(), "canvas.png", (160, 100), [255, 255, 255, 255]);
    let mut frame = opened(&path);
    frame.shortcut("e");
    wait_edit_loaded(&mut frame);

    // Draw red Pen stroke across image y=30 from x=25 to x=75.
    let p0 = to_surface(&frame, (25.0, 30.0));
    let p1 = to_surface(&frame, (75.0, 30.0));
    let now = Instant::now();
    frame.touch_down(1, p0.0, p0.1, now);
    frame.touch_move(1, p1.0, p1.1, now);
    frame.touch_up(1, now);
    assert_eq!(
        frame.with(|app| app.edit.as_ref().expect("e").doc.marks().len()),
        1
    );

    // Place numbered step via shortcut N.
    frame.shortcut("n");
    assert_eq!(
        frame.with(|app| app.edit.as_ref().expect("e").tool),
        Some(EditTool::Brush(Brush::Step))
    );
    let step_pt = to_surface(&frame, (50.0, 65.0));
    frame.touch_down(2, step_pt.0, step_pt.1, now);
    frame.touch_up(2, now);
    assert_eq!(
        frame.with(|app| app.edit.as_ref().expect("e").doc.marks().len()),
        2
    );

    // Open text popover via T and commit label.
    frame.shortcut("t");
    let text_pt = to_surface(&frame, (25.0, 72.0));
    frame.touch_down(3, text_pt.0, text_pt.1, now);
    frame.touch_up(3, now);
    assert!(frame.with(|app| app.edit.as_ref().expect("e").writing.is_some()));
    frame.send(Message::EditTextChanged("Hi".to_owned()));
    frame.send(Message::EditTextCommit);
    assert_eq!(
        frame.with(|app| app.edit.as_ref().expect("e").doc.marks().len()),
        3
    );

    // Apply crop (20, 20, 80, 70) via Crop tool drag.
    frame.shortcut("c");
    let c0 = to_surface(&frame, (20.0, 20.0));
    let c1 = to_surface(&frame, (100.0, 90.0));
    frame.touch_down(4, c0.0, c0.1, now);
    frame.touch_move(4, c1.0, c1.1, now);
    frame.touch_up(4, now);
    assert_eq!(
        frame.with(|app| app.edit.as_ref().expect("e").doc.crop()),
        Some(CropRect::new(20.0, 20.0, 80.0, 70.0))
    );

    // Copy edited PNG to clipboard and verify pixels + dimensions.
    frame.press("Copy");
    frame.run_until("edited png copied", |driver| {
        driver.clipboard_image().is_some()
    });
    let copied = frame.clipboard_image().expect("clipboard image");
    assert_eq!(copied.mime, "image/png");
    let decoded = Pixels::from_png(&copied.bytes).expect("valid PNG on clipboard");
    assert_eq!((decoded.width, decoded.height), (80, 70));
    let straight = decoded.straight();
    // Image point (50, 30) maps to cropped (30, 10) on the red stroke.
    let idx = (10 * 80 + 30) * 4;
    assert_eq!(
        [straight[idx], straight[idx + 1], straight[idx + 2]],
        [0xe6, 0x2d, 0x42]
    );
}

#[test]
fn quick_edit_save_copy_and_explicit_save_enforce_writability() {
    let dir = tempfile::tempdir().expect("temp dir");
    let orig = png(dir.path(), "photo.png", (100, 80), [30, 60, 90, 255]);
    let orig_bytes_before = fs::read(&orig).expect("read orig");

    let mut frame = opened(&orig);
    frame.shortcut("e");
    wait_edit_loaded(&mut frame);
    assert!(frame.shows("Save"));

    // Crop to 50x40.
    frame.shortcut("c");
    let now = Instant::now();
    let (a, b) = (
        to_surface(&frame, (10.0, 10.0)),
        to_surface(&frame, (60.0, 50.0)),
    );
    frame.touch_down(1, a.0, a.1, now);
    frame.touch_move(1, b.0, b.1, now);
    frame.touch_up(1, now);

    // Save a Copy writes a new file without mutating the original.
    let copy_path = dir.path().join("photo-edited.png");
    frame.send(Message::EditSaveCopyChosen(Ok(Some(copy_path.clone()))));
    frame.run_until("copy saved", |_| copy_path.exists());
    assert_eq!(fs::read(&orig).expect("orig untouched"), orig_bytes_before);
    let copy_pixels = Pixels::from_png(&fs::read(&copy_path).expect("read copy")).expect("png");
    assert_eq!((copy_pixels.width, copy_pixels.height), (50, 40));
    assert!(frame.with(|app| app.folder.contains(&copy_path)));
    assert!(
        frame.with(|app| !app.edit.as_ref().expect("edit").is_dirty()),
        "Save a Copy clears dirty for current revision"
    );

    // Explicit Save overwrites the writable static PNG and reloads dimensions.
    frame.press("Save");
    frame.run_until("overwrite saved and reloaded", |driver| {
        driver.with(|app| {
            matches!(
                app.pictures.get(&orig),
                Some(Picture::Read { own: (50, 40), .. })
            )
        })
    });
    let saved_pixels = Pixels::from_png(&fs::read(&orig).expect("read saved")).expect("png");
    assert_eq!((saved_pixels.width, saved_pixels.height), (50, 40));

    // Read-only static PNG hides explicit Save.
    let ro = png(dir.path(), "locked.png", (60, 40), [10, 20, 30, 255]);
    let mut perms = fs::metadata(&ro).expect("meta").permissions();
    perms.set_readonly(true);
    fs::set_permissions(&ro, perms).expect("readonly");

    let mut ro_frame = opened(&ro);
    ro_frame.shortcut("e");
    wait_edit_loaded(&mut ro_frame);
    assert!(
        !ro_frame.shows("Save"),
        "read-only PNG must not show explicit Save"
    );
    assert!(ro_frame.shows("Save a Copy"));

    fs::set_permissions(&ro, fs::Permissions::from_mode(0o644)).expect("unlock");
}

#[test]
fn quick_edit_rasterizes_animated_gif_and_svg_to_png_without_mutating_originals() {
    use image::{Delay, Frame as Moving, Rgba, RgbaImage, codecs::gif::GifEncoder};

    let dir = tempfile::tempdir().expect("temp dir");
    let gif_path = dir.path().join("moving.gif");
    let mut encoder = GifEncoder::new(fs::File::create(&gif_path).expect("gif file"));
    let mk = |color| {
        Moving::from_parts(
            RgbaImage::from_pixel(32, 24, Rgba(color)),
            0,
            0,
            Delay::from_numer_denom_ms(30, 1),
        )
    };
    encoder
        .encode_frames([mk([255, 0, 0, 255]), mk([0, 255, 0, 255])])
        .expect("encode gif");
    drop(encoder);
    let gif_before = fs::read(&gif_path).expect("read gif");

    let mut gif_frame = opened(&gif_path);
    gif_frame.shortcut("e");
    wait_edit_loaded(&mut gif_frame);
    assert!(
        gif_frame.with(|app| app.ticking.is_none()),
        "animation pauses in edit"
    );
    assert!(
        !gif_frame.shows("Save"),
        "animated GIF must not expose overwrite Save"
    );
    assert!(gif_frame.shows("Save a Copy"));

    let gif_copy = dir.path().join("moving-edited.png");
    gif_frame.send(Message::EditSaveCopyChosen(Ok(Some(gif_copy.clone()))));
    gif_frame.run_until("gif frame rasterized to png", |_| gif_copy.exists());
    let raster = Pixels::from_png(&fs::read(&gif_copy).expect("read png")).expect("valid png");
    assert_eq!((raster.width, raster.height), (32, 24));
    assert_eq!(fs::read(&gif_path).expect("gif unchanged"), gif_before);

    // SVG rasterizes to PNG via Copy / Save a Copy and never exposes overwrite Save.
    let svg_path = dir.path().join("shape.svg");
    let svg_body = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="48"><rect width="64" height="48" fill="#3584e4"/></svg>"##;
    fs::write(&svg_path, svg_body).expect("write svg");

    let mut svg_frame = opened(&svg_path);
    svg_frame.shortcut("e");
    wait_edit_loaded(&mut svg_frame);
    assert!(
        !svg_frame.shows("Save"),
        "SVG must not expose overwrite Save"
    );
    svg_frame.press("Copy");
    svg_frame.run_until("svg copied as png", |driver| {
        driver.clipboard_image().is_some()
    });
    let copied = svg_frame.clipboard_image().expect("svg png");
    let svg_pixels = Pixels::from_png(&copied.bytes).expect("valid png from svg");
    assert_eq!((svg_pixels.width, svg_pixels.height), (64, 48));
    assert_eq!(
        fs::read_to_string(&svg_path).expect("svg untouched"),
        svg_body
    );
}

#[test]
fn quick_edit_cancel_done_and_window_close_prompt_only_when_dirty() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = png(dir.path(), "dirty.png", (100, 80), [240, 240, 240, 255]);
    let mut frame = opened(&path);
    frame.shortcut("e");
    wait_edit_loaded(&mut frame);

    // Make the edit session dirty by placing a step badge.
    let point = to_surface(&frame, (50.0, 40.0));
    frame.shortcut("n");
    let now = Instant::now();
    frame.touch_down(1, point.0, point.1, now);
    frame.touch_up(1, now);
    assert!(frame.with(|app| app.edit.as_ref().expect("edit").is_dirty()));

    // Cancel opens unsaved-changes confirmation; Keep Editing stays in Quick Edit.
    frame.press("Cancel");
    assert!(frame.shows("Unsaved Edits"));
    assert!(frame.shows("Keep Editing"));
    assert!(frame.shows("Discard"));
    frame.press("Keep Editing");
    assert!(!frame.shows("Unsaved Edits"));
    assert!(frame.with(|app| app.edit.is_some()));

    // Done while dirty also confirms (never silently overwrites).
    frame.press("Done");
    assert!(frame.shows("Unsaved Edits"));
    frame.press("Keep Editing");

    // Undoing returns to clean state so Done exits without a dialog.
    frame.shortcut("<Control>z");
    assert!(frame.with(|app| !app.edit.as_ref().expect("edit").is_dirty()));
    frame.press("Done");
    assert!(frame.with(|app| app.edit.is_none()));

    // Window close while dirty prompts and closes on Discard.
    frame.shortcut("e");
    wait_edit_loaded(&mut frame);
    frame.shortcut("n");
    let point = to_surface(&frame, (50.0, 40.0));
    frame.touch_down(2, point.0, point.1, now);
    frame.touch_up(2, now);
    frame.send(Message::EditRequestClose);
    assert!(frame.shows("Unsaved Edits"));
    assert!(!frame.closed());
    frame.press("Discard");
    assert!(
        frame.closed(),
        "discarding from close confirmation closes window"
    );
}

#[test]
fn unsaved_edits_dialog_stacks_full_width_buttons_without_truncation() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = png(dir.path(), "dirty.png", (100, 80), [240, 240, 240, 255]);
    let mut frame = opened(&path);
    frame.shortcut("e");
    wait_edit_loaded(&mut frame);

    let point = to_surface(&frame, (50.0, 40.0));
    frame.shortcut("n");
    let now = Instant::now();
    frame.touch_down(1, point.0, point.1, now);
    frame.touch_up(1, now);
    frame.press("Cancel");
    assert!(frame.shows("Unsaved Edits"));

    for (width, height, min_button_width) in [(800.0, 600.0, 320.0), (360.0, 640.0, 260.0)] {
        frame.resize(width, height);
        let save_copy = frame
            .drawn_background_of_key("unsaved-save-copy")
            .expect("Save a Copy dialog button drawn")
            .rect;
        let discard = frame
            .drawn_background_of_key("unsaved-discard")
            .expect("Discard dialog button drawn")
            .rect;
        let keep_editing = frame
            .drawn_background_of_key(("answer", 0_usize))
            .expect("Keep Editing dialog button drawn")
            .rect;

        for (label, rect) in [
            ("Save a Copy", save_copy),
            ("Discard", discard),
            ("Keep Editing", keep_editing),
        ] {
            assert!(
                rect.width >= min_button_width,
                "{label} button too narrow at {width}x{height}: {} < {min_button_width}",
                rect.width
            );
        }
        assert!(
            (save_copy.width - keep_editing.width).abs() < 1.0
                && (discard.width - keep_editing.width).abs() < 1.0,
            "dialog action buttons must share full width at {width}x{height}: \
             save={}, discard={}, keep={}",
            save_copy.width,
            discard.width,
            keep_editing.width
        );
        assert!(
            save_copy.y + save_copy.height <= discard.y + 0.5
                && discard.y + discard.height <= keep_editing.y + 0.5,
            "dialog action buttons must stack vertically at {width}x{height}: \
             save={save_copy:?}, discard={discard:?}, keep={keep_editing:?}"
        );
    }

    frame.shortcut("Escape");
    assert!(!frame.shows("Unsaved Edits"));
    assert!(frame.with(|app| app.edit.is_some()));
}

#[test]
fn entering_quick_edit_captures_first_pen_stroke_immediately() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = png(dir.path(), "sketch.png", (160, 100), [255, 255, 255, 255]);
    let mut frame = opened(&path);

    // Enter via the Edit toolbar button; Pen is active by default and captures
    // the very first pointer drag immediately without clicking Pen again.
    frame.press("Edit");
    assert_eq!(
        frame.with(|app| app.edit.as_ref().and_then(|edit| edit.tool)),
        Some(EditTool::Brush(Brush::Pen))
    );
    let p0 = to_surface(&frame, (30.0, 40.0));
    let p1 = to_surface(&frame, (110.0, 40.0));
    frame.drag_pointer(p0, p1);
    assert_eq!(
        frame.with(|app| app.edit.as_ref().expect("edit").doc.marks().len()),
        1,
        "first pointer drag in Quick Edit must commit a Pen stroke"
    );

    wait_edit_loaded(&mut frame);
    frame.press("Copy");
    frame.run_until("pen stroke copied", |driver| {
        driver.clipboard_image().is_some()
    });
    let copied = frame.clipboard_image().expect("clipboard image");
    let decoded = Pixels::from_png(&copied.bytes).expect("valid PNG");
    let straight = decoded.straight();
    let idx = (40 * 160 + 70) * 4;
    assert_eq!(
        [straight[idx], straight[idx + 1], straight[idx + 2]],
        [0xe6, 0x2d, 0x42],
        "first Pen stroke must rasterize onto the image"
    );

    // Discard and re-enter via shortcut E to confirm immediate touch stroke capture too.
    frame.press("Cancel");
    frame.press("Discard");
    assert!(frame.with(|app| app.edit.is_none()));

    frame.shortcut("e");
    assert_eq!(
        frame.with(|app| app.edit.as_ref().and_then(|edit| edit.tool)),
        Some(EditTool::Brush(Brush::Pen))
    );
    let t0 = to_surface(&frame, (25.0, 60.0));
    let t1 = to_surface(&frame, (95.0, 60.0));
    let now = Instant::now();
    frame.touch_down(7, t0.0, t0.1, now);
    frame.touch_move(7, t1.0, t1.1, now);
    frame.touch_up(7, now);
    assert_eq!(
        frame.with(|app| app.edit.as_ref().expect("edit").doc.marks().len()),
        1,
        "first touch drag after shortcut E must commit a Pen stroke"
    );
}

#[test]
fn quick_edit_overwrite_save_keeps_edits_added_while_in_flight() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = png(dir.path(), "race.png", (160, 100), [255, 255, 255, 255]);
    let mut frame = opened(&path);
    frame.shortcut("e");
    wait_edit_loaded(&mut frame);

    let (a0, a1) = (
        to_surface(&frame, (20.0, 25.0)),
        to_surface(&frame, (100.0, 25.0)),
    );
    frame.drag_pointer(a0, a1);
    let (rev1, saved_r1, src_ptr_before) = frame.with(|app| {
        let edit = app.edit.as_ref().expect("edit");
        let source = edit.source_pixels.as_ref().expect("source");
        let baked = Arc::new(edit.doc.rasterize(source).expect("rasterize r1"));
        (edit.doc.revision(), baked, Arc::as_ptr(source))
    });

    // Mid-drag completion for revision 1 must not wipe an in-progress second stroke.
    let (b0, b1) = (
        to_surface(&frame, (20.0, 70.0)),
        to_surface(&frame, (100.0, 70.0)),
    );
    let now = Instant::now();
    frame.touch_down(1, b0.0, b0.1, now);
    frame.touch_move(1, b1.0, b1.1, now);
    frame.send(Message::EditSavedOverwrite(
        path.clone(),
        rev1,
        Ok(Arc::clone(&saved_r1)),
    ));
    frame.touch_up(1, now);

    let rev2 = frame.with(|app| app.edit.as_ref().expect("edit").doc.revision());
    assert_ne!(rev2, rev1);
    assert_eq!(
        frame.with(|app| app.edit.as_ref().expect("edit").doc.marks().len()),
        2,
        "stroke dragged across overwrite completion must survive"
    );

    // Committed-revision mismatch completion for revision 1 must also leave revision 2 intact.
    frame.send(Message::EditSavedOverwrite(
        path.clone(),
        rev1,
        Ok(saved_r1),
    ));
    assert_eq!(
        frame.with(|app| app.edit.as_ref().expect("edit").doc.revision()),
        rev2,
        "stale overwrite completion must not clear concurrent edits"
    );
    assert_eq!(
        frame.with(|app| app.edit.as_ref().expect("edit").doc.marks().len()),
        2,
        "stroke added while saving must survive stale overwrite completion"
    );
    assert!(
        frame.with(|app| app.edit.as_ref().expect("edit").is_dirty()),
        "session must remain dirty when newer edits arrived while saving"
    );
    assert_eq!(
        frame.with(|app| {
            Arc::as_ptr(
                app.edit
                    .as_ref()
                    .expect("edit")
                    .source_pixels
                    .as_ref()
                    .expect("source"),
            )
        }),
        src_ptr_before,
        "source pixels must stay unchanged when overwrite completion is stale"
    );

    // Saving again persists both strokes and marks the session clean.
    frame.send(Message::EditSave);
    frame.run_until("second overwrite completed", |driver| {
        driver.with(|app| {
            app.edit
                .as_ref()
                .is_some_and(|edit| edit.exporting.is_none())
        })
    });
    assert!(frame.with(|app| !app.edit.as_ref().expect("edit").is_dirty()));
    let saved = Pixels::from_png(&fs::read(&path).expect("read saved")).expect("valid png");
    let straight = saved.straight();
    for (x, y) in [(60usize, 25usize), (60usize, 70usize)] {
        let idx = (y * 160 + x) * 4;
        assert_eq!(
            [straight[idx], straight[idx + 1], straight[idx + 2]],
            [0xe6, 0x2d, 0x42],
            "expected saved stroke pixel at ({x}, {y})"
        );
    }
}

#[test]
fn quick_edit_guards_concurrent_exports_while_export_is_in_flight() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = png(dir.path(), "overlap.png", (80, 60), [255, 255, 255, 255]);
    let mut driver = opened(&path);
    driver.shortcut("e");
    wait_edit_loaded(&mut driver);

    // Build a standalone Frame with an active export task to test all four export entry points.
    let mut app = Frame::new(driver.sender(), None);
    let mut session = crate::edit::EditSession::new(path.clone(), (80, 60), false, false);
    session.can_overwrite = true;
    session.source_pixels = driver.with(|d| d.edit.as_ref().and_then(|e| e.source_pixels.clone()));
    session.exporting = Some(app.sender.spawn(async move {
        std::future::pending::<()>().await;
        Message::EditCancel
    }));
    app.edit = Some(session);

    assert!(
        !app.edit_copy(),
        "edit_copy must return false while an export is in flight"
    );
    assert!(
        !app.edit_save_copy_choose(None),
        "edit_save_copy_choose must return false while an export is in flight"
    );
    assert!(
        !app.edit_save_copy_to(dir.path().join("copy.png")),
        "edit_save_copy_to must return false while an export is in flight"
    );
    assert!(
        !app.edit_save_overwrite(),
        "edit_save_overwrite must return false while an export is in flight"
    );
    assert!(
        app.edit.as_ref().expect("edit").exporting.is_some(),
        "active export task must remain intact"
    );
}

#[test]
fn quick_edit_pill_fits_narrow_window_width() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = png(dir.path(), "narrow.png", (160, 100), [80, 120, 160, 255]);
    let mut frame = opened(&path);
    frame.shortcut("e");
    wait_edit_loaded(&mut frame);
    frame.shortcut("c");

    frame.resize(1100.0, 700.0);
    let wide_crop = frame
        .drawn_background_of_key("edit-crop")
        .expect("crop button drawn")
        .rect;
    let wide_pill = frame
        .drawn_backgrounds()
        .into_iter()
        .find(|bg| {
            bg.rect.y > 500.0
                && bg.rect.height > wide_crop.height
                && bg.rect.height < 80.0
                && bg.radii[0] > 0.0
        })
        .expect("wide quick-edit pill drawn")
        .rect;
    assert!(
        wide_pill.width > 500.0,
        "wide quick-edit pill collapsed instead of sizing to its tools: {wide_pill:?}"
    );

    frame.resize(420.0, 640.0);
    let crop = frame
        .drawn_background_of_key("edit-crop")
        .expect("crop button drawn")
        .rect;
    let pill = frame
        .drawn_backgrounds()
        .into_iter()
        .find(|bg| {
            bg.rect.y > 500.0
                && bg.rect.height > crop.height
                && bg.rect.height < 80.0
                && bg.radii[0] > 0.0
        })
        .expect("quick-edit pill drawn")
        .rect;
    assert!(
        pill.x >= 0.0 && pill.x + pill.width <= 420.0 + 0.5,
        "quick-edit pill overflows 420 px viewport: {pill:?}"
    );
    assert!(
        pill.width > 350.0,
        "narrow quick-edit pill collapsed instead of filling available width: {pill:?}"
    );
    assert!(
        crop.x >= pill.x - 0.5,
        "first pill tool overflows left edge at 420 px: crop={crop:?}, pill={pill:?}"
    );
}

#[test]
fn quick_edit_disables_export_actions_while_exporting() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("noisy.png");
    let img = image::RgbaImage::from_fn(512, 512, |x, y| {
        image::Rgba([
            ((x * 37 + y * 17) % 256) as u8,
            ((x * 13 + y * 53) % 256) as u8,
            ((x * 29 + y * 7) % 256) as u8,
            255,
        ])
    });
    img.save(&path).expect("save png");

    let mut frame = opened(&path);
    frame.shortcut("e");
    wait_edit_loaded(&mut frame);

    frame.send(Message::EditCopy);
    assert!(
        frame.with(|app| app.edit.as_ref().is_some_and(|e| e.exporting.is_some())),
        "export task must be in flight immediately after EditCopy"
    );
    for label in ["Copy", "Save a Copy", "Save"] {
        assert!(frame.shows(label), "{label} button should stay visible");
        let pressed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            frame.press(label);
        }));
        assert!(
            pressed.is_err(),
            "{label} button must be disabled while an export is in flight"
        );
    }
    frame.run_until("export completes", |driver| {
        driver.with(|app| app.edit.as_ref().is_some_and(|e| e.exporting.is_none()))
    });
}
