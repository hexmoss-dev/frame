//! The orientation of a HEIF picture, HEIC or AVIF: its primary item's
//! turn and mirror properties, which apply after any crop. Turning one
//! rewrites the meta box, and the places of items whose bytes follow the
//! box move by as much as it grew.
//!
//! The items that go with the primary, its thumbnails and auxiliary
//! pictures such as its alpha, are turned with it, and EXIF data that
//! agreed with it is changed to agree again.

use std::{io, ops::Range};

use super::{Orientation, Turn, invalid, orientation_of, patched};

/// The brands of a file whose pictures are HEIF items.
const BRANDS: &[&[u8; 4]] = &[
    b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1", b"avif",
];

/// Whether `bytes` are a HEIF file, by the brands its first box names.
pub fn is_heif(bytes: &[u8]) -> bool {
    let Some(ftyp) = boxes(bytes, 0..bytes.len())
        .ok()
        .and_then(|found| found.first().copied())
    else {
        return false;
    };
    // The second word is the minor version, no brand.
    ftyp.kind == *b"ftyp"
        && bytes[ftyp.body..ftyp.end]
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .any(|(at, brand)| at != 1 && BRANDS.contains(&brand))
}

/// The HEIF file `bytes` with `turn` done to its primary picture.
pub fn turned(bytes: &[u8], turn: Turn) -> io::Result<Vec<u8>> {
    let top = boxes(bytes, 0..bytes.len())?;
    // A sequence's tracks are placed by offsets of their own.
    if top.iter().any(|found| found.kind == *b"moov") {
        return Err(invalid("a HEIF picture sequence"));
    }
    let meta = *top
        .iter()
        .find(|found| found.kind == *b"meta")
        .ok_or_else(|| invalid("a HEIF file with no meta box"))?;
    if meta.body + 4 > meta.end {
        return Err(invalid("a HEIF box cut short"));
    }
    let children = boxes(bytes, meta.body + 4..meta.end)?;
    let child = |kind: &[u8; 4]| children.iter().find(|found| found.kind == *kind).copied();
    let primary = primary(
        bytes,
        child(b"pitm").ok_or_else(|| invalid("no primary item"))?,
    )?;
    let references = match child(b"iref") {
        Some(iref) => references(bytes, iref)?,
        None => Vec::new(),
    };
    let locations = match child(b"iloc") {
        Some(iloc) => locations(bytes, iloc)?,
        None => Vec::new(),
    };
    let iprp = child(b"iprp").ok_or_else(|| invalid("no item properties"))?;
    let iprp_children = boxes(bytes, iprp.body..iprp.end)?;
    let ipco = *iprp_children
        .iter()
        .find(|found| found.kind == *b"ipco")
        .ok_or_else(|| invalid("no item properties"))?;
    let [ipma] = iprp_children
        .iter()
        .filter(|found| found.kind == *b"ipma")
        .copied()
        .collect::<Vec<_>>()[..]
    else {
        return Err(invalid("not one item property association box"));
    };

    let mut properties: Vec<Property> = boxes(bytes, ipco.body..ipco.end)?
        .iter()
        .map(|found| Property {
            kind: found.kind,
            first: bytes
                .get(found.body)
                .copied()
                .filter(|_| found.body < found.end),
        })
        .collect();
    let listed = properties.len();
    let mut associations = Associations::read(bytes, ipma)?;
    let before = associations.orientation(primary, &properties);
    let mut items = vec![primary];
    for (kind, from, to) in &references {
        if (kind == b"thmb" || kind == b"auxl") && to.contains(&primary) && !items.contains(from) {
            items.push(*from);
        }
    }
    for id in items {
        let now = associations.orientation(id, &properties).turned(turn);
        associations.set(id, now, &mut properties)?;
    }

    let mut bytes = bytes.to_vec();
    if let Some(exif) = exif_of(&references, primary, child(b"iinf"), &bytes)? {
        let place = locations
            .iter()
            .find(|location| location.id == exif)
            .and_then(|location| location.bytes(child(b"idat")));
        if let Some(tiff) = place.and_then(|range| tiff_in(&bytes, range))
            && orientation_of(&bytes[tiff.clone()]) == before
        {
            patched(&mut bytes[tiff], before.turned(turn).exif());
        }
    }
    let iprp = iprp_written(&bytes, &iprp_children, &properties[listed..], &associations)?;
    let mut meta_body = bytes[meta.body..meta.body + 4].to_vec();
    let mut iloc_at = None;
    for found in &children {
        match &found.kind {
            b"iprp" => meta_body.extend_from_slice(&iprp),
            kind => {
                if kind == b"iloc" {
                    iloc_at = Some((found.start, meta_body.len()));
                }
                meta_body.extend_from_slice(&bytes[found.start..found.end]);
            }
        }
    }
    let mut written = boxed(*b"meta", &meta_body)?;
    let grown = i64::try_from(written.len()).map_err(|_| invalid("a meta box too long"))?
        - i64::try_from(meta.end - meta.start).map_err(|_| invalid("a meta box too long"))?;
    if let Some((was, at)) = iloc_at {
        let header = written.len() - meta_body.len();
        for location in &locations {
            location.moved(&mut written, header + at, was, meta.start..meta.end, grown)?;
        }
    }
    Ok([&bytes[..meta.start], &written, &bytes[meta.end..]].concat())
}

