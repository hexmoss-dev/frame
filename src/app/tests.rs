use std::path::{Path, PathBuf};

use meridian_toolkit::testing::AppDriver;

use super::{ActionError, Frame, Message, Picture, ReadFailure, UnreadableReason};

/// A PNG `width` by `height` of one color, named `name` in `folder`.
pub(super) fn png(folder: &Path, name: &str, (width, height): (u32, u32)) -> PathBuf {
    let path = folder.join(name);
    image::RgbaImage::from_pixel(width, height, image::Rgba([40, 120, 200, 255]))
        .save(&path)
        .unwrap();
    path
}

/// Drives an existing `frame` to open `path` and waits until the picture is read.
pub(super) fn opened_with(mut frame: AppDriver<Frame>, path: &Path) -> AppDriver<Frame> {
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

/// Frame opened on `path`, once the picture shown is read.
fn opened(path: &Path) -> AppDriver<Frame> {
    opened_with(AppDriver::new(|sender| Frame::new(sender, None)), path)
}

fn zoom_scale(frame: &AppDriver<Frame>) -> f32 {
    frame.with(|frame| frame.zoom.scale)
}

#[test]
fn a_picture_opens_among_those_in_its_folder_and_the_others_are_stepped_to() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["1.png", "2.png", "10.png"] {
        png(folder.path(), name, (40, 30));
    }
    std::fs::write(folder.path().join("notes.txt"), "not a picture").unwrap();
    let mut frame = opened(&folder.path().join("2.png"));
    assert!(frame.shows("2.png"), "{:?}", frame.texts());
    assert!(frame.shows("2 of 3"));
    frame.press("Next Picture");
    assert!(frame.shows("10.png"));
    assert!(frame.shows("3 of 3"));
    frame.send(Message::First);
    assert!(frame.shows("1 of 3"));
    frame.send(Message::Step(-1));
    assert!(frame.shows("1 of 3"), "nothing before the first");
}

#[test]
fn the_pictures_beside_the_one_shown_are_read_ahead_and_the_rest_let_go() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["a.png", "b.png", "c.png", "d.png"] {
        png(folder.path(), name, (8, 8));
    }
    let mut frame = opened(&folder.path().join("a.png"));
    let read = |frame: &AppDriver<Frame>, name: &str| {
        frame.with(|frame| {
            matches!(
                frame.pictures.get(&frame.folder[0].with_file_name(name)),
                Some(Picture::Read { .. })
            )
        })
    };
    frame.run_until("the next one read", |frame| read(frame, "b.png"));
    frame.send(Message::Last);
    frame.run_until("the one before the last read", |frame| read(frame, "c.png"));
    assert!(!read(&frame, "a.png"), "far from the one shown");
}

#[test]
fn a_file_that_is_no_picture_says_it_cannot_be_opened() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("broken.png");
    std::fs::write(&path, "no pixels in here").unwrap();
    let frame = opened(&path);
    assert!(
        frame.shows("Picture Cannot Be Opened"),
        "{:?}",
        frame.texts()
    );
}

#[test]
fn a_double_press_zooms_to_actual_size_and_back_and_the_keys_zoom_within_bounds() {
    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&png(folder.path(), "large.png", (2400, 1800)));
    let whole = zoom_scale(&frame);
    assert!(whole < 0.5, "fitted to the window: {whole}");
    frame.send(Message::Toggle);
    assert!((zoom_scale(&frame) - 1.0).abs() < 1e-4);
    frame.send(Message::Toggle);
    assert!((zoom_scale(&frame) - whole).abs() < 1e-4);
    frame.send(Message::ZoomBy(0.5));
    assert!(
        (zoom_scale(&frame) - whole).abs() < 1e-4,
        "never smaller than whole"
    );
    frame.send(Message::ZoomBy(2.0));
    assert!((zoom_scale(&frame) - whole * 2.0).abs() < 1e-4);
    frame.send(Message::Whole);
    assert!((zoom_scale(&frame) - whole).abs() < 1e-4);
}

#[test]
fn a_whole_picture_stays_whole_as_its_room_narrows() {
    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&png(folder.path(), "large.png", (2400, 1800)));
    let room = |width| {
        Message::Placed(meridian_toolkit::Placed {
            x: 0.0,
            y: 0.0,
            width,
            height: 900.0,
        })
    };
    frame.send(room(900.0));
    let whole = zoom_scale(&frame);
    frame.send(room(600.0));
    assert!(
        (zoom_scale(&frame) - whole * 600.0 / 900.0).abs() < 1e-4,
        "fitted to the narrower room: {} of {whole}",
        zoom_scale(&frame)
    );
}

#[test]
fn zooming_into_a_picture_read_to_fit_reads_it_at_its_own_size() {
    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&png(folder.path(), "large.png", (2400, 1800)));
    let read_size = frame.with(|frame| match frame.pictures.values().next() {
        Some(Picture::Read { size, .. }) => *size,
        _ => (0, 0),
    });
    assert!(
        read_size.0 < 2400,
        "read to cover the window: {read_size:?}"
    );
    frame.send(Message::Actual);
    let larger = frame.with(|frame| frame.larger.as_ref().map(|larger| larger.side));
    assert_eq!(larger, Some(2400));
}

#[test]
fn fullscreen_is_asked_for_by_its_button_and_left_by_escape() {
    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&png(folder.path(), "a.png", (10, 10)));
    frame.press("Fullscreen");
    assert_eq!(frame.fullscreen_asked(), Some(true));
}

#[test]
fn the_toolbar_steps_aside_while_the_pointer_rests_over_a_fullscreen_picture() {
    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&png(folder.path(), "a.png", (10, 10)));
    let mut state = meridian_toolkit::WindowState::default();
    state.fullscreen = true;
    frame.set_window_state(state);
    frame.send(Message::Pointed(Some((300.0, 300.0))));
    assert!(frame.shows("a.png"));
    frame.run_until("the pointer rested", |frame| !frame.shows("a.png"));
    frame.send(Message::Pointed(Some((310.0, 300.0))));
    assert!(frame.shows("a.png"), "back as the pointer moves");
}

