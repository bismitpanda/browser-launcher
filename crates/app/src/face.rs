#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::{FirefoxPicture, Picture, Profile};
use browser_launcher_core::chromium::{ArgbColor, ProfilePicture, initial};
use gpui_kit::{Rgba, rgba};

#[derive(Debug, Clone, PartialEq)]
pub enum Face<'a> {
    Picture(&'a [u8]),
    Mark(Mark),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub letter: String,
    pub colours: Option<MarkColours>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkColours {
    pub fill: Rgba,
    pub letter: Rgba,
}

#[must_use]
pub fn face(profile: &Profile) -> Face<'_> {
    match &profile.picture {
        Picture::Chromium(ProfilePicture::Png(bytes)) => Face::Picture(bytes),
        Picture::Chromium(ProfilePicture::Mark(mark)) => Face::Mark(Mark {
            letter: mark.initial.clone(),
            colours: Some(MarkColours {
                fill: colour(mark.fill),
                letter: colour(mark.letter),
            }),
        }),
        Picture::Firefox(picture) => Face::Mark(Mark {
            letter: initial(&profile.name),
            colours: theme_colours(picture),
        }),
    }
}

#[must_use]
pub fn colour(argb: ArgbColor) -> Rgba {
    rgba(argb.0.rotate_left(8))
}

fn theme_colours(picture: &FirefoxPicture) -> Option<MarkColours> {
    Some(MarkColours {
        fill: written_colour(picture.theme_background.as_deref()?)?,
        letter: written_colour(picture.theme_foreground.as_deref()?)?,
    })
}

fn written_colour(text: &str) -> Option<Rgba> {
    Rgba::try_from(text)
        .ok()
        .or_else(|| functional_colour(text))
}

fn functional_colour(text: &str) -> Option<Rgba> {
    let rest = text.trim().strip_prefix("rgb")?;
    let channels = rest
        .strip_prefix('a')
        .unwrap_or(rest)
        .strip_prefix('(')?
        .strip_suffix(')')?;
    let mut parts = channels.split(',').map(str::trim);
    let mut channel = || {
        parts
            .next()?
            .parse::<u8>()
            .ok()
            .map(|value| f32::from(value) / 255.0)
    };
    let (r, g, b) = (channel()?, channel()?, channel()?);
    let a = match parts.next() {
        None => 1.0,
        Some(alpha) => alpha
            .parse::<f32>()
            .ok()
            .filter(|alpha| (0.0..=1.0).contains(alpha))?,
    };
    parts.next().is_none().then_some(Rgba { r, g, b, a })
}