/// The item properties box whose boxes are `children` with `added`
/// put after its properties, and `associations` in place of its own.
fn iprp_written(
    bytes: &[u8],
    children: &[Span],
    added: &[Property],
    associations: &Associations,
) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    for found in children {
        let written = match &found.kind {
            b"ipco" => {
                let mut properties = bytes[found.body..found.end].to_vec();
                for property in added {
                    properties
                        .extend_from_slice(&boxed(property.kind, &[property.first.unwrap_or(0)])?);
                }
                boxed(*b"ipco", &properties)?
            }
            b"ipma" => boxed(*b"ipma", &associations.written()?)?,
            _ => bytes[found.start..found.end].to_vec(),
        };
        body.extend_from_slice(&written);
    }
    boxed(*b"iprp", &body)
}

/// One box: its type, where it starts, where what follows its header
/// starts and where it ends, in the file.
#[derive(Clone, Copy)]
struct Span {
    kind: [u8; 4],
    start: usize,
    body: usize,
    end: usize,
}

/// The boxes in `range` of `bytes`, one after another.
fn boxes(bytes: &[u8], range: Range<usize>) -> io::Result<Vec<Span>> {
    let short = || invalid("a HEIF box cut short");
    let mut found = Vec::new();
    let mut at = range.start;
    while at < range.end {
        let size = number(bytes, at, 4).ok_or_else(short)?;
        let kind = bytes
            .get(at + 4..at + 8)
            .and_then(|kind| kind.try_into().ok())
            .ok_or_else(short)?;
        let (body, size) = match size {
            // Runs to the end.
            0 => (at + 8, (range.end - at) as u64),
            1 => (at + 16, number(bytes, at + 8, 8).ok_or_else(short)?),
            size => (at + 8, size),
        };
        let end = usize::try_from(size)
            .ok()
            .and_then(|size| at.checked_add(size))
            .filter(|&end| body <= end && end <= range.end)
            .ok_or_else(short)?;
        found.push(Span {
            kind,
            start: at,
            body,
            end,
        });
        at = end;
    }
    Ok(found)
}

/// A box of `kind` holding `body`.
fn boxed(kind: [u8; 4], body: &[u8]) -> io::Result<Vec<u8>> {
    let size = u32::try_from(body.len() + 8).map_err(|_| invalid("a HEIF box too long"))?;
    Ok([size.to_be_bytes().as_slice(), &kind, body].concat())
}

