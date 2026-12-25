use super::{Orientation, Turn};

#[test]
fn turns_and_mirrors_add_up_as_the_picture_shows_them() {
    let upright = Orientation::UPRIGHT;
    let exif = |turns: &[Turn]| {
        turns
            .iter()
            .fold(upright, |now, turn| now.turned(*turn))
            .exif()
    };
    assert_eq!(exif(&[Turn::Clockwise]), 6);
    assert_eq!(exif(&[Turn::Clockwise, Turn::Clockwise]), 3);
    assert_eq!(exif(&[Turn::Anticlockwise]), 8);
    assert_eq!(exif(&[Turn::Horizontally]), 2);
    assert_eq!(exif(&[Turn::Vertically]), 4);
    assert_eq!(exif(&[Turn::Clockwise, Turn::Horizontally]), 5);
    assert_eq!(exif(&[Turn::Anticlockwise, Turn::Horizontally]), 7);
    assert_eq!(exif(&[Turn::Horizontally, Turn::Horizontally]), 1);
    for value in 1..=8 {
        assert_eq!(u32::from(Orientation::of_exif(value).exif()), value);
    }
}

#[test]
fn png_exif_chunk_after_idat_is_updated_in_place_without_duplicates() {
    let mut base = Vec::new();
    image::RgbaImage::from_pixel(4, 3, image::Rgba([10, 20, 30, 255]))
        .write_to(
            &mut std::io::Cursor::new(&mut base),
            image::ImageFormat::Png,
        )
        .unwrap();
    let iend = base.len() - 12;
    let exif = super::chunk(*b"eXIf", &super::new_tiff(Orientation::UPRIGHT).unwrap()).unwrap();
    let with_trailing_exif = [&base[..iend], &exif, &base[iend..]].concat();

    let turned = super::png(&with_trailing_exif, Turn::Clockwise).unwrap();
    let mut exif_chunks = 0;
    let mut at = 8;
    let mut orientation = None;
    while let Some(head) = turned.get(at..at + 8) {
        let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let kind = &head[4..8];
        let data = &turned[at + 8..at + 8 + length];
        if kind == b"eXIf" {
            exif_chunks += 1;
            orientation = Some(super::orientation_of(data).exif());
        }
        at += 12 + length;
    }
    assert_eq!(exif_chunks, 1);
    assert_eq!(orientation, Some(6));
}

#[test]
fn png_with_truncated_crc_returns_error_instead_of_panicking() {
    let mut base = Vec::new();
    image::RgbaImage::from_pixel(4, 3, image::Rgba([10, 20, 30, 255]))
        .write_to(
            &mut std::io::Cursor::new(&mut base),
            image::ImageFormat::Png,
        )
        .unwrap();
    let iend = base.len() - 12;
    let exif = super::chunk(*b"eXIf", &super::new_tiff(Orientation::UPRIGHT).unwrap()).unwrap();
    let mut truncated_exif_crc = [&base[..iend], &exif].concat();
    truncated_exif_crc.truncate(truncated_exif_crc.len() - 2);
    assert!(super::png(&truncated_exif_crc, Turn::Clockwise).is_err());

    // Truncate inside IHDR's 4-byte CRC (signature=8, len+kind=8, ihdr=13, partial crc=2).
    let truncated_ihdr_crc = &base[..8 + 8 + 13 + 2];
    assert!(super::png(truncated_ihdr_crc, Turn::Clockwise).is_err());
}

#[test]
fn jpeg_with_fill_bytes_and_standalone_marker_rotates_existing_exif() {
    let mut base = Vec::new();
    image::RgbImage::from_pixel(4, 3, image::Rgb([10, 20, 30]))
        .write_to(
            &mut std::io::Cursor::new(&mut base),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    let exif_seg = super::segment(&super::new_tiff(Orientation::UPRIGHT).unwrap()).unwrap();
    // Insert a standalone TEM marker (0xFF 0x01) and extra 0xFF fill bytes before APP1.
    let with_fill = [&base[..2], &[0xff, 0x01, 0xff, 0xff], &exif_seg, &base[2..]].concat();
    let turned = super::jpeg(&with_fill, Turn::Clockwise).unwrap();
    let mut reader = std::io::Cursor::new(turned);
    let exif = exif::Reader::new()
        .read_from_container(&mut reader)
        .unwrap();
    let orient = exif
        .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0));
    assert_eq!(orient, Some(6));
}

#[test]
fn turn_preserves_symlink_and_updates_target() {
    let dir = tempfile::tempdir().unwrap();
    let real_dir = dir.path().join("real");
    let link_dir = dir.path().join("links");
    std::fs::create_dir(&real_dir).unwrap();
    std::fs::create_dir(&link_dir).unwrap();
    let target = real_dir.join("photo.png");
    let link = link_dir.join("alias.png");
    image::RgbaImage::from_pixel(4, 3, image::Rgba([10, 20, 30, 255]))
        .save(&target)
        .unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();

    super::turn(&link, Turn::Clockwise).unwrap();
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "symlink must remain a symlink"
    );
    let file = std::fs::File::open(&target).unwrap();
    let exif = exif::Reader::new()
        .read_from_container(&mut std::io::BufReader::new(file))
        .unwrap();
    let orient = exif
        .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0));
    assert_eq!(orient, Some(6));
}

#[cfg(unix)]
#[test]
fn turn_rejects_fifo_without_blocking() {
    let dir = tempfile::tempdir().unwrap();
    let fifo = dir.path().join("stream.png");
    let status = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo runs");
    assert!(status.success(), "mkfifo must create FIFO");

    let path = fifo.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let _ = tx.send(super::turn(&path, Turn::Clockwise));
    });
    let Ok(result) = rx.recv_timeout(std::time::Duration::from_secs(2)) else {
        drop(std::fs::OpenOptions::new().write(true).open(&fifo));
        let _ = handle.join();
        panic!("turn blocked on a FIFO");
    };
    handle.join().unwrap();
    let error = result.expect_err("FIFO must be rejected");
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(
        error.to_string().contains("regular file"),
        "expected regular-file error, got: {error}"
    );
    assert!(
        !std::fs::symlink_metadata(&fifo).unwrap().is_file(),
        "FIFO must remain untouched"
    );
}

#[test]
fn turn_rejects_oversized_file_and_bounded_read_enforces_limit() {
    let dir = tempfile::tempdir().unwrap();
    let oversized = dir.path().join("huge.png");
    let file = std::fs::File::create(&oversized).unwrap();
    file.set_len(super::MAX_TURN_BYTES + 1).unwrap();

    let error = super::turn(&oversized, Turn::Clockwise).expect_err("oversized file rejected");
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("too large"), "got: {error}");

    let exact = super::read_bounded(std::io::Cursor::new(vec![1_u8; 16]), 16, 16).unwrap();
    assert_eq!(exact.len(), 16);
    let over = super::read_bounded(std::io::Cursor::new(vec![1_u8; 17]), 16, 0)
        .expect_err("stream growing past limit must fail");
    assert_eq!(over.kind(), std::io::ErrorKind::InvalidData);
}
