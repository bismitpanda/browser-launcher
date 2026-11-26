use gpui_kit::{Pixels, px};

use super::{Fit, NameLines, lay_out};

fn breaks_like_the_text_system(text: &str) -> bool {
    text.chars()
        .any(|letter| letter == '-' || ('\u{3040}'..='\u{9FFF}').contains(&letter))
}

fn eight_per_letter(text: &str) -> Pixels {
    (0..text.chars().count()).fold(px(0.), |width, _| width + px(8.))
}

#[test]
fn a_name_keeps_one_line_breaks_evenly_or_is_cut_at_a_word() {
    for (name, expected) in [
        (
            "Work",
            NameLines {
                text: "Work".to_owned(),
                kept: 4,
                fit: Fit::Whole,
            },
        ),
        (
            "Client: Harbor Co",
            NameLines {
                text: "Client:\nHarbor Co".to_owned(),
                kept: 17,
                fit: Fit::Whole,
            },
        ),
        (
            "Client: A very long client name",
            NameLines {
                text: "Client: A\nvery long…".to_owned(),
                kept: 19,
                fit: Fit::Cut,
            },
        ),
    ] {
        assert_eq!(
            lay_out(
                name,
                px(100.),
                eight_per_letter,
                breaks_like_the_text_system
            ),
            expected,
            "for {name:?}"
        );
    }
}

#[test]
fn a_name_of_one_word_too_wide_for_the_tile_stays_on_one_line_to_end_in_an_ellipsis() {
    assert_eq!(
        lay_out(
            "Überprüfungsausschussvorsitzender",
            px(100.),
            eight_per_letter,
            breaks_like_the_text_system
        ),
        NameLines {
            text: "Überprüfungsausschussvorsitzender".to_owned(),
            kept: 35,
            fit: Fit::CutOnOneLine,
        }
    );
}

#[test]
fn a_name_whose_first_word_is_too_wide_is_cut_on_its_first_line_and_uses_no_second() {
    for (name, kept) in [
        ("Überprüfungsausschussvorsitzender Team", 40),
        ("Kundenbetreuungsabteilungsleiterin Nord Süd", 44),
    ] {
        assert_eq!(
            lay_out(
                name,
                px(100.),
                eight_per_letter,
                breaks_like_the_text_system
            ),
            NameLines {
                text: name.to_owned(),
                kept,
                fit: Fit::CutOnOneLine,
            },
            "for {name:?}"
        );
    }
}

#[test]
fn a_name_the_text_system_may_break_inside_wraps_over_two_lines_as_before() {
    for (name, kept) in [
        ("東京都港区六本木一丁目プロジェクト", 51),
        ("Kestrel-Nightly-Build-Twenty", 28),
    ] {
        assert_eq!(
            lay_out(
                name,
                px(100.),
                eight_per_letter,
                breaks_like_the_text_system
            ),
            NameLines {
                text: name.to_owned(),
                kept,
                fit: Fit::Cut,
            },
            "for {name:?}"
        );
    }
}

#[test]
fn a_name_whose_later_word_is_too_wide_keeps_its_first_line_and_cuts_that_word_on_the_second() {
    assert_eq!(
        lay_out(
            "Team Überprüfungsausschussvorsitzender",
            px(100.),
            eight_per_letter,
            breaks_like_the_text_system
        ),
        NameLines {
            text: "Team Überprüfungsausschussvorsitzender".to_owned(),
            kept: 40,
            fit: Fit::Cut,
        }
    );
}