/// The big endian number `size` bytes long at `at`.
fn number(bytes: &[u8], at: usize, size: usize) -> Option<u64> {
    let read = bytes.get(at..at.checked_add(size)?)?;
    Some(
        read.iter()
            .fold(0, |number, &byte| number << 8 | u64::from(byte)),
    )
}

/// Writes `value` big endian over the `size` bytes at `at`.
fn put(bytes: &mut [u8], at: usize, size: usize, value: u64) -> io::Result<()> {
    if size > 8 {
        return Err(invalid("an invalid HEIF field size"));
    }
    if size < 8 && value >> (size * 8) != 0 {
        return Err(invalid("an item moved past what its place can say"));
    }
    let field = bytes
        .get_mut(at..at + size)
        .ok_or_else(|| invalid("a HEIF box cut short"))?;
    for (at, byte) in field.iter_mut().rev().enumerate() {
        *byte = (value >> (at * 8)) as u8;
    }
    Ok(())
}

/// Reads through a box's body from `at`.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    end: usize,
}

impl<'a> Reader<'a> {
    fn of(bytes: &'a [u8], found: Span) -> Self {
        Self {
            bytes,
            at: found.body,
            end: found.end,
        }
    }

    fn number(&mut self, size: usize) -> io::Result<u64> {
        let read = number(self.bytes, self.at, size)
            .filter(|_| self.at + size <= self.end)
            .ok_or_else(|| invalid("a HEIF box cut short"))?;
        self.at += size;
        Ok(read)
    }

    fn u8(&mut self) -> io::Result<u8> {
        self.number(1).map(|read| read as u8)
    }

    fn u16(&mut self) -> io::Result<u16> {
        self.number(2).map(|read| read as u16)
    }

    fn u32(&mut self) -> io::Result<u32> {
        self.number(4).map(|read| read as u32)
    }

    /// An item's ID: two bytes in a box of version 0, else four.
    fn id(&mut self, version: u8) -> io::Result<u32> {
        if version == 0 {
            self.u16().map(u32::from)
        } else {
            self.u32()
        }
    }

    /// A full box's version and flags.
    fn full(&mut self) -> io::Result<(u8, u32)> {
        let word = self.u32()?;
        Ok(((word >> 24) as u8, word & 0x00FF_FFFF))
    }
}

fn primary(bytes: &[u8], pitm: Span) -> io::Result<u32> {
    let mut reader = Reader::of(bytes, pitm);
    let (version, _) = reader.full()?;
    reader.id(version)
}

/// A reference: its type, the item it is from and those it is to.
type Reference = ([u8; 4], u32, Vec<u32>);

fn references(bytes: &[u8], iref: Span) -> io::Result<Vec<Reference>> {
    let mut reader = Reader::of(bytes, iref);
    let (version, _) = reader.full()?;
    let mut found = Vec::new();
    for reference in boxes(bytes, reader.at..iref.end)? {
        let mut reader = Reader::of(bytes, reference);
        let from = reader.id(version)?;
        let to = (0..reader.u16()?)
            .map(|_| reader.id(version))
            .collect::<io::Result<_>>()?;
        found.push((reference.kind, from, to));
    }
    Ok(found)
}

/// The EXIF item that describes `primary`, if there is one.
fn exif_of(
    references: &[Reference],
    primary: u32,
    iinf: Option<Span>,
    bytes: &[u8],
) -> io::Result<Option<u32>> {
    let Some(iinf) = iinf else {
        return Ok(None);
    };
    let mut reader = Reader::of(bytes, iinf);
    let (version, _) = reader.full()?;
    if version == 0 {
        reader.u16()?;
    } else {
        reader.u32()?;
    }
    let mut exif = Vec::new();
    for info in boxes(bytes, reader.at..iinf.end)? {
        let mut reader = Reader::of(bytes, info);
        let (version, _) = reader.full()?;
        if info.kind != *b"infe" || version < 2 {
            continue;
        }
        let id = if version == 2 {
            u32::from(reader.u16()?)
        } else {
            reader.u32()?
        };
        reader.u16()?;
        if reader.u32()?.to_be_bytes() == *b"Exif" {
            exif.push(id);
        }
    }
    Ok(references
        .iter()
        .find(|(kind, from, to)| kind == b"cdsc" && exif.contains(from) && to.contains(&primary))
        .map(|(_, from, _)| *from))
}

