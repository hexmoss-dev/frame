//! How a picture is turned and mirrored as it shows, kept in its file as
//! the EXIF orientation, or a HEIF picture's own turn and mirror, so that
//! turning it rewrites no pixels.

mod heif;

use std::{
    io::{self, Read as _, Write as _},
    path::Path,
};

use exif::{Field, In, Reader, Tag, Value, experimental::Writer};

/// How a picture is changed as it shows: mirrored left to right first
/// where `mirrored`, then turned clockwise this many quarter turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Orientation {
    pub quarters: u8,
    pub mirrored: bool,
}

/// What is done to a picture as it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Clockwise,
    Anticlockwise,
    /// Mirrored left to right.
    Horizontally,
    /// Mirrored top to bottom.
    Vertically,
}

impl Orientation {
    pub const UPRIGHT: Self = Self {
        quarters: 0,
        mirrored: false,
    };

    /// The orientation an EXIF `value` stands for; upright for one that
    /// stands for none.
    pub fn of_exif(value: u32) -> Self {
        let (quarters, mirrored) = match value {
            2 => (0, true),
            3 => (2, false),
            4 => (2, true),
            5 => (3, true),
            6 => (1, false),
            7 => (1, true),
            8 => (3, false),
            _ => (0, false),
        };
        Self { quarters, mirrored }
    }

    pub fn exif(self) -> u16 {
        match (self.quarters % 4, self.mirrored) {
            (0, false) => 1,
            (0, true) => 2,
            (2, false) => 3,
            (2, true) => 4,
            (3, true) => 5,
            (1, false) => 6,
            (1, true) => 7,
            _ => 8,
        }
    }

    /// It with `turn` done to the picture as it shows.
    pub fn turned(self, turn: Turn) -> Self {
        // Mirroring first and then turning is turning the other way and
        // then mirroring.
        let (quarters, mirrored) = match turn {
            Turn::Clockwise => (self.quarters + 1, self.mirrored),
            Turn::Anticlockwise => (self.quarters + 3, self.mirrored),
            Turn::Horizontally => (4 - self.quarters % 4, !self.mirrored),
            Turn::Vertically => (6 - self.quarters % 4, !self.mirrored),
        };
        Self {
            quarters: quarters % 4,
            mirrored,
        }
    }
}

/// Whether the file at `path` is of a kind whose orientation is kept as
/// the EXIF orientation, JPEG, PNG and TIFF, or HEIF's own: HEIC and AVIF.
pub fn keeps_orientation(path: &Path) -> bool {
    let ending = path.extension().map(std::ffi::OsStr::to_ascii_lowercase);
    ending.is_some_and(|ending| {
        [
            "jpg", "jpeg", "jpe", "jfif", "png", "tif", "tiff", "heic", "heif", "hif", "avif",
        ]
        .iter()
        .any(|kept| ending == *kept)
    })
}

/// Largest file size read into memory for an in-place orientation update,
/// matching `meridian-picture`'s encoded file limit.
const MAX_TURN_BYTES: u64 = 64 * 1024 * 1024;

/// Does `turn` to the picture in the file at `path`, as its orientation,
/// writing the file whole again beside it before it takes its place.
///
/// # Errors
/// When the file cannot be read or written, or its kind keeps no
/// orientation.
pub fn turn(path: &Path, turn: Turn) -> io::Result<()> {
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let (metadata, bytes) = read_picture(&target, MAX_TURN_BYTES)?;
    let turned = match Kind::of(&bytes) {
        Some(Kind::Jpeg) => jpeg(&bytes, turn)?,
        Some(Kind::Png) => png(&bytes, turn)?,
        Some(Kind::Heif) => heif::turned(&bytes, turn)?,
        Some(Kind::Tiff) => {
            let mut tiff = bytes;
            let now = orientation_of(&tiff).turned(turn);
            if !patched(&mut tiff, now.exif()) {
                return Err(invalid("a TIFF with no orientation to change"));
            }
            tiff
        }
        None => return Err(invalid("a picture whose kind keeps no orientation")),
    };
    let folder = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut written = tempfile::NamedTempFile::new_in(folder)?;
    written.write_all(&turned)?;
    written.as_file().sync_all()?;
    written.as_file().set_permissions(metadata.permissions())?;
    written.persist(&target).map_err(|error| error.error)?;
    Ok(())
}

