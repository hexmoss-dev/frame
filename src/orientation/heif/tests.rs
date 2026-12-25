use std::{collections::HashMap, path::Path};

use super::{
    Associations, Orientation, Property, Turn, boxes, exif_of, locations, orientation_of, primary,
    references, tiff_in, turned,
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
