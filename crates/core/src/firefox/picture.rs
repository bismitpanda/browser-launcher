use std::path::{Component, Path};

use crate::firefox::colour::css_colour;
use crate::firefox::profile::FirefoxProfile;
use crate::firefox::profile_groups::PROFILE_GROUPS_DIR;
use crate::picture::{Drawing, Paint, Picture, PictureFile, read_png};

const AVATARS_DIR: &str = "avatars";

pub const STANDARD_AVATARS: [&str; 28] = [
    "barbell",
    "bike",
    "book",
    "briefcase",
    "canvas",
    "craft",
    "default-favicon",
    "diamond",
    "flower",
    "folder",
    "hammer",
    "heart",
    "heart-rate",
    "history",
    "leaf",
    "lightbulb",
    "makeup",
    "message",
    "musical-note",
    "palette",
    "paw-print",
    "plane",
    "present",
    "shopping",
    "soccer",
    "sparkle-single",
    "star",
    "video-game-controller",
];

#[must_use]
pub fn resolve_picture(browser_dir: &Path, profile: &FirefoxProfile) -> Picture {
    let paint = theme_paint(profile);
    let Some(avatar) = profile.avatar.as_deref() else {
        return Picture::Initials(paint);
    };
    if let Some(name) = STANDARD_AVATARS.iter().find(|name| **name == avatar) {
        return Picture::Drawing {
            drawing: Drawing::Firefox(name),
            paint,
        };
    }
    custom_avatar(browser_dir, avatar).map_or(Picture::Initials(paint), |file| Picture::File {
        file,
        paint,
    })
}

fn theme_paint(profile: &FirefoxProfile) -> Option<Paint> {
    Some(Paint {
        fill: css_colour(profile.theme_background.as_deref()?)?,
        ink: css_colour(profile.theme_foreground.as_deref()?)?,
    })
}

fn custom_avatar(browser_dir: &Path, avatar: &str) -> Option<PictureFile> {
    let mut components = Path::new(avatar).components();
    if !matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(_)), None)
    ) {
        return None;
    }
    read_png(
        &browser_dir
            .join(PROFILE_GROUPS_DIR)
            .join(AVATARS_DIR)
            .join(avatar),
    )
}
