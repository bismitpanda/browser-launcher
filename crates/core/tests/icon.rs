use std::fs;
use std::io::Cursor;

use browser_launcher_core::icon::{Icon, IconKind, largest_png, read_icns, read_image};
use proptest::collection::vec;
use proptest::prelude::*;
use tempfile::TempDir;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_2000_SIGNATURE: &[u8] = b"\0\0\0\x0cjP  \r\n\x87\n";

fn png_data(width: u32, height: u32, label: &str) -> Vec<u8> {
    [
        PNG_SIGNATURE,
        &13_u32.to_be_bytes(),
        b"IHDR",
        &width.to_be_bytes(),
        &height.to_be_bytes(),
        label.as_bytes(),
    ]
    .concat()
}

fn entry(kind: &str, data: &[u8]) -> Vec<u8> {
    let length = u32::try_from(data.len() + 8).unwrap();
    [kind.as_bytes(), &length.to_be_bytes(), data].concat()
}

fn icns(entries: &[Vec<u8>]) -> Vec<u8> {
    let body = entries.concat();
    let length = u32::try_from(body.len() + 8).unwrap();
    [b"icns".as_slice(), &length.to_be_bytes(), &body].concat()
}

#[test]
fn the_png_entry_with_the_most_pixels_is_the_icon_whatever_its_entry_type() {
    let bytes = icns(&[
        entry("wren", &png_data(16, 16, "wren")),
        entry("kite", &png_data(512, 512, "kite")),
        entry("fern", &png_data(128, 128, "fern")),
    ]);

    assert_eq!(
        largest_png(&bytes),
        Some(png_data(512, 512, "kite").as_slice())
    );
}

#[test]
fn an_entrys_size_is_read_from_its_png_header_and_not_from_its_length() {
    let bytes = icns(&[
        entry("wren", &png_data(64, 64, &"long label ".repeat(40))),
        entry("kite", &png_data(256, 256, "k")),
    ]);

    assert_eq!(
        largest_png(&bytes),
        Some(png_data(256, 256, "k").as_slice())
    );
}

#[test]
fn an_entrys_pixels_are_its_width_times_its_height() {
    let bytes = icns(&[
        entry("wren", &png_data(100, 20, "wide")),
        entry("kite", &png_data(60, 60, "square")),
        entry("fern", &png_data(20, 100, "tall")),
    ]);

    assert_eq!(
        largest_png(&bytes),
        Some(png_data(60, 60, "square").as_slice())
    );
}

#[test]
fn an_entry_past_the_declared_total_length_is_passed_over() {
    let first = entry("wren", &png_data(32, 32, "wren"));
    let declared = u32::try_from(first.len() + 8).unwrap();
    let bytes = [
        b"icns".as_slice(),
        &declared.to_be_bytes(),
        &first,
        &entry("kite", &png_data(512, 512, "kite")),
    ]
    .concat();

    assert_eq!(
        largest_png(&bytes),
        Some(png_data(32, 32, "wren").as_slice())
    );
}

#[test]
fn a_declared_total_length_past_the_end_of_the_bytes_holds_no_icon() {
    let first = entry("wren", &png_data(32, 32, "wren"));
    let declared = u32::try_from(first.len() + 9).unwrap();
    let bytes = [b"icns".as_slice(), &declared.to_be_bytes(), &first].concat();

    assert_eq!(largest_png(&bytes), None);
}

#[test]
fn of_two_entries_of_one_size_the_first_is_the_icon() {
    let bytes = icns(&[
        entry("wren", &png_data(128, 128, "wren")),
        entry("kite", &png_data(128, 128, "kite")),
    ]);

    assert_eq!(
        largest_png(&bytes),
        Some(png_data(128, 128, "wren").as_slice())
    );
}

#[test]
fn an_entry_that_is_not_png_data_is_passed_over() {
    let bytes = icns(&[
        entry("wren", &png_data(32, 32, "wren")),
        entry("kite", &[JPEG_2000_SIGNATURE, &[0x5a; 4096]].concat()),
    ]);

    assert_eq!(
        largest_png(&bytes),
        Some(png_data(32, 32, "wren").as_slice())
    );
}

#[test]
fn an_entry_with_the_png_signature_but_no_header_chunk_first_is_passed_over() {
    let headless = [
        PNG_SIGNATURE,
        &13_u32.to_be_bytes(),
        b"IDAT",
        &4096_u32.to_be_bytes(),
        &4096_u32.to_be_bytes(),
    ]
    .concat();
    let bytes = icns(&[
        entry("wren", &png_data(32, 32, "wren")),
        entry("kite", &headless),
    ]);

    assert_eq!(
        largest_png(&bytes),
        Some(png_data(32, 32, "wren").as_slice())
    );
}

