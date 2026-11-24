use std::ffi::OsStr;

use proptest::prelude::*;

use super::{Label, clipped, drawable, label, shown};

#[test]
fn a_line_break_a_carriage_return_and_a_tab_each_show_as_one_space() {
    assert_eq!(
        shown("Wren\nHalloway\r\nLedger\rTide\tMarsh"),
        "Wren Halloway Ledger Tide Marsh"
    );
}

#[test]
fn direction_overrides_zero_width_spaces_and_control_characters_are_not_shown() {
    assert_eq!(
        shown("\u{202E}Invoice\u{202C} \u{200B}Kiln\u{7}\u{1b}[31m\u{0}Tide"),
        "Invoice Kiln[31mTide"
    );
}

#[test]
fn a_joiner_inside_an_emoji_sequence_is_kept() {
    assert_eq!(
        shown("\u{1F469}\u{200D}\u{1F467} Family"),
        "\u{1F469}\u{200D}\u{1F467} Family"
    );
}

#[test]
fn a_name_of_spaces_or_zero_width_characters_alone_has_nothing_to_draw() {
    for name in [
        "",
        "   ",
        "\u{200B}\u{200D}\u{FEFF}",
        "\t\n",
        "\u{202E}\u{FE0F}",
    ] {
        assert!(!drawable(name), "{name:?}");
    }
}

#[test]
fn a_name_holding_one_emoji_has_something_to_draw() {
    assert!(drawable("\u{200B}\u{1F98A}"));
}

#[test]
fn a_name_with_nothing_to_draw_is_labelled_with_its_profile_key() {
    assert_eq!(
        label("\u{200B}\u{200C}", OsStr::new("Profile 13")),
        Label {
            text: "Profile 13".to_owned(),
            stand_in: true,
        }
    );
}

#[test]
fn a_firefox_profile_with_nothing_to_draw_is_labelled_with_its_folder_name() {
    assert_eq!(
        label(" ", OsStr::new("/srv/wren/Kiln/q3m8.gullhaven")),
        Label {
            text: "q3m8.gullhaven".to_owned(),
            stand_in: true,
        }
    );
}

#[test]
fn a_drawable_name_is_its_own_label_cleaned() {
    assert_eq!(
        label("Tide\nwater", OsStr::new("Profile 2")),
        Label {
            text: "Tide water".to_owned(),
            stand_in: false,
        }
    );
}

#[test]
fn a_name_longer_than_the_limit_is_cut_with_an_ellipsis_inside_it() {
    assert_eq!(clipped("Quarterly client archive", 12), "Quarterly c…");
}

#[test]
fn a_name_within_the_limit_is_kept_whole() {
    assert_eq!(clipped("Harbour", 7), "Harbour");
}

proptest! {
    #[test]
    fn no_control_character_survives_and_the_text_never_grows(text in any::<String>()) {
        let cleaned = shown(&text);
        prop_assert!(!cleaned.chars().any(char::is_control), "{cleaned:?}");
        prop_assert!(cleaned.len() <= text.len());
        prop_assert!(cleaned.chars().count() <= text.chars().count());
    }

    #[test]
    fn a_clipped_name_never_exceeds_its_limit(text in any::<String>(), most in 1_usize..60) {
        prop_assert!(clipped(&text, most).chars().count() <= most);
    }
}

#[test]
fn a_name_the_reader_filled_in_with_the_key_is_labelled_as_a_stand_in() {
    assert_eq!(
        label("Profile 3", OsStr::new("Profile 3")),
        Label {
            text: "Profile 3".to_owned(),
            stand_in: true,
        }
    );
}
