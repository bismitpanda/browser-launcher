use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::firefox::{FirefoxProfile, resolve_picture};
use browser_launcher_core::picture::{ArgbColor, Drawing, Paint, Picture, PictureFile};
use tempfile::TempDir;

const CUSTOM: &str = "6f1c0e52-9a3b-4d7e-b215-c8f0a4d93e71";

fn profile(
    avatar: Option<&str>,
    foreground: Option<&str>,
    background: Option<&str>,
) -> FirefoxProfile {
    FirefoxProfile {
        name: "Kiln Rota".to_owned(),
        directory: PathBuf::from("/srv/wren/.wolfsbane/Profiles/r5t6y7u8.Kiln"),
        is_default: false,
        avatar: avatar.map(str::to_owned),
        theme_foreground: foreground.map(str::to_owned),
        theme_background: background.map(str::to_owned),
    }
}

fn themed(avatar: Option<&str>) -> FirefoxProfile {
    profile(avatar, Some("rgb(11, 91, 83)"), Some("#D3F2EC"))
}

const MINT: Paint = Paint {
    fill: ArgbColor(0xFFD3_F2EC),
    ink: ArgbColor(0xFF0B_5B53),
};

fn png(side: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, side, side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![0x5A; (side * side * 4) as usize])
        .unwrap();
    writer.finish().unwrap();
    bytes
}

fn custom_avatar_in(browser_dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let avatars = browser_dir.join("Profile Groups").join("avatars");
    fs::create_dir_all(&avatars).unwrap();
    let path = avatars.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn file_of(picture: Picture) -> Option<(PathBuf, Option<Paint>)> {
    match picture {
        Picture::File {
            file: PictureFile { path, .. },
            paint,
        } => Some((path, paint)),
        Picture::Drawing { .. } | Picture::Initials(_) => None,
    }
}

#[test]
fn a_built_in_avatar_is_mozillas_drawing_on_the_profiles_theme_colours() {
    let browser = TempDir::new().unwrap();

    assert_eq!(
        resolve_picture(browser.path(), &themed(Some("paw-print"))),
        Picture::Drawing {
            drawing: Drawing::Firefox("paw-print"),
            paint: Some(MINT),
        }
    );
}

#[test]
fn a_built_in_avatar_without_theme_colours_is_mozillas_drawing_with_no_colour_from_the_browser() {
    let browser = TempDir::new().unwrap();

    assert_eq!(
        resolve_picture(
            browser.path(),
            &profile(Some("star"), None, Some("#D3F2EC"))
        ),
        Picture::Drawing {
            drawing: Drawing::Firefox("star"),
            paint: None,
        }
    );
}

#[test]
fn a_custom_avatar_is_the_picture_firefox_keeps_for_it_with_the_theme_colours_behind_it() {
    let browser = TempDir::new().unwrap();
    let path = custom_avatar_in(browser.path(), CUSTOM, &png(64));

    assert_eq!(
        file_of(resolve_picture(browser.path(), &themed(Some(CUSTOM)))),
        Some((path, Some(MINT)))
    );
}

#[test]
fn an_avatar_name_with_no_drawing_and_no_picture_is_the_initials_on_the_theme_colours() {
    let browser = TempDir::new().unwrap();

    assert_eq!(
        resolve_picture(browser.path(), &themed(Some("lantern"))),
        Picture::Initials(Some(MINT))
    );
}

#[test]
fn a_custom_avatar_past_the_largest_side_is_the_initials_on_the_theme_colours() {
    let browser = TempDir::new().unwrap();
    custom_avatar_in(browser.path(), CUSTOM, &png(1_025));

    assert_eq!(
        resolve_picture(browser.path(), &themed(Some(CUSTOM))),
        Picture::Initials(Some(MINT))
    );
}

#[test]
fn an_avatar_name_that_leaves_the_avatars_folder_is_not_read() {
    let browser = TempDir::new().unwrap();
    let groups = browser.path().join("Profile Groups");
    fs::create_dir_all(groups.join("avatars")).unwrap();
    fs::write(groups.join("escaped.png"), png(64)).unwrap();

    assert_eq!(
        resolve_picture(browser.path(), &themed(Some("../escaped.png"))),
        Picture::Initials(Some(MINT))
    );
}

#[test]
fn a_profile_listed_only_in_the_profile_file_gives_nothing() {
    let browser = TempDir::new().unwrap();

    assert_eq!(
        resolve_picture(browser.path(), &profile(None, None, None)),
        Picture::Initials(None)
    );
}

#[test]
fn a_theme_colour_the_launcher_cannot_read_gives_no_colours() {
    let browser = TempDir::new().unwrap();

    assert_eq!(
        resolve_picture(
            browser.path(),
            &profile(
                Some("lantern"),
                Some("var(--toolbar-color)"),
                Some("#D3F2EC")
            )
        ),
        Picture::Initials(None)
    );
}