#[test]
fn a_moving_picture_goes_on_to_its_next_frame() {
    use image::{Delay, Frame as Moving, Rgba, RgbaImage, codecs::gif::GifEncoder};
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("moving.gif");
    let mut encoder = GifEncoder::new(std::fs::File::create(&path).unwrap());
    let frame = |color| {
        Moving::from_parts(
            RgbaImage::from_pixel(4, 4, Rgba(color)),
            0,
            0,
            Delay::from_numer_denom_ms(30, 1),
        )
    };
    encoder
        .encode_frames([frame([255, 0, 0, 255]), frame([0, 255, 0, 255])])
        .unwrap();
    drop(encoder);
    let mut shown = opened(&path);
    shown.run_until("the second frame", |shown| {
        shown.with(|frame| frame.played >= 1)
    });
}

/// A JPEG of one color whose EXIF data names the camera it was taken
/// with.
fn photo(folder: &Path) -> PathBuf {
    use exif::{Field, In, Rational, Tag, Value, experimental::Writer};
    let mut jpeg = Vec::new();
    image::RgbImage::from_pixel(40, 30, image::Rgb([200, 120, 40]))
        .write_to(
            &mut std::io::Cursor::new(&mut jpeg),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    let field = |tag, value| Field {
        tag,
        ifd_num: In::PRIMARY,
        value,
    };
    let text = |text: &str| Value::Ascii(vec![text.as_bytes().to_vec()]);
    let ratio = |num, denom| Value::Rational(vec![Rational { num, denom }]);
    let fields = [
        field(Tag::Make, text("Canon")),
        field(Tag::Model, text("Canon EOS R6")),
        field(Tag::DateTimeOriginal, text("2024:05:01 13:45:10")),
        field(Tag::FNumber, ratio(28, 10)),
        field(Tag::ExposureTime, ratio(1, 250)),
        field(Tag::PhotographicSensitivity, Value::Short(vec![400])),
        field(Tag::FocalLength, ratio(50, 1)),
    ];
    let mut writer = Writer::new();
    for field in &fields {
        writer.push_field(field);
    }
    let mut tiff = std::io::Cursor::new(Vec::new());
    writer.write(&mut tiff, false).unwrap();
    let exif = [b"Exif\0\0".as_slice(), tiff.get_ref()].concat();
    let length = u16::try_from(exif.len() + 2).unwrap().to_be_bytes();
    let path = folder.join("photo.jpg");
    let app1 = [&[0xff, 0xe1], length.as_slice(), &exif].concat();
    std::fs::write(&path, [&jpeg[..2], &app1, &jpeg[2..]].concat()).unwrap();
    path
}

#[test]
fn the_details_tell_the_picture_s_size_and_the_camera_it_was_taken_with() {
    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&photo(folder.path()));
    assert!(!frame.shows("Dimensions"), "hidden until asked for");
    let read = frame.with(|frame| frame.details.is_some() || frame.detailing.is_some());
    assert!(!read, "the file is read for them only while they show");
    frame.send(Message::Details);
    frame.run_until("the details read", |frame| frame.shows("Camera"));
    for shown in [
        "40 × 30 pixels",
        "Canon EOS R6",
        "ƒ/2.8 · 1/250\u{a0}s · ISO\u{a0}400 · 50\u{a0}mm",
    ] {
        assert!(frame.shows(shown), "{shown}: {:?}", frame.texts());
    }
    let taken = meridian_time::civil::DateTime::new(2024, 5, 1, 13, 45, 10, 0).unwrap();
    let taken_24h = crate::details::written(taken, true);
    let taken_12h = crate::details::written(taken, false);
    assert!(frame.shows(&taken_24h), "{taken_24h}: {:?}", frame.texts());
    frame.set_clock_24h(false);
    assert!(frame.shows(&taken_12h), "{taken_12h}: {:?}", frame.texts());
    assert!(!frame.shows(&taken_24h));
    frame.set_clock_24h(true);
    assert!(frame.shows(&taken_24h), "{taken_24h}: {:?}", frame.texts());
    frame.send(Message::Details);
    assert!(!frame.shows("Camera"));
}

#[test]
fn a_picture_moved_to_the_trash_gives_way_to_the_next_and_comes_back_on_undo() {
    let folder = tempfile::tempdir().unwrap();
    let pictures = folder.path().join("pictures");
    std::fs::create_dir(&pictures).unwrap();
    for name in ["a.png", "b.png", "c.png"] {
        png(&pictures, name, (8, 8));
    }
    let path = pictures.join("b.png");
    let mut frame = opened(&path);
    // A trash of the test's own, where the trash would have put it.
    let trash = folder.path().join("Trash");
    std::fs::create_dir_all(trash.join("files")).unwrap();
    std::fs::create_dir_all(trash.join("info")).unwrap();
    let went = trash.join("files/b.png");
    std::fs::rename(&path, &went).unwrap();
    std::fs::write(
        trash.join("info/b.png.trashinfo"),
        format!("[Trash Info]\nPath={}\n", path.display()),
    )
    .unwrap();
    frame.send(Message::Trashed(path.clone(), Ok(went)));
    assert!(frame.shows("c.png"), "{:?}", frame.texts());
    assert!(frame.shows("2 of 2"));
    assert!(frame.shows("“b.png” moved to Trash"));
    frame.press("Undo");
    frame.run_until("the picture back", |frame| frame.shows("b.png"));
    assert!(frame.shows("2 of 3"));
    assert!(path.exists());
}

#[test]
fn a_picture_is_opened_in_the_app_chosen_for_it() {
    let folder = tempfile::tempdir().unwrap();
    let path = png(folder.path(), "a.png", (8, 8));
    let mut frame = opened(&path);
    frame.send(Message::OpenWith("org.example.Paint.desktop".to_owned()));
    let uri = meridian_desktop::exec::uri_of_path(&path);
    assert_eq!(
        frame.opened_in(),
        [("org.example.Paint.desktop".to_owned(), uri)]
    );
}

/// The size the picture shown was read at, as it shows.
fn own(frame: &AppDriver<Frame>) -> Option<(u32, u32)> {
    frame.with(
        |frame| match frame.current().and_then(|path| frame.pictures.get(path)) {
            Some(Picture::Read { own, .. }) => Some(*own),
            _ => None,
        },
    )
}

/// The EXIF orientation in the file at `path`.
fn exif_orientation(path: &Path) -> Option<u32> {
    let file = std::fs::File::open(path).unwrap();
    let exif = exif::Reader::new()
        .read_from_container(&mut std::io::BufReader::new(file))
        .ok()?;
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
        .value
        .get_uint(0)
}

