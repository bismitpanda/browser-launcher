use super::window_icon;

#[test]
fn the_window_icon_is_the_logo_at_128_pixels_square() {
    let icon = window_icon().unwrap();

    assert_eq!(icon.dimensions(), (128, 128));
}
