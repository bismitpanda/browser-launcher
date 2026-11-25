use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

const ICON_FILE_LIMIT: u64 = 8 * 1024 * 1024;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
const PNG_HEADER_CHUNK: &[u8] = b"IHDR";
pub(crate) const PNG_HEAD: usize = 24;
const ICO_SIGNATURE: [u8; 4] = [0, 0, 1, 0];
const ICNS_MAGIC: &[u8] = b"icns";
const ICNS_HEADER: usize = 8;
const ICNS_ENTRY_HEADER: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconKind {
    Png,
    Svg,
    Ico,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Icon {
    pub kind: IconKind,
    pub bytes: Arc<[u8]>,
}

impl Icon {
    #[must_use]
    pub fn png(bytes: &[u8]) -> Option<Self> {
        bytes.starts_with(&PNG_SIGNATURE).then(|| Self {
            kind: IconKind::Png,
            bytes: bytes.into(),
        })
    }

    #[must_use]
    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
        writer.finish().ok()?;
        Some(Self {
            kind: IconKind::Png,
            bytes: bytes.into(),
        })
    }
}

#[must_use]
pub fn read_image(path: &Path) -> Option<Icon> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "png" => Icon::png(&read_limited(path)?),
        "svg" => Some(Icon {
            kind: IconKind::Svg,
            bytes: read_limited(path)?.into(),
        }),
        "ico" => {
            let bytes = read_limited(path)?;
            bytes.starts_with(&ICO_SIGNATURE).then(|| Icon {
                kind: IconKind::Ico,
                bytes: bytes.into(),
            })
        }
        _ => None,
    }
}

#[must_use]
pub fn read_icns(path: &Path) -> Option<Icon> {
    Icon::png(largest_png(&read_limited(path)?)?)
}

#[must_use]
pub fn largest_png(icns: &[u8]) -> Option<&[u8]> {
    let declared = icns.strip_prefix(ICNS_MAGIC)?.first_chunk::<4>()?;
    let declared = usize::try_from(u32::from_be_bytes(*declared)).ok()?;
    let mut entries = icns.get(..declared)?.get(ICNS_HEADER..)?;
    let mut largest: Option<(u64, &[u8])> = None;
    while let Some((data, rest)) = icns_entry(entries) {
        if let Some(area) = png_area(data)
            && largest.is_none_or(|(most, _)| area > most)
        {
            largest = Some((area, data));
        }
        entries = rest;
    }
    largest.map(|(_, data)| data)
}

fn icns_entry(entries: &[u8]) -> Option<(&[u8], &[u8])> {
    let length = entries.get(4..)?.first_chunk::<4>()?;
    let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
    let (entry, rest) = entries.split_at_checked(length)?;
    Some((entry.get(ICNS_ENTRY_HEADER..)?, rest))
}

fn png_area(data: &[u8]) -> Option<u64> {
    png_size(data).map(|(width, height)| u64::from(width) * u64::from(height))
}

pub(crate) fn png_size(data: &[u8]) -> Option<(u32, u32)> {
    let first_chunk = data.strip_prefix(&PNG_SIGNATURE)?.get(4..)?;
    let size = first_chunk.strip_prefix(PNG_HEADER_CHUNK)?;
    let (width, size) = size.split_first_chunk::<4>()?;
    let height = size.first_chunk::<4>()?;
    Some((u32::from_be_bytes(*width), u32::from_be_bytes(*height)))
}

pub(crate) fn read_limited(path: &Path) -> Option<Vec<u8>> {
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    let mut limited = File::open(path).ok()?.take(ICON_FILE_LIMIT + 1);
    limited.read_to_end(&mut bytes).ok()?;
    (limited.limit() > 0).then_some(bytes)
}