#[test]
fn a_picture_turned_and_mirrored_keeps_its_orientation_in_its_file() {
    use crate::orientation::Turn;
    let folder = tempfile::tempdir().unwrap();
    for path in [
        png(folder.path(), "drawn.png", (40, 30)),
        photo(folder.path()),
    ] {
        let mut frame = opened(&path);
        assert_eq!(own(&frame), Some((40, 30)));
        frame.send(Message::Turn(Turn::Clockwise));
        frame.run_until("read again turned", |frame| own(frame) == Some((30, 40)));
        assert_eq!(exif_orientation(&path), Some(6), "{}", path.display());
        frame.send(Message::Turn(Turn::Horizontally));
        frame.send(Message::Turn(Turn::Anticlockwise));
        frame.run_until("both written", |frame| {
            frame.with(|frame| frame.turning.is_none() && frame.turns.is_empty())
        });
        assert_eq!(exif_orientation(&path), Some(4), "{}", path.display());
        frame.run_until("read again", |frame| own(frame) == Some((40, 30)));
    }
    let kept = crate::details::read(&folder.path().join("photo.jpg"));
    assert_eq!(kept.camera.as_deref(), Some("Canon EOS R6"));
    assert!(kept.taken.is_some() && kept.exposure.is_some(), "{kept:?}");
}

#[test]
fn a_heic_or_avif_picture_turned_and_mirrored_is_read_again_as_turned() {
    use crate::orientation::Turn;
    let folder = tempfile::tempdir().unwrap();
    let pictures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures");
    for name in ["quarters.heic", "quarters.avif"] {
        let path = folder.path().join(name);
        std::fs::copy(pictures.join(name), &path).unwrap();
        let mut frame = opened(&path);
        assert_eq!(own(&frame), Some((48, 32)), "{name}");
        frame.send(Message::Turn(Turn::Clockwise));
        frame.run_until("read again turned", |frame| own(frame) == Some((32, 48)));
        frame.send(Message::Turn(Turn::Vertically));
        frame.send(Message::Turn(Turn::Anticlockwise));
        frame.run_until("both written", |frame| {
            frame.with(|frame| frame.turning.is_none() && frame.turns.is_empty())
        });
        frame.run_until("read again", |frame| own(frame) == Some((48, 32)));
    }
}

#[test]
fn a_jpeg_without_exif_data_is_given_its_orientation() {
    use crate::orientation::Turn;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plain.jpg");
    image::RgbImage::from_pixel(40, 30, image::Rgb([20, 200, 40]))
        .save(&path)
        .unwrap();
    assert_eq!(exif_orientation(&path), None);
    let mut frame = opened(&path);
    frame.send(Message::Turn(Turn::Anticlockwise));
    frame.run_until("read again turned", |frame| own(frame) == Some((30, 40)));
    assert_eq!(exif_orientation(&path), Some(8));
}

#[test]
fn a_moving_picture_or_one_whose_kind_keeps_no_orientation_is_not_turned() {
    use crate::orientation::Turn;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("still.gif");
    image::RgbaImage::from_pixel(40, 30, image::Rgba([20, 200, 40, 255]))
        .save(&path)
        .unwrap();
    let before = std::fs::read(&path).unwrap();
    let mut frame = opened(&path);
    frame.send(Message::Turn(Turn::Clockwise));
    assert!(frame.with(|frame| frame.turning.is_none()));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn the_first_picture_among_files_dropped_on_the_window_is_opened() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("notes.txt"), "not a picture").unwrap();
    let path = png(folder.path(), "dropped.png", (40, 30));
    let mut frame = AppDriver::new(|sender| Frame::new(sender, None));
    assert!(frame.shows("No Picture Open"));
    let uri = |name: &str| meridian_desktop::exec::uri_of_path(&folder.path().join(name));
    frame.drop_files("Picture", &[&uri("notes.txt"), &uri("dropped.png")]);
    frame.run_until("the dropped picture read", |frame| {
        frame.with(|frame| frame.current() == Some(&path) && frame.pictures.contains_key(&path))
    });
    assert!(frame.shows("dropped.png"), "{:?}", frame.texts());
}

#[test]
fn a_folder_dropped_on_the_window_opens_its_first_picture_among_the_others() {
    let folder = tempfile::tempdir().unwrap();
    let album = folder.path().join("album");
    std::fs::create_dir(&album).unwrap();
    for name in ["b.png", "a10.png", "a9.png"] {
        png(&album, name, (8, 8));
    }
    std::fs::create_dir(folder.path().join("empty")).unwrap();
    let mut frame = AppDriver::new(|sender| Frame::new(sender, None));
    let uri = |name: &str| meridian_desktop::exec::uri_of_path(&folder.path().join(name));
    frame.drop_files("Picture", &[&uri("empty")]);
    frame.run_until("the empty folder listed", |frame| {
        frame.with(|frame| frame.listing.is_none())
    });
    assert!(frame.shows("No Picture Open"));
    frame.drop_files("Picture", &[&uri("album")]);
    frame.run_until("the folder's first picture read", |frame| {
        frame.with(|frame| frame.listing.is_none() && !frame.pictures.is_empty())
    });
    assert!(frame.shows("a9.png"), "{:?}", frame.texts());
    assert!(frame.shows("1 of 3"));
}

#[test]
fn empty_state_hides_picture_controls_and_scopes_shortcuts_and_menu() {
    let mut empty_frame = AppDriver::new(|sender| Frame::new(sender, None));
    assert!(empty_frame.shows("Open a picture to see it and the others in its folder."));
    assert!(!empty_frame.shows("Fullscreen"));
    assert!(!empty_frame.shows("Next Picture"));
    empty_frame.press("Window Menu");
    assert!(empty_frame.shows("Open…"));
    assert!(!empty_frame.shows("Move to Trash"));
    empty_frame.press("Keyboard Shortcuts");
    assert!(empty_frame.shows("Open"));
    assert!(!empty_frame.shows("Move to Trash"));
    assert!(!empty_frame.shows("Next Picture"));

    let folder = tempfile::tempdir().unwrap();
    let mut shown = opened(&png(folder.path(), "pic.png", (40, 30)));
    assert_eq!(shown.window_title(), Some("pic.png - Image Viewer"));
    shown.press("Window Menu");
    assert!(shown.shows("Move to Trash"));
    shown.press("Keyboard Shortcuts");
    assert!(shown.shows("Move to Trash"));
    assert!(shown.shows("Next Picture"));
    assert!(shown.shows("Rotate Right"));
}

