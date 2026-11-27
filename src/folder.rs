//! The pictures in a folder, in the order a person reads their names, and
//! the paths of files given as links.

use std::{
    cmp::Ordering,
    ffi::OsStr,
    path::{Path, PathBuf},
};

/// The endings of the files Frame shows, lower case.
const PICTURES: &[&str] = &[
    "avif", "bmp", "gif", "heic", "heif", "ico", "jpeg", "jpg", "jxl", "png", "svg", "svgz", "tif",
    "tiff", "webp",
];

/// Whether the file at `path` is a picture, by its name's ending.
pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ending| PICTURES.contains(&ending.to_ascii_lowercase().as_str()))
}

/// The pictures beside the one at `path`, itself among them, in order;
/// none past it when its folder cannot be read.
pub fn beside(path: &Path) -> Vec<PathBuf> {
    let mut pictures = within(path.parent().unwrap_or(Path::new(".")));
    if !pictures.iter().any(|picture| picture == path) {
        pictures.push(path.to_owned());
        pictures.sort_by(|a, b| ordered(a, b));
    }
    pictures
}

/// The pictures in `folder`, in order; none when it cannot be read or is
/// no folder.
pub fn within(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut pictures: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().as_encoded_bytes().starts_with(b"."))
        .filter(|entry| entry.file_type().is_ok_and(|kind| !kind.is_dir()))
        .map(|entry| entry.path())
        .filter(|path| is_picture(path))
        .collect();
    pictures.sort_by(|a, b| ordered(a, b));
    pictures
}

/// `a` against `b` as a folder's pictures are ordered.
pub fn ordered(a: &Path, b: &Path) -> Ordering {
    natural(&name(a), &name(b))
}

fn name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// `a` against `b` as a person orders them: numbers in them by their
/// value, so that "2" comes before "10".
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let number = |chars: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut digits = String::new();
                    while let Some(digit) = chars.next_if(char::is_ascii_digit) {
                        digits.push(digit);
                    }
                    digits
                };
                let (x, y) = (number(&mut a), number(&mut b));
                let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                a.next();
                b.next();
            }
        }
    }
}

/// The path a program argument names: a path itself, or a `file:` link to
/// one; none for a link to anything else.
pub fn path_of(argument: &str) -> Option<PathBuf> {
    let Some(rest) = argument.strip_prefix("file://") else {
        return (!argument.contains("://")).then(|| PathBuf::from(argument));
    };
    // A link names its host before the path; this machine's is empty or
    // "localhost".
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    path.starts_with('/').then(|| unescaped(path))
}

/// `text` with each `%` and two hexadecimal digits made the byte they
/// stand for.
fn unescaped(text: &str) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |at: usize| {
            bytes
                .get(at)
                .and_then(|&byte| char::from(byte).to_digit(16))
        };
        if bytes[at] == b'%'
            && let (Some(high), Some(low)) = (hex(at + 1), hex(at + 2))
        {
            out.push(u8::try_from(high * 16 + low).unwrap_or(b'%'));
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    PathBuf::from(std::ffi::OsString::from_vec(out))
}

#[cfg(test)]
mod tests {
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
}
