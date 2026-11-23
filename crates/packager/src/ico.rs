pub const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

#[must_use]
pub fn ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let count = u16::try_from(images.len()).unwrap_or(u16::MAX);
    let mut header = vec![0, 0, 1, 0];
    header.extend(count.to_le_bytes());
    let mut offset = 6 + 16 * u32::from(count);
    let mut entries = Vec::new();
    let mut data = Vec::new();
    for (size, png) in images {
        let side = u8::try_from(*size).unwrap_or(0);
        let length = u32::try_from(png.len()).unwrap_or(u32::MAX);
        entries.extend([side, side, 0, 0]);
        entries.extend(1u16.to_le_bytes());
        entries.extend(32u16.to_le_bytes());
        entries.extend(length.to_le_bytes());
        entries.extend(offset.to_le_bytes());
        offset += length;
        data.extend_from_slice(png);
    }
    [header, entries, data].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_u32(bytes: &[u8], at: usize) -> usize {
        usize::try_from(u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())).unwrap()
    }

    #[test]
    fn each_icon_entry_points_at_its_own_image() {
        let images = vec![(16, vec![1u8; 10]), (256, vec![2u8; 30])];
        let file = ico(&images);
        assert_eq!(&file[..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(file[6], 16);
        assert_eq!(file[6 + 16], 0);
        for (index, (_, png)) in images.iter().enumerate() {
            let entry = 6 + 16 * index;
            let length = read_u32(&file, entry + 8);
            let offset = read_u32(&file, entry + 12);
            assert_eq!(&file[offset..offset + length], png.as_slice());
        }
    }

    #[test]
    fn every_icon_image_is_a_rendered_size() {
        for size in ICO_SIZES {
            assert!(crate::app::ICON_SIZES.contains(&size), "{size}");
        }
    }
}
