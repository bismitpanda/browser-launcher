#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::{Profile, ProfileId};
use browser_launcher_core::picture::{ArgbColor, Drawing, Paint, Picture, PictureFile};
use gpui_kit::{Hsla, Rgba};

use crate::palette::{Palette, SWATCHES, Swatch};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Avatar<'a> {
    Picture {
        file: &'a PictureFile,
        initials: String,
        colours: Colours,
    },
    Drawing {
        drawing: Drawing,
        colours: Colours,
    },
    Initials {
        letters: String,
        colours: Colours,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colours {
    Browser(Paint),
    Swatch(usize),
}

impl Colours {
    #[must_use]
    pub fn swatch(self, palette: &Palette) -> Swatch {
        match self {
            Self::Browser(paint) => Swatch {
                fill: hsla(paint.fill),
                ink: hsla(paint.ink),
            },
            Self::Swatch(at) => palette.swatches[at],
        }
    }

    #[must_use]
    pub fn paint(self, palette: &Palette) -> Paint {
        match self {
            Self::Browser(paint) => paint,
            Self::Swatch(at) => {
                let Swatch { fill, ink } = palette.swatches[at];
                Paint {
                    fill: argb(fill),
                    ink: argb(ink),
                }
            }
        }
    }
}

fn hsla(colour: ArgbColor) -> Hsla {
    let [alpha, red, green, blue] = colour.0.to_be_bytes().map(|byte| f32::from(byte) / 255.0);
    Rgba {
        r: red,
        g: green,
        b: blue,
        a: alpha,
    }
    .into()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "each channel is clamped to the range of a byte and rounded before the cast"
)]
fn argb(colour: Hsla) -> ArgbColor {
    let Rgba { r, g, b, a } = colour.to_rgb();
    let [alpha, red, green, blue] =
        [a, r, g, b].map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
    ArgbColor(u32::from_be_bytes([alpha, red, green, blue]))
}

#[must_use]
pub fn avatar(profile: &Profile) -> Avatar<'_> {
    let colours = |paint: Option<Paint>| {
        paint.map_or_else(|| Colours::Swatch(swatch(&profile.id)), Colours::Browser)
    };
    match &profile.picture {
        Picture::File { file, paint } => Avatar::Picture {
            file,
            initials: initials(profile.shown_name()),
            colours: colours(*paint),
        },
        Picture::Drawing { drawing, paint } => Avatar::Drawing {
            drawing: *drawing,
            colours: colours(*paint),
        },
        Picture::Initials(paint) => Avatar::Initials {
            letters: initials(profile.shown_name()),
            colours: colours(*paint),
        },
    }
}

#[must_use]
pub fn initials(name: &str) -> String {
    name.split(|letter: char| !letter.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

#[must_use]
pub fn swatch(id: &ProfileId) -> usize {
    let hash = id
        .data_dir
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .chain(&[0])
        .chain(id.selector.as_encoded_bytes())
        .fold(FNV_OFFSET, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
        });
    usize::try_from(hash % SWATCHES as u64).unwrap_or_default()
}