pub(crate) fn open_picture_file(path: &Path) -> io::Result<std::fs::File> {
    #[cfg(all(
        target_os = "linux",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "x86",
            target_arch = "arm",
            target_arch = "riscv64",
            target_arch = "loongarch64",
            target_arch = "powerpc64",
            target_arch = "s390x",
        )
    ))]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // O_NONBLOCK lets fstat reject a writerless FIFO immediately.
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(0o4000)
            .open(path)
    }
    #[cfg(not(all(
        target_os = "linux",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "x86",
            target_arch = "arm",
            target_arch = "riscv64",
            target_arch = "loongarch64",
            target_arch = "powerpc64",
            target_arch = "s390x",
        )
    )))]
    {
        std::fs::File::open(path)
    }
}

fn read_picture(path: &Path, max_bytes: u64) -> io::Result<(std::fs::Metadata, Vec<u8>)> {
    let file = open_picture_file(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(invalid("a picture that is not a regular file"));
    }
    if metadata.len() > max_bytes {
        return Err(invalid("a picture too large to rotate"));
    }
    let bytes = read_bounded(file, max_bytes, metadata.len() as usize)?;
    Ok((metadata, bytes))
}

fn read_bounded(reader: impl io::Read, max_bytes: u64, capacity: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(capacity);
    reader
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(invalid("a picture too large to rotate"));
    }
    Ok(bytes)
}

enum Kind {
    Jpeg,
    Png,
    Tiff,
    Heif,
}

impl Kind {
    fn of(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(&[0xff, 0xd8]) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
            Some(Self::Tiff)
        } else if heif::is_heif(bytes) {
            Some(Self::Heif)
        } else {
            None
        }
    }
}

const EXIF: &[u8] = b"Exif\0\0";

/// A JPEG with its orientation turned: in its EXIF segment, or in one
/// put after its JFIF segment where it has none.
fn jpeg(bytes: &[u8], turn: Turn) -> io::Result<Vec<u8>> {
    let mut at = 2;
    let mut after_jfif = 2;
    while bytes.get(at) == Some(&0xff) {
        while bytes.get(at + 1) == Some(&0xff) {
            at += 1;
        }
        let Some(&marker) = bytes.get(at + 1) else {
            break;
        };
        // Image data starts, or the picture ends, and no segment follows.
        if marker == 0xda || marker == 0xd9 {
            break;
        }
        if marker == 0x01 || (0xd0..=0xd8).contains(&marker) {
            at += 2;
            continue;
        }
        let Some(&[high, low]) = bytes.get(at + 2..at + 4) else {
            return Err(invalid("a JPEG cut short"));
        };
        let length = usize::from(u16::from_be_bytes([high, low]));
        if length < 2 {
            return Err(invalid("a JPEG cut short"));
        }
        let (start, end) = (at + 4, at + 2 + length);
        let data = bytes
            .get(start..end)
            .ok_or_else(|| invalid("a JPEG cut short"))?;
        if marker == 0xe0 && at == after_jfif {
            after_jfif = end;
        }
        if marker == 0xe1 && data.starts_with(EXIF) {
            let tiff = turned_tiff(&data[EXIF.len()..], turn)?;
            return Ok([&bytes[..at], &segment(&tiff)?, &bytes[end..]].concat());
        }
        at = end;
    }
    let tiff = new_tiff(Orientation::UPRIGHT.turned(turn))?;
    Ok([&bytes[..after_jfif], &segment(&tiff)?, &bytes[after_jfif..]].concat())
}

/// An EXIF segment of a JPEG holding `tiff`.
fn segment(tiff: &[u8]) -> io::Result<Vec<u8>> {
    let length = u16::try_from(2 + EXIF.len() + tiff.len())
        .map_err(|_| invalid("EXIF data too long for a JPEG segment"))?;
    Ok([&[0xff, 0xe1], length.to_be_bytes().as_slice(), EXIF, tiff].concat())
}

/// A PNG with its orientation turned: in its eXIf chunk, or in one put
/// after its header where it has none.
fn png(bytes: &[u8], turn: Turn) -> io::Result<Vec<u8>> {
    let mut at = 8;
    let mut after_header = None;
    while let Some(head) = bytes.get(at..at + 8) {
        let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let kind = &head[4..8];
        let end = at
            .checked_add(12)
            .and_then(|base| base.checked_add(length))
            .filter(|&end| end <= bytes.len())
            .ok_or_else(|| invalid("a PNG cut short"))?;
        let data = &bytes[at + 8..at + 8 + length];
        match kind {
            b"IHDR" => after_header = Some(end),
            b"eXIf" => {
                let tiff = turned_tiff(data, turn)?;
                return Ok([&bytes[..at], &chunk(*b"eXIf", &tiff)?, &bytes[end..]].concat());
            }
            b"IEND" => break,
            _ => {}
        }
        at = end;
    }
    let after_header = after_header.ok_or_else(|| invalid("a PNG with no header"))?;
    let tiff = new_tiff(Orientation::UPRIGHT.turned(turn))?;
    Ok([
        &bytes[..after_header],
        &chunk(*b"eXIf", &tiff)?,
        &bytes[after_header..],
    ]
    .concat())
}

