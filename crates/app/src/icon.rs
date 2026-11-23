#[cfg(test)]
mod tests;

use image::{DynamicImage, ImageError, ImageFormat, RgbaImage};

const WINDOW_ICON: &[u8] = include_bytes!("../../../brand/icons/128.png");

pub fn window_icon() -> Result<RgbaImage, ImageError> {
    image::load_from_memory_with_format(WINDOW_ICON, ImageFormat::Png).map(DynamicImage::into_rgba8)
}
