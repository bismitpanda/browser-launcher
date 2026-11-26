#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use browser_launcher_core::catalog::{Profile, ProfileId};
use browser_launcher_core::icon::{Icon, IconKind, read_image};
use browser_launcher_core::picture::{Drawing, Paint, PictureFile, read_picture};
use gpui_kit::{App, DevicePixels, Pixels, RenderImage, SvgRenderer, SvgSize, Window, size};
use image::imageops::{self, FilterType};
use image::{DynamicImage, Frame, ImageFormat, RgbaImage};

use crate::drawing::{CHROMIUM_LOGO, svg};

#[derive(Default)]
pub struct Images {
    pictures: HashMap<(ProfileId, u32), Option<Arc<RenderImage>>>,
    icons: HashMap<(PathBuf, u32), Option<Arc<RenderImage>>>,
    files: HashMap<(PathBuf, u32), Option<Arc<RenderImage>>>,
    drawings: HashMap<(Drawing, Paint, u32), Option<Arc<RenderImage>>>,
    logos: HashMap<u32, Option<Arc<RenderImage>>>,
    scale: f32,
}

impl Images {
    pub fn clear(&mut self) {
        self.pictures.clear();
        self.icons.clear();
        self.files.clear();
        self.drawings.clear();
        self.logos.clear();
    }

    pub fn forget(&mut self, data_dir: &Path) {
        self.pictures.retain(|(id, _), _| id.data_dir != data_dir);
        self.icons.retain(|(folder, _), _| folder != data_dir);
    }

    pub fn picture(
        &mut self,
        profile: &Profile,
        file: &PictureFile,
        drawn: Pixels,
        window: &Window,
    ) -> Option<Arc<RenderImage>> {
        let side = self.side(drawn, window);
        self.pictures
            .entry((profile.id.clone(), side))
            .or_insert_with(|| raster(&read_picture(file)?, ImageFormat::Png, side))
            .clone()
    }

    pub fn drawing(
        &mut self,
        drawing: Drawing,
        paint: Paint,
        drawn: Pixels,
        window: &Window,
        cx: &App,
    ) -> Option<Arc<RenderImage>> {
        let side = self.side(drawn, window);
        self.drawings
            .entry((drawing, paint, side))
            .or_insert_with(|| {
                let svg = svg(drawing, paint, f32::from(drawn))?;
                rendered(
                    &Icon {
                        kind: IconKind::Svg,
                        bytes: svg.as_bytes().into(),
                    },
                    side,
                    &cx.svg_renderer(),
                )
            })
            .clone()
    }

    pub fn chromium_logo(
        &mut self,
        drawn: Pixels,
        window: &Window,
        cx: &App,
    ) -> Option<Arc<RenderImage>> {
        let side = self.side(drawn, window);
        self.logos
            .entry(side)
            .or_insert_with(|| {
                rendered(
                    &Icon {
                        kind: IconKind::Svg,
                        bytes: CHROMIUM_LOGO.as_bytes().into(),
                    },
                    side,
                    &cx.svg_renderer(),
                )
            })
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
        self.browser_icon(&profile.id.data_dir, icon, drawn, window, cx)
    }

    pub fn browser_icon(
        &mut self,
        data_dir: &Path,
        icon: &Icon,
        drawn: Pixels,
        window: &Window,
        cx: &App,
    ) -> Option<Arc<RenderImage>> {
        let side = self.side(drawn, window);
        self.icons
            .entry((data_dir.to_path_buf(), side))
            .or_insert_with(|| rendered(icon, side, &cx.svg_renderer()))
            .clone()
    }

    pub fn file(
        &mut self,
        path: &Path,
        drawn: Pixels,
        window: &Window,
        cx: &App,
    ) -> Option<Arc<RenderImage>> {
        let side = self.side(drawn, window);
        self.files
            .entry((path.to_path_buf(), side))
            .or_insert_with(|| rendered(&read_image(path)?, side, &cx.svg_renderer()))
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

const PROBE: u32 = 16;

#[must_use]
pub fn decodes(path: &Path, svg: &SvgRenderer) -> bool {
    read_image(path).is_some_and(|icon| rendered(&icon, PROBE, svg).is_some())
}

fn rendered(icon: &Icon, side: u32, svg: &SvgRenderer) -> Option<Arc<RenderImage>> {
    match icon.kind {
        IconKind::Png => raster(&icon.bytes, ImageFormat::Png, side),
        IconKind::Ico => raster(&icon.bytes, ImageFormat::Ico, side),
        IconKind::Svg => {
            let pixels = DevicePixels(i32::try_from(side).ok()?);
            svg.render_parsed(
                &svg.parse_svg(&icon.bytes).ok()?,
                SvgSize::Size(size(pixels, pixels)),
            )
            .ok()
        }
    }
}

fn raster(bytes: &[u8], format: ImageFormat, side: u32) -> Option<Arc<RenderImage>> {
    let decoded = image::load_from_memory_with_format(bytes, format).ok()?;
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
