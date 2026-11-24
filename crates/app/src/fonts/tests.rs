use super::FILES;

const TRUETYPE: [u8; 4] = [0, 1, 0, 0];

#[test]
fn every_embedded_font_is_a_truetype_file() {
    for font in FILES {
        assert!(font.starts_with(&TRUETYPE), "begins {:02x?}", &font[..4]);
    }
}
