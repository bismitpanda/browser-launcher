use std::path::PathBuf;

use browser_launcher_core::catalog::{FirefoxPicture, Picture, Profile, ProfileId};
use browser_launcher_core::chromium::{self, ArgbColor, ProfilePicture};
use browser_launcher_core::installed::Command;
use browser_launcher_core::table::Family;
use gpui_kit::Rgba;

use super::{Face, Mark, MarkColours, colour, face};

const PICTURE: [u8; 6] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A];

fn profile(name: &str, picture: Picture) -> Profile {
    Profile {
        id: ProfileId {
            data_dir: PathBuf::from("/srv/wren/.quillmere"),
            selector: "Profile 7".into(),
        },
        source: 2,
        browser: "Quillmere".to_owned(),
        family: Family::Firefox,
        launch: Family::Firefox.launch_arguments(),
        command: Command {
            program: PathBuf::from("/opt/quillmere/quillmere"),
            leading_arguments: Vec::new(),
        },
        name: name.to_owned(),
        account: Some("ossian.vale@larchmere.example".to_owned()),
        account_name: Some("Ossian Vale".to_owned()),
        picture,
        last_used: None,
        browser_order: 4,
        is_managed: true,
    }
}

fn themed(foreground: Option<&str>, background: Option<&str>) -> Profile {
    profile(
        "Saltmarsh Ledger",
        Picture::Firefox(FirefoxPicture {
            avatar: Some("briefcase".to_owned()),
            theme_foreground: foreground.map(str::to_owned),
            theme_background: background.map(str::to_owned),
        }),
    )
}

fn mark_colours(profile: &Profile) -> Option<MarkColours> {
    match face(profile) {
        Face::Mark(mark) => mark.colours,
        Face::Picture(_) => None,
    }
}

const fn opaque(r: f32, g: f32, b: f32) -> Rgba {
    Rgba {
        r: r / 255.0,
        g: g / 255.0,
        b: b / 255.0,
        a: 1.0,
    }
}

#[test]
fn a_chromium_profile_with_a_picture_shows_that_picture() {
    let profile = profile(
        "Harbour Desk",
        Picture::Chromium(ProfilePicture::Png(PICTURE.to_vec())),
    );

    assert_eq!(face(&profile), Face::Picture(&PICTURE));
}

#[test]
fn a_chromium_mark_keeps_the_letter_and_colours_the_catalog_chose() {
    let profile = profile(
        "Harbour Desk",
        Picture::Chromium(ProfilePicture::Mark(chromium::Mark {
            initial: "W".to_owned(),
            fill: ArgbColor(0xFF1A_73E8),
            letter: ArgbColor(0xFFF0_E0D0),
        })),
    );

    assert_eq!(
        face(&profile),
        Face::Mark(Mark {
            letter: "W".to_owned(),
            colours: Some(MarkColours {
                fill: opaque(26.0, 115.0, 232.0),
                letter: opaque(240.0, 224.0, 208.0),
            }),
        })
    );
}

#[test]
fn a_catalog_colour_carries_its_alpha_into_what_is_drawn() {
    assert_eq!(
        colour(ArgbColor(0x8011_2233)),
        Rgba {
            r: 17.0 / 255.0,
            g: 34.0 / 255.0,
            b: 51.0 / 255.0,
            a: 128.0 / 255.0,
        }
    );
}

#[test]
fn a_firefox_profile_is_marked_with_the_first_letter_of_its_name() {
    let Face::Mark(mark) = face(&themed(None, None)) else {
        panic!("a Firefox profile has no picture of its own");
    };

    assert_eq!(mark.letter, "S");
}

#[test]
fn a_firefox_mark_is_filled_with_the_theme_background_and_lettered_in_its_foreground() {
    assert_eq!(
        mark_colours(&themed(Some("#fbfbfe"), Some("#42414d"))),
        Some(MarkColours {
            fill: opaque(66.0, 65.0, 77.0),
            letter: opaque(251.0, 251.0, 254.0),
        })
    );
}

#[test]
fn a_firefox_theme_written_as_rgb_channels_colours_the_mark() {
    assert_eq!(
        mark_colours(&themed(Some("rgb(251, 251, 254)"), Some(" rgb(21,20,26) "))),
        Some(MarkColours {
            fill: opaque(21.0, 20.0, 26.0),
            letter: opaque(251.0, 251.0, 254.0),
        })
    );
}

#[test]
fn a_firefox_theme_written_with_an_alpha_channel_keeps_its_alpha() {
    assert_eq!(
        mark_colours(&themed(Some("#ffffff"), Some("rgba(0, 51, 102, 0.5)"))),
        Some(MarkColours {
            fill: Rgba {
                r: 0.0,
                g: 51.0 / 255.0,
                b: 102.0 / 255.0,
                a: 0.5,
            },
            letter: opaque(255.0, 255.0, 255.0),
        })
    );
}

#[test]
fn a_firefox_profile_without_a_theme_background_takes_the_window_colours() {
    assert_eq!(mark_colours(&themed(Some("#fbfbfe"), None)), None);
}

#[test]
fn a_firefox_profile_without_a_theme_foreground_takes_the_window_colours() {
    assert_eq!(mark_colours(&themed(None, Some("#42414d"))), None);
}

#[test]
fn a_theme_colour_named_by_a_style_variable_takes_the_window_colours() {
    assert_eq!(
        mark_colours(&themed(Some("var(--text-color)"), Some("#42414d"))),
        None
    );
}

#[test]
fn a_theme_channel_above_255_takes_the_window_colours() {
    assert_eq!(
        mark_colours(&themed(Some("#fbfbfe"), Some("rgb(21, 20, 256)"))),
        None
    );
}

#[test]
fn a_theme_alpha_above_one_takes_the_window_colours() {
    assert_eq!(
        mark_colours(&themed(Some("#fbfbfe"), Some("rgba(21, 20, 26, 1.5)"))),
        None
    );
}

#[test]
fn a_theme_colour_with_a_fifth_channel_takes_the_window_colours() {
    assert_eq!(
        mark_colours(&themed(Some("#fbfbfe"), Some("rgba(21, 20, 26, 1, 0)"))),
        None
    );
}

#[test]
fn a_theme_colour_missing_its_closing_parenthesis_takes_the_window_colours() {
    assert_eq!(
        mark_colours(&themed(Some("#fbfbfe"), Some("rgb(21, 20, 26"))),
        None
    );
}