/// A PNG chunk of `kind` holding `data`.
fn chunk(kind: [u8; 4], data: &[u8]) -> io::Result<Vec<u8>> {
    let length =
        u32::try_from(data.len()).map_err(|_| invalid("EXIF data too long for a PNG chunk"))?;
    let mut crc = crc32fast::Hasher::new();
    crc.update(&kind);
    crc.update(data);
    Ok([
        length.to_be_bytes().as_slice(),
        &kind,
        data,
        &crc.finalize().to_be_bytes(),
    ]
    .concat())
}

/// EXIF data with its orientation turned: changed where it is, or the
/// data written again with one where it has none.
fn turned_tiff(tiff: &[u8], turn: Turn) -> io::Result<Vec<u8>> {
    let now = orientation_of(tiff).turned(turn);
    let mut changed = tiff.to_vec();
    if patched(&mut changed, now.exif()) {
        return Ok(changed);
    }
    let exif = Reader::new()
        .read_raw(tiff.to_vec())
        .map_err(|error| invalid(&format!("EXIF data not read: {error}")))?;
    let orientation = orientation_field(now);
    let mut writer = Writer::new();
    for field in exif
        .fields()
        .filter(|field| !(field.tag == Tag::Orientation && field.ifd_num == In::PRIMARY))
    {
        writer.push_field(field);
    }
    writer.push_field(&orientation);
    let mut written = io::Cursor::new(Vec::new());
    writer
        .write(&mut written, exif.little_endian())
        .map_err(|error| invalid(&format!("EXIF data not written: {error}")))?;
    Ok(written.into_inner())
}

/// EXIF data holding `orientation` alone.
fn new_tiff(orientation: Orientation) -> io::Result<Vec<u8>> {
    let field = orientation_field(orientation);
    let mut writer = Writer::new();
    writer.push_field(&field);
    let mut written = io::Cursor::new(Vec::new());
    writer
        .write(&mut written, false)
        .map_err(|error| invalid(&format!("EXIF data not written: {error}")))?;
    Ok(written.into_inner())
}

fn orientation_field(orientation: Orientation) -> Field {
    Field {
        tag: Tag::Orientation,
        ifd_num: In::PRIMARY,
        value: Value::Short(vec![orientation.exif()]),
    }
}

/// The orientation EXIF data `tiff` holds; upright where it holds none.
pub fn orientation_of(tiff: &[u8]) -> Orientation {
    entry(tiff).map_or(Orientation::UPRIGHT, |(at, big)| {
        Orientation::of_exif(u32::from(read_u16(tiff, at + 8, big).unwrap_or(1)))
    })
}

/// Writes `value` over the orientation EXIF data `tiff` holds, where it
/// holds one as a single number of its own.
fn patched(tiff: &mut [u8], value: u16) -> bool {
    let Some((at, big)) = entry(tiff) else {
        return false;
    };
    let bytes = if big {
        value.to_be_bytes()
    } else {
        value.to_le_bytes()
    };
    tiff[at + 8..at + 10].copy_from_slice(&bytes);
    true
}

/// Where the orientation's entry in the first directory of EXIF data
/// `tiff` starts, when it is a single short, and whether the data is big
/// endian.
fn entry(tiff: &[u8]) -> Option<(usize, bool)> {
    let big = match tiff.get(..4)? {
        b"MM\0*" => true,
        b"II*\0" => false,
        _ => return None,
    };
    let first = read_u32(tiff, 4, big)? as usize;
    let count = usize::from(read_u16(tiff, first, big)?);
    (0..count)
        .map(|index| first + 2 + index * 12)
        .find(|&at| read_u16(tiff, at, big) == Some(0x0112))
        .filter(|&at| {
            read_u16(tiff, at + 2, big) == Some(3) && read_u32(tiff, at + 4, big) == Some(1)
        })
        .filter(|&at| tiff.len() >= at + 12)
        .map(|at| (at, big))
}

fn read_u16(bytes: &[u8], at: usize, big: bool) -> Option<u16> {
    let pair = [*bytes.get(at)?, *bytes.get(at + 1)?];
    Some(if big {
        u16::from_be_bytes(pair)
    } else {
        u16::from_le_bytes(pair)
    })
}

fn read_u32(bytes: &[u8], at: usize, big: bool) -> Option<u32> {
    let four = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(if big {
        u32::from_be_bytes(four)
    } else {
        u32::from_le_bytes(four)
    })
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_owned())
}

#[cfg(test)]
mod tests;
