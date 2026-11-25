#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::{Picture, Profile, ProfileId};
use browser_launcher_core::chromium::{PictureFile, ProfilePicture};

use crate::palette::SWATCHES;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Avatar<'a> {
    Picture(&'a PictureFile),
    Initials { letters: String, swatch: usize },
}

#[must_use]
pub fn avatar(profile: &Profile) -> Avatar<'_> {
    match &profile.picture {
        Picture::Chromium(ProfilePicture::Png(file)) => Avatar::Picture(file),
        Picture::Chromium(ProfilePicture::Mark(_)) | Picture::Firefox(_) => Avatar::Initials {
            letters: initials(&profile.name),
            swatch: swatch(&profile.id),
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
