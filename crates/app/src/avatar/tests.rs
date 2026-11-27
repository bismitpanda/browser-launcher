use std::path::PathBuf;

use browser_launcher_core::picture::{ArgbColor, Drawing, Paint, Picture, PictureFile};
use proptest::prelude::*;

use super::{Avatar, Colours, argb, avatar, hsla, initials, swatch};
use crate::fixture::profile;
use crate::palette::light;

#[test]
fn initials_are_the_first_letters_of_the_first_two_words() {
    for (name, expected) in [
        ("Work", "W"),
        ("Client: Tessel", "CT"),
        ("Testing a second time", "TA"),
        ("Überprüfung", "Ü"),
        ("mary-jane watson", "MJ"),
        ("  ", ""),
    ] {
        assert_eq!(initials(name), expected, "for {name:?}");
    }
}

const HEATH: Paint = Paint {
    fill: ArgbColor(0xFFE5_E1FF),
    ink: ArgbColor(0xFF3D_2E8C),
};

#[test]
fn a_picture_the_browser_keeps_is_drawn_with_the_initials_on_the_browsers_colours_behind_it() {
    let file = PictureFile {
        path: PathBuf::from("/srv/wren/.quillmere/Profile Groups/avatars/0b7e2c94"),
        modified: None,
    };
    let given = profile(
        "Harbour Lights",
        Picture::File {
            file: file.clone(),
            paint: Some(HEATH),
        },
    );

    assert_eq!(
        avatar(&given),
        Avatar::Picture {
            file: &file,
            initials: "HL".to_owned(),
            colours: Colours::Browser(HEATH),
        }
    );
}

#[test]
fn a_picture_given_without_colours_has_the_launchers_own_colour_behind_it() {
    let file = PictureFile {
        path: PathBuf::from("/srv/wren/.quillmere/Profile 7/Google Profile Picture.png"),
        modified: None,
    };
    let given = profile(
        "Harbour Lights",
        Picture::File {
            file: file.clone(),
            paint: None,
        },
    );

    assert_eq!(
        avatar(&given),
        Avatar::Picture {
            file: &file,
            initials: "HL".to_owned(),
            colours: Colours::Swatch(swatch(&given.id)),
        }
    );
}

#[test]
fn a_browsers_drawing_keeps_the_browsers_colours() {
    let given = profile(
        "Harbour Lights",
        Picture::Drawing {
            drawing: Drawing::ChromiumPlaceholder,
            paint: Some(HEATH),
        },
    );

    assert_eq!(
        avatar(&given),
        Avatar::Drawing {
            drawing: Drawing::ChromiumPlaceholder,
            colours: Colours::Browser(HEATH),
        }
    );
}

#[test]
fn a_browsers_drawing_given_without_colours_takes_the_launchers_own_colour() {
    let given = profile(
        "Harbour Lights",
        Picture::Drawing {
            drawing: Drawing::Firefox("plane"),
            paint: None,
        },
    );

    assert_eq!(
        avatar(&given),
        Avatar::Drawing {
            drawing: Drawing::Firefox("plane"),
            colours: Colours::Swatch(swatch(&given.id)),
        }
    );
}

#[test]
fn initials_on_colours_the_browser_gives_keep_those_colours() {
    let given = profile("Harbour Lights", Picture::Initials(Some(HEATH)));

    assert_eq!(
        avatar(&given),
        Avatar::Initials {
            letters: "HL".to_owned(),
            colours: Colours::Browser(HEATH),
        }
    );
}

#[test]
fn a_profile_the_browser_gives_nothing_for_shows_its_initials_on_the_launchers_own_colour() {
    let given = profile("Harbour Lights", Picture::Initials(None));

    assert_eq!(
        avatar(&given),
        Avatar::Initials {
            letters: "HL".to_owned(),
            colours: Colours::Swatch(swatch(&given.id)),
        }
    );
}

#[test]
fn a_profile_with_a_name_of_its_own_shows_the_initials_of_that_name() {
    let given = browser_launcher_core::catalog::Profile {
        local_name: Some("Day job".to_owned()),
        ..profile("Harbour Lights", Picture::Initials(Some(HEATH)))
    };

    assert_eq!(
        avatar(&given),
        Avatar::Initials {
            letters: "DJ".to_owned(),
            colours: Colours::Browser(HEATH),
        }
    );
}

#[test]
fn the_launchers_own_colour_is_the_palettes_swatch_in_both_forms() {
    let palette = light();
    let colours = Colours::Swatch(3);

    assert_eq!(colours.swatch(&palette), palette.swatches[3]);
    assert_eq!(
        colours.paint(&palette),
        Paint {
            fill: argb(palette.swatches[3].fill),
            ink: argb(palette.swatches[3].ink),
        }
    );
}

#[test]
fn a_browsers_colours_are_drawn_as_given() {
    assert_eq!(Colours::Browser(HEATH).paint(&light()), HEATH);
    assert_eq!(
        argb(Colours::Browser(HEATH).swatch(&light()).fill),
        HEATH.fill
    );
}

proptest! {
    #[test]
    fn a_colour_drawn_as_text_keeps_every_byte_of_the_colour_given(colour: u32) {
        let [alpha, ..] = colour.to_be_bytes();
        prop_assume!(alpha > 0);

        prop_assert_eq!(argb(hsla(ArgbColor(colour))), ArgbColor(colour));
    }
}
