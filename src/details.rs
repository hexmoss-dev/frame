//! What a picture's file says of it: its size and dates, and from its EXIF
//! data the camera and lens it was taken with.

use std::{fs::File, io::BufReader, path::Path, time::SystemTime};

use exif::{In, Reader, Tag, Value};
use meridian_time::{Clock, Written, ZonedDateTime, civil};

use crate::tr;

/// What is known of a picture beyond its pixels; what its file does not
/// say is none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Details {
    pub bytes: Option<u64>,
    pub modified: Option<civil::DateTime>,
    pub taken: Option<civil::DateTime>,
    pub camera: Option<String>,
    pub lens: Option<String>,
    /// Aperture, exposure time, sensitivity and focal length, as many as
    /// it tells.
    pub exposure: Option<String>,
}

/// What the file at `path` says of its picture; nothing of its EXIF data
/// where it has none or it cannot be read.
pub fn read(path: &Path) -> Details {
    let metadata = std::fs::metadata(path).ok();
    let modified = (metadata.as_ref())
        .and_then(|metadata| metadata.modified().ok())
        .and_then(local);
    let mut details = Details {
        bytes: metadata.as_ref().map(std::fs::Metadata::len),
        modified,
        ..Details::default()
    };
    let Ok(file) = File::open(path) else {
        return details;
    };
    let Ok(exif) = Reader::new().read_from_container(&mut BufReader::new(file)) else {
        return details;
    };
    let text = |tag| {
        let field = exif.get_field(tag, In::PRIMARY)?;
        let Value::Ascii(parts) = &field.value else {
            return None;
        };
        let text = String::from_utf8_lossy(parts.first()?);
        let text = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
        (!text.is_empty()).then(|| text.to_owned())
    };
    let rational = |tag| {
        let field = exif.get_field(tag, In::PRIMARY)?;
        match &field.value {
            Value::Rational(values) => values.first().map(|value| (value.num, value.denom)),
            _ => None,
        }
    };
    let whole = |tag| exif.get_field(tag, In::PRIMARY)?.value.get_uint(0);
    details.taken = text(Tag::DateTimeOriginal)
        .or_else(|| text(Tag::DateTime))
        .and_then(|taken| exif_time(&taken));
    details.camera = camera(text(Tag::Make), text(Tag::Model));
    details.lens = text(Tag::LensModel);
    let mut exposure = Vec::new();
    if let Some((num, denom)) = rational(Tag::FNumber).filter(|(_, denom)| *denom > 0) {
        exposure.push(format!("ƒ/{}", trimmed(f64::from(num) / f64::from(denom))));
    }
    if let Some((num, denom)) =
        rational(Tag::ExposureTime).filter(|(num, denom)| *num > 0 && *denom > 0)
    {
        exposure.push(if num >= denom {
            tr!(
                "exposure-seconds",
                value = trimmed(f64::from(num) / f64::from(denom))
            )
        } else {
            tr!(
                "exposure-fraction-seconds",
                value = (f64::from(denom) / f64::from(num)).round()
            )
        });
    }
    if let Some(iso) = whole(Tag::PhotographicSensitivity) {
        exposure.push(tr!("exposure-iso", value = iso));
    }
    if let Some((num, denom)) = rational(Tag::FocalLength).filter(|(_, denom)| *denom > 0) {
        exposure.push(tr!(
            "exposure-focal-length",
            value = trimmed(f64::from(num) / f64::from(denom))
        ));
    }
    details.exposure = (!exposure.is_empty()).then(|| exposure.join(" · "));
    details
}

/// `at` as the clock on the wall shows it here.
fn local(at: SystemTime) -> Option<civil::DateTime> {
    Some(ZonedDateTime::try_from(at).ok()?.datetime())
}

/// An EXIF time, `2024:05:01 13:45:10`.
fn exif_time(text: &str) -> Option<civil::DateTime> {
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<i16>().ok();
    let date = civil::Date::new(number(0..4)?, number(5..7)? as i8, number(8..10)? as i8).ok()?;
    let time = civil::Time::new(
        number(11..13)? as i8,
        number(14..16)? as i8,
        number(17..19).unwrap_or(0) as i8,
        0,
    )
    .ok()?;
    Some(date.to_datetime(time))
}

/// The camera's maker and model, the maker once where the model already
/// starts with it.
fn camera(make: Option<String>, model: Option<String>) -> Option<String> {
    match (make, model) {
        (Some(make), Some(model)) => {
            let first = make.split_whitespace().next().unwrap_or(&make);
            if model.to_lowercase().starts_with(&first.to_lowercase()) {
                Some(model)
            } else {
                Some(format!("{make} {model}"))
            }
        }
        (make, model) => make.or(model),
    }
}

/// `value` with one decimal at most, and none where it is whole.
fn trimmed(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
}

/// A date and time as the session's locale and clock preference write them.
pub fn written(at: civil::DateTime, clock_24h: bool) -> String {
    let clock = if clock_24h {
        Clock::TwentyFourHour
    } else {
        Clock::TwelveHour
    };
    meridian_time::date_time(at, Written::DayMonthYear, clock)
}

/// `bytes` as a size a person reads: kB, MB and GB by powers of 1000.
pub fn size(bytes: u64) -> String {
    if bytes < 1000 {
        return tr!("size-bytes", count = bytes);
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit < 2 {
        value /= 1000.0;
        unit += 1;
    }
    let formatted = trimmed(value);
    match unit {
        0 => tr!("size-kb", value = formatted),
        1 => tr!("size-mb", value = formatted),
        _ => tr!("size-gb", value = formatted),
    }
}

/// `path` with `home` abbreviated to `~` when `path` lies inside it.
pub fn abbreviate_home(path: &Path, home: Option<&Path>) -> String {
    if let Some(home) = home
        && let Ok(rest) = path.strip_prefix(home)
    {
        return if rest.as_os_str().is_empty() {
            "~".to_owned()
        } else {
            format!("~/{}", rest.display())
        };
    }
    path.display().to_string()
}

/// `path` with `$HOME` abbreviated to `~` when it lies inside the home folder.
pub fn folder_display(path: &Path) -> String {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    abbreviate_home(path, home.as_deref())
}

#[cfg(test)]
mod tests;
