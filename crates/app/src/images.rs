#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use browser_launcher_core::catalog::{Profile, ProfileId};
use browser_launcher_core::icon::IconKind;
use gpui_kit::{App, DevicePixels, Pixels, RenderImage, SvgSize, Window, size};
use image::imageops::{self, FilterType};
use image::{DynamicImage, Frame, ImageFormat, RgbaImage};

#[derive(Default)]
pub struct Images {
    pictures: HashMap<(ProfileId, u32), Option<Arc<RenderImage>>>,
    icons: HashMap<(PathBuf, u32), Option<Arc<RenderImage>>>,
    scale: f32,
}

impl Images {
    pub fn clear(&mut self) {
        self.pictures.clear();
        self.icons.clear();
    }

    pub fn picture(
        &mut self,
        profile: &Profile,
        bytes: &[u8],
        drawn: Pixels,
        window: &Window,
    ) -> Option<Arc<RenderImage>> {
        let side = self.side(drawn, window);
        self.pictures
            .entry((profile.id.clone(), side))
            .or_insert_with(|| raster(bytes, side))
            .clone()
    }

    pub fn icon(
        &mut self,
        profile: &Profile,
        drawn: Pixels,
        window: &Window,
        cx: &App,
    ) -> Option<Arc<RenderImage>> {
        let icon = profile.icon.as_ref()?;
        let side = self.side(drawn, window);
        self.icons
            .entry((profile.id.data_dir.clone(), side))
            .or_insert_with(|| match icon.kind {
                IconKind::Png => raster(&icon.bytes, side),
                IconKind::Svg => {
                    let pixels = DevicePixels(i32::try_from(side).ok()?);
                    cx.svg_renderer()
                        .render_parsed(
                            &cx.svg_renderer().parse_svg(&icon.bytes).ok()?,
                            SvgSize::Size(size(pixels, pixels)),
                        )
                        .ok()
                }
            })
            .clone()
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the side is checked to lie between 1 and u16::MAX before the cast"
    )]
    fn side(&mut self, drawn: Pixels, window: &Window) -> u32 {
        let scale = window.scale_factor();
        if scale.to_bits() != self.scale.to_bits() {
            self.clear();
            self.scale = scale;
        }
        let side = (f32::from(drawn) * scale).ceil();
        if (1.0..=f32::from(u16::MAX)).contains(&side) {
            side as u32
        } else {
            1
        }
    }
}

fn raster(bytes: &[u8], side: u32) -> Option<Arc<RenderImage>> {
    let decoded = image::load_from_memory_with_format(bytes, ImageFormat::Png).ok()?;
    let mut pixels = shrunk(&DynamicImage::into_rgba8(decoded), side);
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([Frame::new(pixels)])))
}

#[must_use]
pub fn shrunk(rgba: &RgbaImage, side: u32) -> RgbaImage {
    if rgba.width() <= side && rgba.height() <= side {
        return rgba.clone();
    }
    let longer = rgba.width().max(rgba.height());
    let fit = |length: u32| (u64::from(length) * u64::from(side)).div_ceil(u64::from(longer));
    let (width, height) = (fit(rgba.width()), fit(rgba.height()));
    let mut weighted = rgba.clone();
    for pixel in weighted.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = u8::try_from(u16::from(*channel) * alpha / 255).unwrap_or(u8::MAX);
        }
    }
    let mut small = imageops::resize(
        &weighted,
        u32::try_from(width).unwrap_or(side),
        u32::try_from(height).unwrap_or(side),
        FilterType::Lanczos3,
    );
    for pixel in small.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            if let Some(straight) = (u16::from(*channel) * 255).checked_div(alpha) {
                *channel = u8::try_from(straight).unwrap_or(u8::MAX);
            }
        }
    }
    small
}
