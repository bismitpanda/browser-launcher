use super::window_icon;

#[test]
fn the_window_icon_is_the_logo_at_128_pixels_square() {
    let icon = window_icon().unwrap();

    assert_eq!(icon.dimensions(), (128, 128));
}

#[test]
fn the_window_icon_is_the_logo_blue_at_its_centre_left() {
    let icon = window_icon().unwrap();

    assert_eq!(icon.get_pixel(20, 64).0, [0x38, 0xbd, 0xf8, 0xff]);
}
