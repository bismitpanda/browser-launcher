use gpui_kit::{Pixels, px};

use super::{NameLines, lay_out};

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
                cut: false,
            },
        ),
        (
            "Client: Harbor Co",
            NameLines {
                text: "Client:\nHarbor Co".to_owned(),
                kept: 17,
                cut: false,
            },
        ),
        (
            "Client: A very long client name",
            NameLines {
                text: "Client: A\nvery long…".to_owned(),
                kept: 19,
                cut: true,
            },
        ),
        (
            "Überprüfungsergebnisse",
            NameLines {
                text: "Überprüfungsergebnisse".to_owned(),
                kept: 24,
                cut: true,
            },
        ),
    ] {
        assert_eq!(
            lay_out(name, px(100.), eight_per_letter),
            expected,
            "for {name:?}"
        );
    }
}