#[test]
fn a_truncated_last_entry_is_passed_over() {
    let complete = entry("wren", &png_data(32, 32, "wren"));
    let truncated = entry("kite", &png_data(1024, 1024, &"kite".repeat(64)));
    let bytes = icns(&[complete, truncated[..64].to_vec()]);

    assert_eq!(
        largest_png(&bytes),
        Some(png_data(32, 32, "wren").as_slice())
    );
}

#[test]
fn an_entry_declaring_a_length_shorter_than_its_own_header_ends_the_list() {
    let short = [b"wren".as_slice(), &4_u32.to_be_bytes()].concat();
    let bytes = icns(&[short, entry("kite", &png_data(32, 32, "kite"))]);

    assert_eq!(largest_png(&bytes), None);
}

#[test]
fn bytes_without_the_icns_magic_hold_no_icon() {
    let mut bytes = icns(&[entry("kite", &png_data(32, 32, "kite"))]);
    bytes[3] = b'z';

    assert_eq!(largest_png(&bytes), None);
}

#[test]
fn an_icns_file_gives_its_largest_png_entry_as_its_icon() {
    let root = TempDir::new().unwrap();
    let file = root.path().join("Wrenfield.icns");
    fs::write(
        &file,
        icns(&[
            entry("wren", &png_data(16, 16, "wren")),
            entry("kite", &png_data(512, 512, "kite")),
        ]),
    )
    .unwrap();

    assert_eq!(
        read_icns(&file),
        Some(Icon {
            kind: IconKind::Png,
            bytes: png_data(512, 512, "kite").into(),
        })
    );
}

#[test]
fn rgba_pixels_become_a_png_holding_those_pixels() {
    let pixels = [0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0];

    let icon = Icon::from_rgba(2, 1, &pixels).unwrap();

    let mut reader = png::Decoder::new(Cursor::new(icon.bytes.to_vec()))
        .read_info()
        .unwrap();
    let mut decoded = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut decoded).unwrap();
    assert_eq!(
        (
            icon.kind,
            frame.width,
            frame.height,
            frame.color_type,
            &decoded[..frame.buffer_size()]
        ),
        (
            IconKind::Png,
            2,
            1,
            png::ColorType::Rgba,
            [0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0].as_slice()
        )
    );
}

#[test]
fn rgba_pixels_too_few_for_the_size_make_no_icon() {
    let icon = Icon::from_rgba(2, 2, &[0x12, 0x34, 0x56, 0x78]);

    assert_eq!(icon, None);
}

fn any_entry() -> impl Strategy<Value = Vec<u8>> {
    (
        any::<[u8; 4]>(),
        any::<bool>(),
        any::<u32>(),
        any::<u32>(),
        vec(any::<u8>(), 0..64),
        -12_i64..12,
    )
        .prop_map(|(kind, is_png, width, height, tail, skew)| {
            let data = if is_png {
                [
                    PNG_SIGNATURE,
                    &13_u32.to_be_bytes(),
                    b"IHDR",
                    &width.to_be_bytes(),
                    &height.to_be_bytes(),
                    &tail,
                ]
                .concat()
            } else {
                tail
            };
            let length = i64::try_from(data.len() + 8).unwrap() + skew;
            let length = u32::try_from(length.max(0)).unwrap();
            [kind.as_slice(), &length.to_be_bytes(), &data].concat()
        })
}

proptest! {
    #[test]
    fn arbitrary_bytes_never_yield_anything_but_png_data(bytes in vec(any::<u8>(), 0..1024)) {
        let found = largest_png(&bytes);

        prop_assert!(found.is_none_or(|data| data.starts_with(PNG_SIGNATURE)));
    }

    #[test]
    fn an_icns_list_of_arbitrary_entries_never_yields_anything_but_png_data(
        entries in vec(any_entry(), 0..8)
    ) {
        let bytes = icns(&entries);

        let found = largest_png(&bytes);

        prop_assert!(found.is_none_or(|data| data.starts_with(PNG_SIGNATURE)));
    }
}

fn file_with(name: &str, bytes: &[u8]) -> (TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    fs::write(&path, bytes).unwrap();
    (dir, path)
}

#[test]
fn an_ico_file_is_read_as_an_ico_icon() {
    let bytes = [0, 0, 1, 0, 1, 0, 16, 16, 0, 0, 1, 0, 32, 0];
    let (_dir, path) = file_with("Kestrel Mark.ico", &bytes);

    assert_eq!(
        read_image(&path),
        Some(Icon {
            kind: IconKind::Ico,
            bytes: bytes.as_slice().into(),
        })
    );
}

#[test]
fn a_file_named_ico_without_the_ico_signature_is_no_icon() {
    let (_dir, path) = file_with("Kestrel Mark.ico", PNG_SIGNATURE);

    assert_eq!(read_image(&path), None);
}

#[test]
fn an_extension_in_capitals_is_read_as_its_format() {
    let bytes = png_data(48, 48, "Kestrel");
    let (_dir, path) = file_with("Kestrel Mark.PNG", &bytes);

    assert_eq!(read_image(&path).map(|icon| icon.kind), Some(IconKind::Png));
}
