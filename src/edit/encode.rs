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

pub(super) fn premultiplied_argb_to_white_rgb(pixels: &Pixels) -> Result<Vec<u8>, EditFileError> {
    let width = usize::try_from(pixels.width)
        .map_err(|_| EditFileError::Encode("image width overflow".to_owned()))?;
    let height = usize::try_from(pixels.height)
        .map_err(|_| EditFileError::Encode("image height overflow".to_owned()))?;
    let stride = usize::try_from(pixels.stride)
        .map_err(|_| EditFileError::Encode("image stride overflow".to_owned()))?;
    let row_bytes = width
        .checked_mul(4)
        .ok_or_else(|| EditFileError::Encode("row byte size overflow".to_owned()))?;
    if stride < row_bytes {
        return Err(EditFileError::Encode(
            "pixel buffer stride smaller than row".to_owned(),
        ));
    }
    let min_bytes = height
        .checked_sub(1)
        .and_then(|rows| rows.checked_mul(stride))
        .and_then(|prefix| prefix.checked_add(row_bytes))
        .ok_or_else(|| EditFileError::Encode("pixel buffer size overflow".to_owned()))?;
    if pixels.bytes.len() < min_bytes {
        return Err(EditFileError::Encode(
            "pixel buffer size mismatch".to_owned(),
        ));
    }
    let rgb_len = checked_pixel_byte_len(pixels.width, pixels.height, 3)?;
    let mut rgb = Vec::with_capacity(rgb_len);
    for line in pixels.bytes.chunks(stride).take(height) {
        for pixel in line.as_chunks::<4>().0.iter().take(width) {
            let [alpha, red, green, blue] =
                u32::from_ne_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]).to_be_bytes();
            if alpha == 255 {
                rgb.extend_from_slice(&[red, green, blue]);
            } else {
                // Composite premultiplied ARGB over opaque white in one pass.
                let inv = 255 - alpha;
                rgb.extend_from_slice(&[
                    red.saturating_add(inv),
                    green.saturating_add(inv),
                    blue.saturating_add(inv),
                ]);
            }
        }
    }
    Ok(rgb)
}

fn encode_jpeg(pixels: &Pixels) -> Result<Vec<u8>, EditFileError> {
    let rgb = premultiplied_argb_to_white_rgb(pixels)?;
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