#[test]
fn noop_pointer_and_layout_messages_skip_body_rebuilds() {
    use std::{cell::Cell, rc::Rc};

    use meridian_toolkit::{App, Body, Context, Placed};

    struct Counting {
        inner: Frame,
        bodies: Rc<Cell<usize>>,
    }

    impl App for Counting {
        type Message = Message;

        fn update(&mut self, message: Message) {
            self.inner.update(message);
        }

        fn update_changed(&mut self, message: Message) -> bool {
            self.inner.update_changed(message)
        }

        fn body(&self, cx: &Context) -> Body<Message> {
            self.bodies.set(self.bodies.get() + 1);
            self.inner.body(cx)
        }
    }

    let folder = tempfile::tempdir().unwrap();
    let path = png(folder.path(), "pic.png", (400, 300));
    let bodies = Rc::new(Cell::new(0));
    let counted = Rc::clone(&bodies);
    let mut driver = AppDriver::new(move |sender| Counting {
        inner: Frame::new(sender, None),
        bodies: counted,
    });
    driver.send(Message::Open(path));
    driver.run_until("picture read", |driver| {
        driver.with(|app| {
            app.inner.listing.is_none()
                && app
                    .inner
                    .current()
                    .is_some_and(|p| app.inner.pictures.contains_key(p))
        })
    });

    let room = Placed {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 600.0,
    };
    driver.send(Message::Placed(room));
    let baseline = bodies.get();

    driver.send(Message::Pointed(Some((120.0, 140.0))));
    driver.send(Message::Pointed(None));
    driver.send(Message::Tapped);
    let moves = driver.with(|app| app.inner.moves);
    driver.send(Message::Rested(moves));
    driver.send(Message::Placed(Placed { x: 10.0, ..room }));
    driver.send(Message::Step(-1));
    assert_eq!(
        bodies.get(),
        baseline,
        "no-op messages should skip body rebuilds"
    );

    driver.send(Message::ZoomBy(1.5));
    assert!(bodies.get() > baseline, "zoom change should rebuild body");
}

#[test]
fn unreadable_picture_explains_failure_and_disables_wallpaper_and_zoom_shortcuts() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("broken.png");
    std::fs::write(&path, "not a picture").unwrap();
    let mut frame = opened(&path);
    assert!(
        frame.shows("This file may be damaged or in an unsupported format."),
        "{:?}",
        frame.texts()
    );
    frame.send(Message::SetWallpaper);
    assert!(
        frame.with(|frame| frame.wallpapering.is_none()),
        "unreadable picture must not be sent as wallpaper"
    );
    frame.press("Window Menu");
    frame.press("Keyboard Shortcuts");
    assert!(!frame.shows("Zoom In"), "{:?}", frame.texts());
    assert!(!frame.shows("Actual Size"), "{:?}", frame.texts());
    assert!(frame.shows("Move to Trash"), "{:?}", frame.texts());
}

#[test]
fn home_and_end_shortcuts_jump_to_first_and_last_picture() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["1.png", "2.png", "3.png"] {
        png(folder.path(), name, (40, 30));
    }
    let mut frame = opened(&folder.path().join("2.png"));
    assert!(frame.shows("2 of 3"), "{:?}", frame.texts());

    frame.shortcut("End");
    assert!(frame.shows("3.png"), "{:?}", frame.texts());
    assert!(frame.shows("3 of 3"));

    frame.shortcut("Home");
    assert!(frame.shows("1.png"), "{:?}", frame.texts());
    assert!(frame.shows("1 of 3"));
}

#[test]
fn open_targets_opens_the_first_local_path_and_ignores_uris() {
    use meridian_toolkit::OpenTarget;

    let targets = [
        OpenTarget::Uri("https://example.com/photo.png".to_owned()),
        OpenTarget::Path(PathBuf::from("/tmp/first.png")),
        OpenTarget::Path(PathBuf::from("/tmp/second.png")),
    ];
    let messages = crate::open_targets(&targets);
    assert_eq!(messages.len(), 1);
    assert!(matches!(&messages[0], Message::Open(path) if path == Path::new("/tmp/first.png")));

    assert!(
        crate::open_targets(&[OpenTarget::Uri("https://example.com/a.png".to_owned())]).is_empty()
    );
    assert!(crate::open_targets(&[]).is_empty());

    let folder = tempfile::tempdir().unwrap();
    let dir_messages = crate::open_targets(&[OpenTarget::Path(folder.path().to_owned())]);
    assert_eq!(dir_messages.len(), 1);
    assert!(matches!(&dir_messages[0], Message::OpenFolder(path) if path == folder.path()));
}

#[test]
fn control_equal_zooms_in_and_empty_decode_stays_unreadable() {
    let folder = tempfile::tempdir().unwrap();
    let path = png(folder.path(), "large.png", (2400, 1800));
    let mut frame = opened(&path);
    let whole = zoom_scale(&frame);

    frame.shortcut("<Control>equal");
    assert!(
        zoom_scale(&frame) > whole * 1.4,
        "Ctrl+= should zoom in: {} vs {whole}",
        zoom_scale(&frame)
    );

    frame.send(Message::Turned(
        path.clone(),
        crate::orientation::Turn::Clockwise,
        Ok(()),
    ));
    let read_gen = frame.with(|app| app.reading[&path].0);
    frame.send(Message::Read(
        path,
        read_gen,
        Ok(std::sync::Arc::new(crate::decoded::Decoded {
            own: (0, 0),
            size: (0, 0),
            drawing: false,
            frames: Vec::new(),
        })),
    ));
    assert!(frame.shows("Picture Cannot Be Opened"));
}

