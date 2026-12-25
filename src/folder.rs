//! The pictures in a folder, in the order a person reads their names, and
//! the paths of files given as links.

use std::{
    cmp::Ordering,
    ffi::OsStr,
    path::{Path, PathBuf},
};

/// The endings of the files Frame shows, lower case.
const PICTURES: &[&str] = &[
    "avif", "bmp", "gif", "heic", "heif", "hif", "ico", "jfif", "jpe", "jpeg", "jpg", "jxl", "png",
    "svg", "svgz", "tif", "tiff", "webp",
];

/// Whether the file at `path` is a picture, by its name's ending.
pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ending| PICTURES.iter().any(|ext| ext.eq_ignore_ascii_case(ending)))
}

/// The pictures beside the one at `path`, itself among them, in order;
/// none past it when its folder cannot be read.
pub fn beside(path: &Path) -> Vec<PathBuf> {
    let folder = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut pictures = within(folder);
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
    let mut keyed: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().as_encoded_bytes().starts_with(b"."))
        .filter(|entry| {
            entry
                .file_type()
                .is_ok_and(|kind| !(kind.is_dir() || kind.is_symlink() && entry.path().is_dir()))
        })
        .map(|entry| entry.path())
        .filter(|path| is_picture(path))
        .map(|path| (name(&path), path))
        .collect();
    keyed.sort_by(|a, b| natural(&a.0, &b.0));
    keyed.into_iter().map(|(_, path)| path).collect()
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
fn natural(mut a: &str, mut b: &str) -> Ordering {
    loop {
        let (Some(x), Some(y)) = (a.chars().next(), b.chars().next()) else {
            return a.is_empty().cmp(&b.is_empty()).reverse();
        };
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let (nx, rest_a) = take_digits(a);
            let (ny, rest_b) = take_digits(b);
            let (tx, ty) = (nx.trim_start_matches('0'), ny.trim_start_matches('0'));
            let order = tx.len().cmp(&ty.len()).then_with(|| tx.cmp(ty));
            if order != Ordering::Equal {
                return order;
            }
            a = rest_a;
            b = rest_b;
        } else {
            if x != y {
                return x.cmp(&y);
            }
            a = &a[x.len_utf8()..];
            b = &b[y.len_utf8()..];
        }
    }
}

fn take_digits(text: &str) -> (&str, &str) {
    let end = text
        .bytes()
        .position(|byte| !byte.is_ascii_digit())
        .unwrap_or(text.len());
    text.split_at(end)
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
mod tests;