/// Where the TIFF data of the EXIF item whose bytes are `range` starts
/// and ends: after the offset it starts with, and as far again as it says.
fn tiff_in(bytes: &[u8], range: Range<usize>) -> Option<Range<usize>> {
    let skipped = usize::try_from(number(bytes, range.start, 4)?).ok()?;
    let start = range.start.checked_add(4)?.checked_add(skipped)?;
    (start < range.end && range.end <= bytes.len()).then_some(start..range.end)
}

/// A field of an item's place in the item location box: where it is in
/// the file, how many bytes it takes, and what it says.
#[derive(Clone, Copy)]
struct Field {
    at: usize,
    size: usize,
    value: u64,
}

/// Where an item's bytes are.
struct Location {
    id: u32,
    /// In the file itself, not the meta box's own data or another item's.
    in_file: bool,
    in_meta: bool,
    base: Field,
    /// Each extent's offset from the base, and its length.
    extents: Vec<(Field, u64)>,
}

fn locations(bytes: &[u8], iloc: Span) -> io::Result<Vec<Location>> {
    let mut reader = Reader::of(bytes, iloc);
    let (version, _) = reader.full()?;
    let sizes = reader.u16()?;
    let nibble = |shift: u16| usize::from(sizes >> shift & 0xF);
    let (offset_size, length_size, base_size) = (nibble(12), nibble(8), nibble(4));
    let index_size = if version == 0 { 0 } else { nibble(0) };
    if [offset_size, length_size, base_size, index_size]
        .into_iter()
        .any(|size| !matches!(size, 0 | 4 | 8))
    {
        return Err(invalid("an invalid HEIF field size"));
    }
    let count = if version < 2 {
        u32::from(reader.u16()?)
    } else {
        reader.u32()?
    };
    let field = |reader: &mut Reader<'_>, size: usize| {
        let at = reader.at;
        reader.number(size).map(|value| Field { at, size, value })
    };
    let mut found = Vec::new();
    for _ in 0..count {
        let id = if version < 2 {
            u32::from(reader.u16()?)
        } else {
            reader.u32()?
        };
        let method = if version == 0 { 0 } else { reader.u16()? & 0xF };
        let reference = reader.u16()?;
        let base = field(&mut reader, base_size)?;
        let mut extents = Vec::new();
        for _ in 0..reader.u16()? {
            reader.number(index_size)?;
            let offset = field(&mut reader, offset_size)?;
            extents.push((offset, reader.number(length_size)?));
        }
        found.push(Location {
            id,
            in_file: method == 0 && reference == 0,
            in_meta: method == 1,
            base,
            extents,
        });
    }
    Ok(found)
}

impl Location {
    /// Its bytes in the file, where they are one extent in the file or in
    /// `idat`, the meta box's own data.
    fn bytes(&self, idat: Option<Span>) -> Option<Range<usize>> {
        let [(offset, length)] = self.extents[..] else {
            return None;
        };
        let from = if self.in_meta {
            idat?.body as u64
        } else if self.in_file {
            0
        } else {
            return None;
        };
        let start = usize::try_from(
            from.checked_add(self.base.value)?
                .checked_add(offset.value)?,
        )
        .ok()?;
        Some(start..start.checked_add(usize::try_from(length).ok()?)?)
    }