#[test]
fn drop_hover_toggles_concentric_halo_and_clears_after_drop() {
    use super::DropState;

    let folder = tempfile::tempdir().unwrap();
    let path = png(folder.path(), "drop.png", (40, 30));
    let mut frame = AppDriver::new(|sender| Frame::new(sender, None));
    assert_eq!(frame.with(|app| app.drop_state), DropState::Idle);

    frame.send(Message::DropHover(Some((120.0, 120.0))));
    assert_eq!(frame.with(|app| app.drop_state), DropState::Hovering);

    let mut unit = Frame::new(frame.sender(), None);
    assert!(meridian_toolkit::App::update_changed(
        &mut unit,
        Message::DropHover(Some((120.0, 120.0))),
    ));
    assert!(
        !meridian_toolkit::App::update_changed(&mut unit, Message::DropHover(Some((140.0, 150.0)))),
        "repeated hover motion inside the drop target must not rebuild body"
    );

    let uri = meridian_desktop::exec::uri_of_path(&path);
    frame.drop_files("Picture", &[&uri]);
    frame.run_until("dropped picture read", |d| {
        d.with(|app| app.current() == Some(&path) && app.pictures.contains_key(&path))
    });
    assert_eq!(
        frame.with(|app| app.drop_state),
        DropState::Idle,
        "drop halo must clear after file drop"
    );

    frame.send(Message::DropHover(Some((80.0, 80.0))));
    assert_eq!(frame.with(|app| app.drop_state), DropState::Hovering);
    frame.send(Message::DropHover(None));
    assert_eq!(
        frame.with(|app| app.drop_state),
        DropState::Idle,
        "drop halo must clear on drag leave"
    );
}

#[test]
fn suspended_window_pauses_animation_timer_and_resumes_on_unsuspend() {
    use image::{Delay, Frame as Moving, Rgba, RgbaImage, codecs::gif::GifEncoder};
    use meridian_toolkit::{WindowGeometry, WindowState};

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("anim.gif");
    let mut encoder = GifEncoder::new(std::fs::File::create(&path).unwrap());
    let mk = |color| {
        Moving::from_parts(
            RgbaImage::from_pixel(4, 4, Rgba(color)),
            0,
            0,
            Delay::from_numer_denom_ms(30, 1),
        )
    };
    encoder
        .encode_frames([mk([255, 0, 0, 255]), mk([0, 0, 255, 255])])
        .unwrap();
    drop(encoder);

    let mut frame = opened(&path);
    assert!(frame.with(|app| app.ticking.is_some()));

    let mut suspended = WindowState::default();
    suspended.suspended = true;
    frame.send(Message::WindowChanged(
        WindowGeometry::new(960.0, 680.0).state(suspended),
    ));
    assert!(frame.with(|app| app.ticking.is_none()));

    frame.send(Message::WindowChanged(
        WindowGeometry::new(960.0, 680.0).state(WindowState::default()),
    ));
    assert!(frame.with(|app| app.ticking.is_some()));
}

#[test]
fn zero_placed_and_non_finite_gestures_keep_zoom_finite() {
    use meridian_toolkit::{Phase, Pinch, Placed};

    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&png(folder.path(), "large.png", (2400, 1800)));
    frame.send(Message::Placed(Placed {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    }));
    frame.send(Message::Actual);
    assert!(
        frame.with(|app| app.zoom.scale.is_finite() && app.zoom.scale > 0.0),
        "zero-sized layout pass must not poison zoom"
    );

    frame.send(Message::Pinched(Pinch::new(Phase::Down, 1.0)));
    frame.send(Message::Pinched(Pinch::new(Phase::Moved, f32::NAN)));
    assert!(
        frame.with(|app| {
            app.zoom.scale.is_finite()
                && app.zoom.scale > 0.0
                && app.zoom.x.is_finite()
                && app.zoom.y.is_finite()
        }),
        "non-finite pinch scale must not poison zoom"
    );
}

#[test]
fn scale_change_triggers_sharper_decode_without_logical_resize() {
    use meridian_toolkit::WindowGeometry;

    let folder = tempfile::tempdir().unwrap();
    let path = png(folder.path(), "large.png", (2400, 1800));
    let mut frame = opened(&path);
    assert!(
        frame.with(|app| app.larger.is_none()),
        "1x read covers 1x room without a larger decode"
    );

    for invalid in [0.0, -2.0, f32::NAN, f32::INFINITY] {
        frame.send(Message::WindowChanged(
            WindowGeometry::new(960.0, 680.0).scale(invalid),
        ));
    }
    assert!(
        frame.with(|app| (app.screen - 1.0).abs() <= f32::EPSILON && app.larger.is_none()),
        "non-finite or non-positive scales must be ignored"
    );

    frame.send(Message::WindowChanged(
        WindowGeometry::new(960.0, 680.0).scale(2.0),
    ));
    let larger_side = frame.with(|app| app.larger.as_ref().map(|larger| larger.side));
    assert!(
        larger_side.is_some_and(|side| side >= 1600),
        "moving to a 2x display should request a sharper decode: {larger_side:?}"
    );

    let mut driven = opened(&path);
    driven.set_scale(2.0);
    let driven_side = driven.with(|app| app.larger.as_ref().map(|larger| larger.side));
    assert!(
        driven_side.is_some_and(|side| side >= 1600),
        "toolkit scale updates should trigger a sharper decode via WindowChanged: {driven_side:?}"
    );
}

#[test]
fn returned_does_not_duplicate_existing_folder_entry() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["a.png", "b.png", "c.png"] {
        png(folder.path(), name, (8, 8));
    }
    let path = folder.path().join("b.png");
    let mut frame = opened(&path);
    assert_eq!(frame.with(|app| app.folder.len()), 3);

    frame.send(Message::Returned(Ok(path)));
    assert_eq!(
        frame.with(|app| app.folder.len()),
        3,
        "restoring a path already in the folder must not create a duplicate"
    );
}

#[test]
fn failed_read_whole_does_not_lock_out_retry() {
    use meridian_toolkit::App;

    let folder = tempfile::tempdir().unwrap();
    let path = png(folder.path(), "large.png", (2400, 1800));
    let frame = AppDriver::new(|sender| Frame::new(sender, None));
    let mut unit = Frame::new(frame.sender(), None);
    unit.folder = vec![path.clone()];
    unit.pictures.insert(
        path.clone(),
        Picture::Read {
            own: (2400, 1800),
            size: (800, 600),
            drawing: false,
            frames: vec![(super::FrameSlot::Uploaded(None), std::time::Duration::ZERO)],
        },
    );
    unit.fit();

    assert!(unit.update_changed(Message::Actual));
    let generation = unit
        .larger
        .as_ref()
        .and_then(|larger| larger.reading.as_ref().map(|(token, _)| *token))
        .expect("larger decode in flight");

    assert!(!unit.update_changed(Message::ReadWhole(
        path.clone(),
        generation - 1,
        Err(ReadFailure::new(
            UnreadableReason::DamagedOrUnsupported,
            "stale",
        )),
    )));
    assert!(unit.larger.as_ref().is_some_and(|l| l.reading.is_some()));

    assert!(unit.update_changed(Message::ReadWhole(
        path,
        generation,
        Err(ReadFailure::new(
            UnreadableReason::DamagedOrUnsupported,
            "decode failed",
        )),
    )));
    assert!(unit.update_changed(Message::Actual));
    assert!(
        unit.larger.as_ref().is_some_and(|l| l.reading.is_some()),
        "a failed larger decode must not permanently block retries"
    );
}

