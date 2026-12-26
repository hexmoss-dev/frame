use std::path::Path;

use meridian_time::{Clock, Written};

use super::{abbreviate_home, camera, exif_time, size, written};

#[test]
fn a_camera_named_by_its_model_alone_is_not_named_twice() {
    let named = |make: &str, model: &str| camera(Some(make.into()), Some(model.into()));
    assert_eq!(
        named("Canon", "Canon EOS R6").as_deref(),
        Some("Canon EOS R6")
    );
    assert_eq!(
        named("NIKON CORPORATION", "NIKON Z 6").as_deref(),
        Some("NIKON Z 6")
    );
    assert_eq!(
        named("Apple", "iPhone 15").as_deref(),
        Some("Apple iPhone 15")
    );
    assert_eq!(camera(None, Some("X100V".into())).as_deref(), Some("X100V"));
}

#[test]
fn exif_times_and_sizes_are_read_and_written() {
    let taken = exif_time("2024:05:01 13:45:10").unwrap();
    assert_eq!(taken.to_string(), "2024-05-01T13:45:10");
    assert_eq!(exif_time("    :  :     :  :  "), None);
    let written_24h = written(taken, true);
    let written_12h = written(taken, false);
    assert_eq!(
        written_24h,
        meridian_time::date_time(taken, Written::DayMonthYear, Clock::TwentyFourHour)
    );
    assert_eq!(
        written_12h,
        meridian_time::date_time(taken, Written::DayMonthYear, Clock::TwelveHour)
    );
    assert_ne!(written_24h, written_12h);
    assert_eq!(size(1), "1 byte");
    assert_eq!(size(999), "999 bytes");
    assert_eq!(size(2_450_000), "2.5 MB");
    assert_eq!(size(3_000_000_000), "3 GB");
}

#[test]
fn home_folder_paths_abbreviate_to_tilde() {
    let home = Some(Path::new("/home/alex"));
    assert_eq!(abbreviate_home(Path::new("/home/alex"), home), "~");
    assert_eq!(
        abbreviate_home(Path::new("/home/alex/Pictures/sample"), home),
        "~/Pictures/sample"
    );
    assert_eq!(
        abbreviate_home(Path::new("/tmp/pictures"), home),
        "/tmp/pictures"
    );
    assert_eq!(
        abbreviate_home(Path::new("/home/alex/Pictures"), None),
        "/home/alex/Pictures"
    );
}

#[test]
fn zero_denominator_exposure_time_is_omitted() {
    use exif::{Field, In, Rational, Tag, Value, experimental::Writer};

    let dir = tempfile::tempdir().unwrap();
    let mut jpeg = Vec::new();
    image::RgbImage::from_pixel(8, 8, image::Rgb([10, 20, 30]))
        .write_to(
            &mut std::io::Cursor::new(&mut jpeg),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    let fields = [
        Field {
            tag: Tag::FNumber,
            ifd_num: In::PRIMARY,
            value: Value::Rational(vec![Rational { num: 28, denom: 10 }]),
        },
        Field {
            tag: Tag::ExposureTime,
            ifd_num: In::PRIMARY,
            value: Value::Rational(vec![Rational { num: 1, denom: 0 }]),
        },
    ];
    let mut writer = Writer::new();
    for field in &fields {
        writer.push_field(field);
    }
    let mut tiff = std::io::Cursor::new(Vec::new());
    writer.write(&mut tiff, false).unwrap();
    let exif = [b"Exif\0\0".as_slice(), tiff.get_ref()].concat();
    let length = u16::try_from(exif.len() + 2).unwrap().to_be_bytes();
    let app1 = [&[0xff, 0xe1], length.as_slice(), &exif].concat();
    let path = dir.path().join("bad-exposure.jpg");
    std::fs::write(&path, [&jpeg[..2], &app1, &jpeg[2..]].concat()).unwrap();

    let details = super::read(&path);
    assert_eq!(details.exposure.as_deref(), Some("ƒ/2.8"));
    assert!(details.bytes.is_some());

    let missing = super::read(&dir.path().join("missing.jpg"));
    assert_eq!(missing.bytes, None);
}

#[test]
fn read_rejects_fifo_without_blocking() {
    let dir = tempfile::tempdir().unwrap();
    let fifo = dir.path().join("picture.fifo");
    let status = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(status.success(), "mkfifo failed");

    let (tx, rx) = std::sync::mpsc::channel();
    let fifo_for_thread = fifo.clone();
    let handle = std::thread::spawn(move || {
        let _ = tx.send(super::read(&fifo_for_thread));
    });
    if let Ok(details) = rx.recv_timeout(std::time::Duration::from_secs(1)) {
        handle.join().unwrap();
        assert_eq!(details, super::Details::default());
    } else {
        drop(std::fs::OpenOptions::new().write(true).open(&fifo));
        let _ = handle.join();
        panic!("details::read blocked on writerless FIFO");
    }
}

#[test]
fn read_bounded_skips_oversized_tiff_without_parsing_exif() {
    use exif::{Field, In, Tag, Value, experimental::Writer};

    let dir = tempfile::tempdir().unwrap();
    let field = Field {
        tag: Tag::Make,
        ifd_num: In::PRIMARY,
        value: Value::Ascii(vec![b"Canon".to_vec()]),
    };
    let mut writer = Writer::new();
    writer.push_field(&field);
    let mut tiff = std::io::Cursor::new(Vec::new());
    writer.write(&mut tiff, false).unwrap();
    let mut bytes = tiff.into_inner();
    bytes.resize(1024, 0);

    let path = dir.path().join("large.tiff");
    std::fs::write(&path, &bytes).unwrap();

    let bounded = super::read_bounded(&path, 512);
    assert_eq!(bounded.bytes, Some(1024));
    assert_eq!(
        bounded.camera, None,
        "oversized TIFF past max_exif_bytes must not be parsed"
    );

    let within = super::read_bounded(&path, 2048);
    assert_eq!(within.camera.as_deref(), Some("Canon"));
}