    /// Moves it by `grown` in `written`, the meta box written again with
    /// the item location box that was at `was` in the file at `at`, where
    /// its bytes follow `meta`, the meta box that was.
    fn moved(
        &self,
        written: &mut [u8],
        at: usize,
        was: usize,
        meta: Range<usize>,
        grown: i64,
    ) -> io::Result<()> {
        if !self.in_file || grown == 0 {
            return Ok(());
        }
        let place = |offset: Field| self.base.value.saturating_add(offset.value);
        if (self.extents.iter()).any(|&(offset, _)| meta.contains(&(place(offset) as usize))) {
            return Err(invalid("an item whose bytes are in the meta box"));
        }
        let mut put_moved = |field: Field| {
            let value = field
                .value
                .checked_add_signed(grown)
                .ok_or_else(|| invalid("an item moved before the file's start"))?;
            if field.size == 0 {
                return Err(invalid("an item moved past what its place can say"));
            }
            put(written, at + field.at - was, field.size, value)
        };
        let after = meta.end as u64;
        if self.base.size > 0 && self.base.value >= after {
            return put_moved(self.base);
        }
        for &(offset, _) in &self.extents {
            if place(offset) >= after {
                put_moved(offset)?;
            }
        }
        Ok(())
    }
}

/// An item property: its type, and the first byte of its body, which is
/// all a turn or a mirror holds.
struct Property {
    kind: [u8; 4],
    first: Option<u8>,
}

/// Each item's properties, as one-based places among them, each marked
/// whether a reader has to know it to show the item.
struct Associations {
    version: u8,
    flags: u32,
    items: Vec<(u32, Vec<(bool, u16)>)>,
}

impl Associations {
    fn read(bytes: &[u8], ipma: Span) -> io::Result<Self> {
        let mut reader = Reader::of(bytes, ipma);
        let (version, flags) = reader.full()?;
        let mut items = Vec::new();
        for _ in 0..reader.u32()? {
            let id = reader.id(version)?;
            let mut places = Vec::new();
            for _ in 0..reader.u8()? {
                places.push(if flags & 1 == 0 {
                    let read = reader.u8()?;
                    (read & 0x80 != 0, u16::from(read & 0x7F))
                } else {
                    let read = reader.u16()?;
                    (read & 0x8000 != 0, read & 0x7FFF)
                });
            }
            items.push((id, places));
        }
        Ok(Self {
            version,
            flags,
            items,
        })
    }

    fn written(&self) -> io::Result<Vec<u8>> {
        let wide = self.flags & 1 != 0
            || (self.items.iter()).any(|(_, places)| places.iter().any(|&(_, place)| place > 0x7F));
        let flags = self.flags | u32::from(wide);
        let mut written = (u32::from(self.version) << 24 | flags)
            .to_be_bytes()
            .to_vec();
        let count = u32::try_from(self.items.len()).map_err(|_| invalid("too many items"))?;
        written.extend_from_slice(&count.to_be_bytes());
        for (id, places) in &self.items {
            if self.version == 0 {
                let id = u16::try_from(*id).map_err(|_| invalid("an item ID too large"))?;
                written.extend_from_slice(&id.to_be_bytes());
            } else {
                written.extend_from_slice(&id.to_be_bytes());
            }
            let count = u8::try_from(places.len())
                .map_err(|_| invalid("an item with too many properties"))?;
            written.push(count);
            for &(essential, place) in places {
                if place > 0x7FFF {
                    return Err(invalid("too many item properties"));
                }
                if wide {
                    written.extend_from_slice(&(u16::from(essential) << 15 | place).to_be_bytes());
                } else {
                    written.push(u8::from(essential) << 7 | place as u8);
                }
            }
        }
        Ok(written)
    }

    /// How item `id` shows, by its turns and mirrors in the order they
    /// apply: a turn anticlockwise, a mirror top to bottom by axis 0,
    /// else left to right.
    fn orientation(&self, id: u32, properties: &[Property]) -> Orientation {
        let places = self.items.iter().find(|(item, _)| *item == id);
        let mut now = Orientation::UPRIGHT;
        for &(_, place) in places.into_iter().flat_map(|(_, places)| places) {
            let Some(property) = properties.get(usize::from(place).wrapping_sub(1)) else {
                continue;
            };
            let first = property.first.unwrap_or(0);
            match &property.kind {
                b"irot" => {
                    for _ in 0..first & 3 {
                        now = now.turned(Turn::Anticlockwise);
                    }
                }
                b"imir" if first & 1 == 0 => now = now.turned(Turn::Vertically),
                b"imir" => now = now.turned(Turn::Horizontally),
                _ => {}
            }
        }
        now
    }