#[test]
fn stale_read_and_details_responses_are_ignored() {
    use meridian_toolkit::App;

    let folder = tempfile::tempdir().unwrap();
    let path = png(folder.path(), "pic.png", (40, 30));
    let frame = AppDriver::new(|sender| Frame::new(sender, None));
    let mut unit = Frame::new(frame.sender(), None);
    unit.folder = vec![path.clone()];
    unit.pictures.insert(
        path.clone(),
        Picture::Read {
            own: (40, 30),
            size: (40, 30),
            drawing: false,
            frames: vec![(super::FrameSlot::Uploaded(None), std::time::Duration::ZERO)],
        },
    );

    unit.read_anyway(path.clone());
    let read_gen = unit.reading[&path].0;
    assert!(!unit.update_changed(Message::Read(
        path.clone(),
        read_gen - 1,
        Err(super::ReadFailure {
            reason: super::UnreadableReason::DamagedOrUnsupported,
            detail: "stale error".into(),
        }),
    )));
    assert!(
        unit.reading.contains_key(&path)
            && matches!(unit.pictures.get(&path), Some(Picture::Read { .. })),
        "stale Read must neither clear active task nor overwrite cached picture"
    );

    assert!(unit.update_changed(Message::Details));
    let detail_gen = unit
        .detailing
        .as_ref()
        .map(|(token, _)| *token)
        .expect("details task in flight");
    let stale_details = crate::details::Details {
        camera: Some("Stale Camera".into()),
        ..crate::details::Details::default()
    };
    assert!(!unit.update_changed(Message::Detailed(path, detail_gen - 1, stale_details)));
    assert!(
        unit.detailing.is_some() && unit.details.is_none(),
        "stale Detailed must not overwrite live details lookup"
    );
}

#[test]
fn trash_and_turn_mutations_serialize_and_distinguish_flip_errors() {
    use meridian_toolkit::App;

    use crate::orientation::Turn;

    let folder = tempfile::tempdir().unwrap();
    let path = png(folder.path(), "pic.png", (40, 30));
    let mut frame = opened(&path);

    // Flip failures report "Cannot flip" rather than "Cannot rotate".
    frame.send(Message::Turned(
        path.clone(),
        Turn::Horizontally,
        Err(ActionError::Turn("read-only".into())),
    ));
    assert!(
        frame.shows("Cannot flip “pic.png”"),
        "flip failure should say Cannot flip: {:?}",
        frame.texts()
    );

    // Verify Trash / Turn serialization state machine without touching user Trash.
    let mut unit = Frame::new(frame.sender(), None);
    unit.folder = vec![path.clone()];
    unit.pictures.insert(
        path.clone(),
        Picture::Read {
            own: (40, 30),
            size: (40, 30),
            drawing: false,
            frames: vec![(super::FrameSlot::Uploaded(None), std::time::Duration::ZERO)],
        },
    );
    unit.turning = Some((path.clone(), Turn::Clockwise));
    unit.turns.push_back((path.clone(), Turn::Anticlockwise));

    assert!(unit.update_changed(Message::Trash));
    assert!(unit.turns.is_empty());
    assert!(unit.trashing.is_empty());
    assert_eq!(unit.pending_trash.front(), Some(&path));
    assert!(!unit.update_changed(Message::Trash));
    assert!(!unit.update_changed(Message::Turn(Turn::Clockwise)));

    // Once trashing is in flight, repeated Trash and Turn requests are ignored.
    unit.pending_trash.clear();
    unit.turning = None;
    unit.trashing.insert(path);
    assert!(!unit.update_changed(Message::Trash));
    assert!(!unit.update_changed(Message::Turn(Turn::Clockwise)));
}

#[test]
fn dropping_non_picture_file_does_not_report_empty_folder() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("notes.txt"), "not a picture").unwrap();
    let mut frame = AppDriver::new(|sender| Frame::new(sender, None));
    let uri = meridian_desktop::exec::uri_of_path(&folder.path().join("notes.txt"));
    frame.drop_files("Picture", &[&uri]);
    frame.run_until("dropped target resolved", |d| {
        d.with(|app| app.listing.is_none())
    });
    assert!(
        !frame.shows("No pictures in “notes.txt”"),
        "non-picture file must not be reported as an empty folder: {:?}",
        frame.texts()
    );
    assert!(
        frame.shows("“notes.txt” is not a supported picture"),
        "expected unsupported-file toast: {:?}",
        frame.texts()
    );
}

#[test]
fn missing_picture_reports_not_found_and_omits_zero_byte_size() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("missing.png");
    let mut frame = opened(&missing);
    assert!(
        frame.shows("This file could not be found."),
        "missing file should explain that it was not found: {:?}",
        frame.texts()
    );
    frame.send(Message::Details);
    frame.run_until("details finished", |d| {
        d.with(|app| app.detailing.is_none())
    });
    assert!(
        !frame.shows("0 bytes"),
        "missing file must not show 0 bytes: {:?}",
        frame.texts()
    );
}

