//! Encoding and atomic file writing for Quick Edit copies and explicit
//! static-raster overwrites.

use std::{
    ffi::OsStr,
    fmt, fs,
    io::{self, Write as _},
    path::Path,
};

use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};
use meridian_toolkit::Pixels;

/// JPEG output quality for saved static JPEG images.
const JPEG_QUALITY: u8 = 92;

/// Image formats Frame can encode back to disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeFormat {
    Png,
    Jpeg,
}

impl EncodeFormat {
    /// Detects a directly writable raster format from `path`'s extension.
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension().and_then(OsStr::to_str)?;
        if ext.eq_ignore_ascii_case("png") {
            Some(Self::Png)
        } else if ext.eq_ignore_ascii_case("jpg")
            || ext.eq_ignore_ascii_case("jpeg")
            || ext.eq_ignore_ascii_case("jpe")
            || ext.eq_ignore_ascii_case("jfif")
        {
            Some(Self::Jpeg)
        } else {
            None
        }
    }

    /// Chooses the output format for `Save a Copy`, defaulting to PNG for
    /// non-JPEG or omitted extensions.
    pub fn for_copy_path(path: &Path) -> Self {
        Self::from_path(path).unwrap_or(Self::Png)
    }
}

/// Errors returned while encoding or writing an edited picture.
#[derive(Debug)]
pub enum EditFileError {
    Io(io::Error),
    Encode(String),
    UnsupportedFormat,
    NotRegularFile,
    ReadOnly,
}

impl fmt::Display for EditFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::Encode(detail) => f.write_str(detail),
            Self::UnsupportedFormat => f.write_str("format does not support in-place save"),
            Self::NotRegularFile => f.write_str("target is not a regular file"),
            Self::ReadOnly => f.write_str("target file or folder is read-only"),
        }
    }
}

impl std::error::Error for EditFileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for EditFileError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Whether `path` is a writable static raster image eligible for explicit
/// in-place `Save` (never animated images, SVGs, read-only files, or formats
/// without a matching encoder).
pub fn can_overwrite_in_place(path: &Path, drawing: bool, animated: bool) -> bool {
    if drawing || animated || EncodeFormat::from_path(path).is_none() {
        return false;
    }
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let Ok(meta) = fs::metadata(&target) else {
        return false;
    };
    if !meta.is_file() || meta.permissions().readonly() {
        return false;
    }
    let folder = parent_dir(&target);
    fs::metadata(folder).is_ok_and(|dir| dir.is_dir() && !dir.permissions().readonly())
}

/// Suggested filename for `Save a Copy`, rasterizing animated images and SVGs
/// to PNG while keeping `.jpg` for static JPEGs.
pub fn suggested_copy_name(path: &Path, drawing: bool, animated: bool) -> String {
    let stem = path
        .file_stem()
        .and_then(OsStr::to_str)
        .filter(|stem| !stem.is_empty())
        .unwrap_or("picture");
    let ext = if !drawing && !animated && EncodeFormat::from_path(path) == Some(EncodeFormat::Jpeg)
    {
        "jpg"
    } else {
        "png"
    };
    format!("{stem}-edited.{ext}")
}

/// Encodes `pixels` in `format`.
///
/// # Errors
/// Returns [`EditFileError::Encode`] when encoding fails or dimensions are empty.
pub fn encode_pixels(pixels: &Pixels, format: EncodeFormat) -> Result<Vec<u8>, EditFileError> {
    if pixels.width == 0 || pixels.height == 0 {
        return Err(EditFileError::Encode(
            "cannot encode empty image".to_owned(),
        ));
    }
    match format {
        EncodeFormat::Png => pixels
            .png(true)
            .map_err(|error| EditFileError::Encode(error.to_string())),
        EncodeFormat::Jpeg => encode_jpeg(pixels),
    }
}

pub(crate) fn checked_pixel_byte_len(
    width: u32,
    height: u32,
    channels: usize,
) -> Result<usize, EditFileError> {
    usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .and_then(|count| count.checked_mul(channels))
        .ok_or_else(|| EditFileError::Encode("image dimensions overflow".to_owned()))
}

fn encode_jpeg(pixels: &Pixels) -> Result<Vec<u8>, EditFileError> {
    let straight = pixels.straight();
    let expected = checked_pixel_byte_len(pixels.width, pixels.height, 4)?;
    if straight.len() != expected {
        return Err(EditFileError::Encode(
            "pixel buffer size mismatch".to_owned(),
        ));
    }
    let rgb_len = checked_pixel_byte_len(pixels.width, pixels.height, 3)?;
    let mut rgb = Vec::with_capacity(rgb_len);
    for rgba in straight.as_chunks::<4>().0 {
        let [red, green, blue, alpha] = *rgba;
        if alpha == 255 {
            rgb.extend_from_slice(&[red, green, blue]);
        } else {
            // Composite transparency over white for opaque JPEG output.
            let a = u16::from(alpha);
            let inv = 255 - a;
            let blend = |c: u8| ((u16::from(c) * a + 255 * inv + 127) / 255) as u8;
            rgb.extend_from_slice(&[blend(red), blend(green), blend(blue)]);
        }
    }
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY);
    encoder
        .encode(&rgb, pixels.width, pixels.height, ExtendedColorType::Rgb8)
        .map_err(|error| EditFileError::Encode(error.to_string()))?;
    Ok(out)
}

/// Atomically writes `pixels` as a new copy at `dest` without touching the
/// source file.
///
/// # Errors
/// Returns [`EditFileError`] on encoding or filesystem failure.
pub fn write_copy(dest: &Path, pixels: &Pixels) -> Result<(), EditFileError> {
    let format = EncodeFormat::for_copy_path(dest);
    let encoded = encode_pixels(pixels, format)?;
    write_atomic(dest, &encoded, None)
}

/// Atomically overwrites the writable static raster file at `path`, preserving
/// its permissions and rejecting non-regular, read-only, or unsupported files.
///
/// # Errors
/// Returns [`EditFileError`] when the target is ineligible or writing fails.
pub fn write_overwrite(path: &Path, pixels: &Pixels) -> Result<(), EditFileError> {
    let format = EncodeFormat::from_path(path).ok_or(EditFileError::UnsupportedFormat)?;
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let meta = fs::metadata(&target)?;
    if !meta.is_file() {
        return Err(EditFileError::NotRegularFile);
    }
    if meta.permissions().readonly() {
        return Err(EditFileError::ReadOnly);
    }
    let encoded = encode_pixels(pixels, format)?;
    write_atomic(&target, &encoded, Some(meta.permissions()))
}

fn write_atomic(
    target: &Path,
    bytes: &[u8],
    permissions: Option<fs::Permissions>,
) -> Result<(), EditFileError> {
    let folder = parent_dir(target);
    let mut temp = tempfile::NamedTempFile::new_in(folder)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    if let Some(perms) = permissions {
        temp.as_file().set_permissions(perms)?;
    }
    temp.persist(target).map_err(|error| error.error)?;
    if let Ok(dir) = fs::File::open(folder)
        && let Err(error) = dir.sync_all()
    {
        tracing::debug!("could not sync folder {}: {error}", folder.display());
    }
    Ok(())
}

fn parent_dir(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}