    /// Makes item `id` show as `orientation`: its turns and mirrors left
    /// out, and in their place, after its other properties, a turn
    /// anticlockwise then a mirror left to right. Properties are reused
    /// where one says the same, else added to `properties`.
    fn set(
        &mut self,
        id: u32,
        orientation: Orientation,
        properties: &mut Vec<Property>,
    ) -> io::Result<()> {
        let at = if let Some(at) = self.items.iter().position(|(item, _)| *item == id) {
            at
        } else {
            self.items.push((id, Vec::new()));
            self.items.len() - 1
        };
        let changes = |place: u16| {
            properties
                .get(usize::from(place).wrapping_sub(1))
                .is_some_and(|property| matches!(&property.kind, b"irot" | b"imir"))
        };
        self.items[at].1.retain(|&(_, place)| !changes(place));
        // Mirroring first and then turning clockwise is turning as far
        // anticlockwise and then mirroring.
        let quarters = orientation.quarters % 4;
        let (turn, mirrored) = if orientation.mirrored {
            (quarters, true)
        } else {
            ((4 - quarters) % 4, false)
        };
        let wanted = [(*b"irot", turn, turn != 0), (*b"imir", 1, mirrored)];
        for (kind, value, needed) in wanted {
            if !needed {
                continue;
            }
            let mask = if kind == *b"irot" { 3 } else { 1 };
            let found = properties.iter().position(|property| {
                property.kind == kind && property.first.is_some_and(|first| first & mask == value)
            });
            let place = found.unwrap_or_else(|| {
                properties.push(Property {
                    kind,
                    first: Some(value),
                });
                properties.len() - 1
            });
            let place =
                u16::try_from(place + 1).map_err(|_| invalid("too many item properties"))?;
            self.items[at].1.push((true, place));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, path::Path};

    use super::{
        Associations, Orientation, Property, Turn, boxes, exif_of, locations, orientation_of,
        primary, references, tiff_in, turned,
    };

    fn picture(name: &str) -> Vec<u8> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures");
        std::fs::read(path.join(name)).unwrap()
    }

    /// What a HEIF file says: its primary item, how each item shows, its
    /// EXIF orientation and each item's bytes but its EXIF data's.
    struct Said {
        primary: u32,
        shown: HashMap<u32, Orientation>,
        exif: Option<Orientation>,
        items: HashMap<u32, Vec<u8>>,
    }