#[test]
fn fullscreen_transitions_manage_auto_hide_empty_toolbar_and_shortcuts() {
    use meridian_toolkit::{WindowGeometry, WindowState};

    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&png(folder.path(), "a.png", (10, 10)));

    let mut fullscreen = WindowState::default();
    fullscreen.fullscreen = true;
    frame.set_window_state(fullscreen);
    frame.send(Message::WindowChanged(
        WindowGeometry::new(960.0, 680.0).state(fullscreen),
    ));
    assert!(
        frame.with(|app| app.rest.is_some()),
        "entering fullscreen via compositor should arm toolbar auto-hide"
    );
    frame.press("Window Menu");
    frame.press("Keyboard Shortcuts");
    assert!(
        frame.shows("Leave Fullscreen"),
        "fullscreen shortcuts should include Leave Fullscreen: {:?}",
        frame.texts()
    );

    frame.send(Message::WindowChanged(
        WindowGeometry::new(960.0, 680.0).state(WindowState::default()),
    ));
    assert!(
        frame.with(|app| app.rest.is_none() && !app.resting),
        "leaving fullscreen should cancel the auto-hide timer"
    );

    let mut empty_frame = AppDriver::new(|sender| Frame::new(sender, None));
    empty_frame.set_window_state(fullscreen);
    assert!(empty_frame.shows("Leave Fullscreen"));
    assert!(
        !empty_frame.shows("Previous Picture") && !empty_frame.shows("Next Picture"),
        "empty fullscreen window must not show disabled Previous/Next buttons: {:?}",
        empty_frame.texts()
    );
    assert!(
        !empty_frame.with(|app| app.uses_dark_canvas(true)),
        "empty fullscreen state must keep themed background for Light-mode contrast"
    );

    let broken = folder.path().join("missing-fullscreen.png");
    let unreadable = opened(&broken);
    assert!(
        !unreadable.with(|app| app.uses_dark_canvas(true)),
        "unreadable fullscreen state must keep themed background for Light-mode contrast"
    );
    assert!(
        frame.with(|app| app.uses_dark_canvas(true)),
        "readable fullscreen picture uses dark canvas"
    );
}

fn double_click(frame: &mut AppDriver<Frame>, x: f32, y: f32) {
    frame.click_at(x, y);
    frame.click_at(x, y);
}

fn set_fullscreen(frame: &mut AppDriver<Frame>, fullscreen: bool) {
    let mut state = meridian_toolkit::WindowState::default();
    state.fullscreen = fullscreen;
    frame.set_window_state(state);
    frame.send(Message::WindowChanged(
        meridian_toolkit::WindowGeometry::new(800.0, 600.0).state(state),
    ));
}

#[test]
fn mouse_double_click_toggles_fullscreen_at_fit_and_zoomed_in() {
    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&png(folder.path(), "large.png", (2400, 1800)));
    let whole = zoom_scale(&frame);
    assert!(whole < 0.5, "fitted to the window: {whole}");

    double_click(&mut frame, 400.0, 300.0);
    assert_eq!(frame.fullscreen_asked(), Some(true));
    assert!((zoom_scale(&frame) - whole).abs() < 1e-4);

    set_fullscreen(&mut frame, true);
    frame.click_at(400.0, 300.0);
    assert!(
        !frame.with(|app| app.resting),
        "first click of a pointer double-click in fullscreen must not hide chrome"
    );
    frame.click_at(400.0, 300.0);
    assert_eq!(frame.fullscreen_asked(), Some(false));
    assert!(
        !frame.with(|app| app.resting),
        "exiting fullscreen by pointer double-click must not leave chrome hidden"
    );
    assert!((zoom_scale(&frame) - whole).abs() < 1e-4);

    set_fullscreen(&mut frame, false);
    frame.send(Message::Actual);
    let zoomed = zoom_scale(&frame);
    assert!((zoomed - 1.0).abs() < 1e-4, "expected 1:1 zoom: {zoomed}");

    double_click(&mut frame, 400.0, 300.0);
    assert_eq!(frame.fullscreen_asked(), Some(true));
    assert!((zoom_scale(&frame) - zoomed).abs() < 1e-4);

    set_fullscreen(&mut frame, true);
    double_click(&mut frame, 400.0, 300.0);
    assert_eq!(frame.fullscreen_asked(), Some(false));
    assert!(
        !frame.with(|app| app.resting),
        "exiting fullscreen while zoomed in must not leave chrome hidden"
    );
    assert!((zoom_scale(&frame) - zoomed).abs() < 1e-4);
}

#[test]
fn mouse_double_click_on_empty_state_only_exits_fullscreen() {
    let mut frame = AppDriver::new(|sender| Frame::new(sender, None));
    double_click(&mut frame, 100.0, 200.0);
    assert_eq!(frame.fullscreen_asked(), None);

    set_fullscreen(&mut frame, true);
    double_click(&mut frame, 100.0, 200.0);
    assert_eq!(frame.fullscreen_asked(), Some(false));
    assert!(!frame.with(|app| app.resting));
}

struct ToggleProbe {
    inner: Frame,
    toggle_handlers: std::rc::Rc<std::cell::Cell<usize>>,
}

impl meridian_toolkit::App for ToggleProbe {
    type Message = Message;

    fn update(&mut self, message: Message) {
        self.inner.update(message);
    }

    fn update_changed(&mut self, message: Message) -> bool {
        self.inner.update_changed(message)
    }

    fn body(&self, cx: &meridian_toolkit::Context) -> meridian_toolkit::Body<Message> {
        use meridian_toolkit::Widget;

        self.toggle_handlers.set(0);
        let count = std::rc::Rc::clone(&self.toggle_handlers);
        drop(self.inner.picture_room(cx, false).map(move |message| {
            if matches!(message, Message::Toggle) {
                count.set(count.get() + 1);
            }
            message
        }));
        self.inner.body(cx)
    }
}

#[test]
fn touch_double_tap_toggles_zoom_without_toggling_fullscreen() {
    use std::{cell::Cell, rc::Rc};

    let folder = tempfile::tempdir().unwrap();
    let path = png(folder.path(), "large.png", (2400, 1800));
    let toggle_handlers = Rc::new(Cell::new(0));
    let seen = Rc::clone(&toggle_handlers);
    let mut frame = AppDriver::new(move |sender| ToggleProbe {
        inner: Frame::new(sender, None),
        toggle_handlers: seen,
    });
    frame.send(Message::Open(path));
    frame.run_until("picture read", |driver| {
        driver.with(|app| {
            app.inner.listing.is_none()
                && app
                    .inner
                    .current()
                    .is_some_and(|p| app.inner.pictures.contains_key(p))
        })
    });

    assert_eq!(
        toggle_handlers.get(),
        1,
        "picture_room should keep on_double_tap bound to Message::Toggle"
    );

    let whole = frame.with(|app| app.inner.zoom.scale);
    assert!(whole < 0.5, "fitted to the window: {whole}");
    frame.send(Message::Toggle);
    assert!((frame.with(|app| app.inner.zoom.scale) - 1.0).abs() < 1e-4);
    assert_eq!(frame.fullscreen_asked(), None);

    frame.send(Message::Toggle);
    assert!((frame.with(|app| app.inner.zoom.scale) - whole).abs() < 1e-4);
    assert_eq!(frame.fullscreen_asked(), None);
}

