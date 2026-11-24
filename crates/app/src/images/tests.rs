use image::{Rgba, RgbaImage};

use super::shrunk;

#[test]
fn a_large_square_picture_is_shrunk_to_the_side_it_is_drawn_at() {
    let large = RgbaImage::from_pixel(960, 960, Rgba([212, 96, 40, 255]));

    let small = shrunk(&large, 36);

    assert_eq!(
        (small.dimensions(), *small.get_pixel(18, 18)),
        ((36, 36), Rgba([212, 96, 40, 255]))
    );
}
