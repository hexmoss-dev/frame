use std::path::PathBuf;

use super::{beside, natural, path_of};

#[test]
fn names_are_ordered_by_the_numbers_in_them() {
    let mut names = vec!["img10.png", "img2.png", "IMG1.png", "a.png", "img02b.png"];
    names.sort_by(|a, b| natural(&a.to_lowercase(), &b.to_lowercase()));
    assert_eq!(
        names,
        ["a.png", "IMG1.png", "img2.png", "img02b.png", "img10.png"]
    );
}

#[test]
fn the_pictures_beside_one_are_listed_without_other_files() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["b10.JPG", "b9.png", "notes.txt", ".hidden.png"] {
        std::fs::write(folder.path().join(name), b"").unwrap();
    }
    std::fs::create_dir(folder.path().join("album.png")).unwrap();
    let listed: Vec<_> = beside(&folder.path().join("b9.png"))
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(listed, ["b9.png", "b10.JPG"]);
}

#[test]
fn a_file_link_is_read_as_its_path() {
    assert_eq!(
        path_of("file:///home/ana/My%20Pictures/caf%C3%A9.jpg"),
        Some(PathBuf::from("/home/ana/My Pictures/café.jpg"))
    );
    assert_eq!(
        path_of("file://localhost/tmp/a.png"),
        Some(PathBuf::from("/tmp/a.png"))
    );
    assert_eq!(path_of("photo.png"), Some(PathBuf::from("photo.png")));
    assert_eq!(path_of("https://example.com/a.png"), None);
}

#[test]
fn symlink_directories_are_skipped_and_jpeg_heif_aliases_recognized() {
    let folder = tempfile::tempdir().unwrap();
    let sub = folder.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    std::os::unix::fs::symlink(&sub, folder.path().join("linked.png")).unwrap();
    for name in ["a.jfif", "b.jpe", "c.hif"] {
        std::fs::write(folder.path().join(name), b"").unwrap();
    }
    let listed: Vec<_> = super::within(folder.path())
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(listed, ["a.jfif", "b.jpe", "c.hif"]);
}

#[test]
fn path_of_rejects_embedded_nul_bytes() {
    assert_eq!(path_of("file:///tmp/bad%00name.png"), None);
    assert_eq!(path_of("file:///tmp/bad\0name.png"), None);
    assert_eq!(path_of("bad\0name.png"), None);
}

#[test]
fn beside_inserts_unlisted_extension_in_natural_order() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["img1.png", "img2.png", "img10.png", "img5.raw"] {
        std::fs::write(folder.path().join(name), b"").unwrap();
    }
    let listed: Vec<_> = beside(&folder.path().join("img5.raw"))
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(listed, ["img1.png", "img2.png", "img5.raw", "img10.png"]);
}