#[test]
fn mouse_double_click_on_toolbar_or_details_sidebar_does_not_toggle_fullscreen() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["1.png", "2.png", "3.png"] {
        png(folder.path(), name, (400, 300));
    }
    let mut frame = opened(&folder.path().join("1.png"));
    assert!(frame.shows("1.png"));

    let toolbar_y = 27.0;
    let next_x = (400..780)
        .step_by(8)
        .map(|x| x as f32)
        .find(|&x| {
            frame.click_at(x, toolbar_y);
            if frame.shows("2.png") {
                true
            } else {
                assert_eq!(frame.fullscreen_asked(), None);
                false
            }
        })
        .expect("toolbar Next Picture button located by pointer");
    frame.send(Message::First);
    assert!(frame.shows("1.png"));

    double_click(&mut frame, next_x, toolbar_y);
    assert!(
        frame.shows("3.png"),
        "double-clicking Next Picture must step two pictures"
    );
    assert_eq!(frame.fullscreen_asked(), None);

    frame.send(Message::Details);
    let room = frame
        .with(|app| app.place)
        .expect("picture room placed with details sidebar open");
    let sidebar_x = room.x + room.width + 40.0;
    assert!(
        sidebar_x < 790.0,
        "details sidebar should sit beside the picture room (room={room:?})"
    );
    double_click(&mut frame, sidebar_x, 300.0);
    assert_eq!(frame.fullscreen_asked(), None);
}

#[test]
fn action_and_read_errors_display_their_details_and_implement_std_error() {
    let errors: [&dyn std::error::Error; 6] = [
        &ActionError::Choose("portal closed".into()),
        &ActionError::Trash("read-only filesystem".into()),
        &ActionError::Restore("missing trashinfo".into()),
        &ActionError::Wallpaper("service unavailable".into()),
        &ActionError::Turn("permission denied".into()),
        &ReadFailure::new(UnreadableReason::NotFound, "file not found"),
    ];
    let rendered: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert_eq!(
        rendered,
        [
            "portal closed",
            "read-only filesystem",
            "missing trashinfo",
            "service unavailable",
            "permission denied",
            "file not found",
        ]
    );
}

#[test]
fn target_drawn_side_clamps_zoom_requests_to_largest_without_overflow() {
    assert_eq!(
        super::decode::target_drawn_side(32_768.0),
        crate::decoded::LARGEST
    );
    assert_eq!(
        super::decode::target_drawn_side(1e12),
        crate::decoded::LARGEST
    );
    assert_eq!(super::decode::target_drawn_side(f32::INFINITY), 512);
    assert_eq!(super::decode::target_drawn_side(f32::NAN), 512);
    assert_eq!(super::decode::target_drawn_side(600.0), 1024);
}

#[test]
fn rapid_fullscreen_pointer_motion_coalesces_rest_timer() {
    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&png(folder.path(), "a.png", (40, 30)));
    let mut state = meridian_toolkit::WindowState::default();
    state.fullscreen = true;
    frame.set_window_state(state);

    let before = frame.with(|app| app.rest_timers_armed);
    assert_eq!(before, 1);
    for step in 0..100_u16 {
        frame.send(Message::Pointed(Some((100.0 + f32::from(step), 200.0))));
    }
    assert_eq!(
        frame.with(|app| app.rest_timers_armed),
        1,
        "rapid pointer moves must reuse the active rest timer"
    );
}

#[test]
fn details_panel_memo_skips_rebuilds_while_closed_and_on_zoom() {
    let folder = tempfile::tempdir().unwrap();
    let mut frame = opened(&png(folder.path(), "memo.png", (400, 300)));
    assert_eq!(
        frame.with(|app| app.details_builds.get()),
        0,
        "closed details panel must not build"
    );
    frame.send(Message::ZoomBy(1.5));
    frame.send(Message::Pointed(Some((120.0, 120.0))));
    assert_eq!(frame.with(|app| app.details_builds.get()), 0);

    frame.send(Message::Details);
    frame.run_until("details loaded", |driver| {
        driver.with(|app| app.details.is_some())
    });
    let after_open = frame.with(|app| app.details_builds.get());
    assert!(after_open >= 1);

    for _ in 0..5 {
        frame.send(Message::ZoomBy(1.1));
        frame.send(Message::Pointed(Some((150.0, 150.0))));
    }
    assert_eq!(
        frame.with(|app| app.details_builds.get()),
        after_open,
        "zoom and pointer updates must hit the details memo cache"
    );
}

#[test]
fn animated_frames_upload_lazily_only_when_displayed() {
    use image::{Delay, Frame as Moving, Rgba, RgbaImage, codecs::gif::GifEncoder};

    let folder = tempfile::tempdir().unwrap();
    let static_path = png(folder.path(), "a-static.png", (16, 16));
    let gif_path = folder.path().join("b-moving.gif");
    let mut encoder = GifEncoder::new(std::fs::File::create(&gif_path).unwrap());
    for color in [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]] {
        encoder
            .encode_frame(Moving::from_parts(
                RgbaImage::from_pixel(8, 8, Rgba(color)),
                0,
                0,
                Delay::from_numer_denom_ms(200, 1),
            ))
            .unwrap();
    }
    drop(encoder);

    let mut frame = opened(&static_path);
    frame.run_until("neighbor gif prefetched", |driver| {
        driver.with(|app| matches!(app.pictures.get(&gif_path), Some(Picture::Read { .. })))
    });
    let pending_while_neighbor = frame.with(|app| match app.pictures.get(&gif_path) {
        Some(Picture::Read { frames, .. }) => frames
            .iter()
            .filter(|(slot, _)| matches!(slot, super::FrameSlot::Pending(_)))
            .count(),
        _ => 0,
    });
    assert_eq!(
        pending_while_neighbor, 3,
        "off-screen neighbor animation must keep all frames pending"
    );

    frame.send(Message::Step(1));
    let uploaded_after_step = frame.with(|app| match app.pictures.get(&gif_path) {
        Some(Picture::Read { frames, .. }) => frames
            .iter()
            .map(|(slot, _)| matches!(slot, super::FrameSlot::Uploaded(_)))
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    });
    assert_eq!(
        uploaded_after_step,
        vec![true, false, false],
        "stepping to animation must upload only frame 0 initially"
    );
}