    fn said(bytes: &[u8]) -> Said {
        let top = boxes(bytes, 0..bytes.len()).unwrap();
        let meta = *top.iter().find(|found| found.kind == *b"meta").unwrap();
        let children = boxes(bytes, meta.body + 4..meta.end).unwrap();
        let child = |kind: &[u8; 4]| children.iter().find(|found| found.kind == *kind).copied();
        let primary = primary(bytes, child(b"pitm").unwrap()).unwrap();
        let references = references(bytes, child(b"iref").unwrap()).unwrap();
        let locations = locations(bytes, child(b"iloc").unwrap()).unwrap();
        let iprp = child(b"iprp").unwrap();
        let iprp_children = boxes(bytes, iprp.body..iprp.end).unwrap();
        let ipco = iprp_children
            .iter()
            .find(|found| found.kind == *b"ipco")
            .unwrap();
        let ipma = iprp_children
            .iter()
            .find(|found| found.kind == *b"ipma")
            .unwrap();
        let properties: Vec<Property> = boxes(bytes, ipco.body..ipco.end)
            .unwrap()
            .iter()
            .map(|found| Property {
                kind: found.kind,
                first: bytes.get(found.body).copied(),
            })
            .collect();
        let associations = Associations::read(bytes, *ipma).unwrap();
        let shown = (associations.items.iter())
            .map(|(id, _)| (*id, associations.orientation(*id, &properties)))
            .collect();
        let exif_item = exif_of(&references, primary, child(b"iinf"), bytes).unwrap();
        let exif = exif_item
            .and_then(|exif| locations.iter().find(|location| location.id == exif))
            .and_then(|location| location.bytes(child(b"idat")))
            .and_then(|range| tiff_in(bytes, range))
            .map(|tiff| orientation_of(&bytes[tiff]));
        let items = (locations.iter())
            .filter(|location| location.in_file && Some(location.id) != exif_item)
            .map(|location| {
                let item = location.extents.iter().flat_map(|&(offset, length)| {
                    let start = (location.base.value + offset.value) as usize;
                    let end = if length == 0 {
                        bytes.len()
                    } else {
                        start + length as usize
                    };
                    bytes[start..end].iter().copied()
                });
                (location.id, item.collect())
            })
            .collect();
        Said {
            primary,
            shown,
            exif,
            items,
        }
    }

    #[test]
    fn a_heif_picture_and_what_goes_with_it_are_turned_and_its_items_stay_whole() {
        let turns = [
            Turn::Clockwise,
            Turn::Horizontally,
            Turn::Clockwise,
            Turn::Vertically,
            Turn::Anticlockwise,
            Turn::Clockwise,
        ];
        for name in ["quarters.heic", "quarters.avif", "half-clear.avif"] {
            let upright = picture(name);
            let first = said(&upright);
            assert!(first.shown.len() > 1, "{name}: a thumbnail or an alpha");
            let mut bytes = upright.clone();
            let mut wanted = Orientation::UPRIGHT;
            for turn in turns {
                bytes = turned(&bytes, turn).unwrap();
                wanted = wanted.turned(turn);
                let now = said(&bytes);
                assert_eq!(now.primary, first.primary);
                for (id, shown) in &now.shown {
                    assert_eq!(*shown, wanted, "{name}: item {id} after {turn:?}");
                }
                if first.exif.is_some() {
                    assert_eq!(now.exif, Some(wanted), "{name}: EXIF after {turn:?}");
                }
                assert!(
                    now.items == first.items,
                    "{name}: items moved after {turn:?}"
                );
            }
        }
    }

    #[test]
    fn turning_a_heif_picture_round_and_round_adds_nothing_more() {
        let mut bytes = picture("quarters.heic");
        let mut lengths = Vec::new();
        for _ in 0..3 {
            for _ in 0..4 {
                bytes = turned(&bytes, Turn::Clockwise).unwrap();
            }
            lengths.push(bytes.len());
        }
        assert_eq!(lengths[0], lengths[2], "{lengths:?}");
    }

    #[test]
    fn iloc_rejects_invalid_field_sizes_and_overflowing_extents() {
        let overflow_location = super::Location {
            id: 1,
            in_file: true,
            in_meta: false,
            base: super::Field {
                at: 0,
                size: 8,
                value: u64::MAX,
            },
            extents: vec![(
                super::Field {
                    at: 8,
                    size: 8,
                    value: 1,
                },
                16,
            )],
        };
        assert_eq!(overflow_location.bytes(None), None);

        let mut buf = [0u8; 16];
        assert!(super::put(&mut buf, 0, 12, 42).is_err());

        // iloc v0 with offset_size=12 (invalid > 8) and 0 items.
        let iloc_body = [0, 0, 0, 0, 0xC0, 0x00, 0x00, 0x00];
        let iloc = super::boxed(*b"iloc", &iloc_body).unwrap();
        let span = super::boxes(&iloc, 0..iloc.len()).unwrap()[0];
        assert!(locations(&iloc, span).is_err());
    }
}
