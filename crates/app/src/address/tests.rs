use gpui_kit::{FontWeight, Pixels, px};
use proptest::prelude::*;

use super::{
    Address, fitted, fitted_halves, fitted_keeping_end, fitted_longest_word, fitted_middle,
    fitted_path,
};

fn by_letter(text: &str, weight: FontWeight) -> Pixels {
    let width = if weight == FontWeight::MEDIUM { 2. } else { 1. };
    px(width * f32::from(u16::try_from(text.chars().count()).unwrap()))
}

#[test]
fn an_address_shows_no_password_and_is_cut_in_its_path_or_else_at_the_left_of_its_domain() {
    let cases = [
        (
            "https://tessel.example/invoices/2291",
            100.,
            ("https://", "tessel.example", "/invoices/2291"),
        ),
        (
            "https://tessel.example/invoices/2026-11/INV-2291?ref=mail",
            50.,
            ("https://", "tessel.example", "/invoices/202…"),
        ),
        (
            "https://accounts.billing.eu-west.tessel.example/inbox",
            40.,
            ("https://", "…tessel.example", "…"),
        ),
        (
            "https://wren:tidewater@tessel.example/ledger",
            100.,
            ("https://", "tessel.example", "/ledger"),
        ),
        (
            "https://Bücher.example/regal",
            100.,
            ("https://", "xn--bcher-kva.example", "/regal"),
        ),
        (
            "http://tessel.example:8443/invoices/2291",
            50.,
            ("http://", "tessel.example", ":8443/invoices…"),
        ),
    ];

    for (text, room, (scheme, domain, rest)) in cases {
        assert_eq!(
            fitted(&text.parse().unwrap(), px(room), by_letter),
            Address {
                scheme: scheme.to_owned(),
                domain: domain.to_owned(),
                rest: rest.to_owned(),
            },
            "{text} in {room}"
        );
    }

    let quoted = [
        (
            "file:///home/mira/notes.pdf",
            100.,
            "file:///home/mira/notes.pdf",
        ),
        (
            "ftp://files.example/summary-final-v2.pdf",
            13.,
            "ftp://fi….pdf",
        ),
        ("ftp://files.example/summary-final-v2.pdf", 0., "…"),
    ];
    for (text, room, expected) in quoted {
        assert_eq!(
            fitted_middle(text, px(room), |text| by_letter(text, FontWeight::NORMAL)),
            expected,
            "{text} in {room}"
        );
    }
}

#[test]
fn a_path_cut_to_keep_its_end_keeps_twice_as_much_of_the_end_as_of_the_start() {
    assert_eq!(
        fitted_keeping_end("/home/wren/.local/opt/kestrel/kestrel", px(16.), |text| {
            by_letter(text, FontWeight::NORMAL)
        }),
        "/home…el/kestrel"
    );
}

#[test]
fn a_sentence_too_long_for_its_room_is_cut_inside_its_longest_word_and_kept_whole_around_it() {
    assert_eq!(
        fitted_longest_word(
            "No program at /home/wren/.local/opt/kestrel/kestrel-nightly.",
            px(40.),
            |text| by_letter(text, FontWeight::NORMAL)
        ),
        "No program at /home/wre…kestrel-nightly."
    );
}

fn slash(letter: char) -> bool {
    letter == '/'
}

fn windows(letter: char) -> bool {
    letter == '\\' || letter == '/'
}

fn one_per_letter(text: &str) -> Pixels {
    by_letter(text, FontWeight::NORMAL)
}

fn four_per_letter(text: &str) -> Pixels {
    by_letter(text, FontWeight::NORMAL) * 4.
}

#[test]
fn two_names_with_the_same_long_start_cut_in_their_middle_stay_told_apart_by_their_ends() {
    assert_eq!(
        fitted_halves("Customer project Alpha", px(13.), one_per_letter),
        "Custom… Alpha"
    );
    assert_eq!(
        fitted_halves("Customer project Beta", px(13.), one_per_letter),
        "Custom…t Beta"
    );
}

#[test]
fn a_name_that_fits_its_room_is_not_cut_in_its_middle() {
    assert_eq!(fitted_halves("Kiln", px(13.), one_per_letter), "Kiln");
}

#[test]
fn a_middle_cut_of_an_odd_count_keeps_the_extra_letter_at_the_end() {
    assert_eq!(
        fitted_halves("Customer project Alpha", px(12.), one_per_letter),
        "Custo… Alpha"
    );
}

#[test]
fn a_path_that_fits_is_shown_whole() {
    assert_eq!(
        fitted_path("/home/mira/zen/zen", slash, px(18.), one_per_letter),
        "/home/mira/zen/zen"
    );
}

#[test]
fn a_path_too_long_keeps_the_most_end_names_then_the_most_start_names_that_fit() {
    for (path, room, expected) in [
        (
            "/home/mira/.local/opt/browsers/kestrel-nightly/2026-11-24/bin/kestrel",
            66.,
            "/home/…/.local/opt/browsers/kestrel-nightly/2026-11-24/bin/kestrel",
        ),
        (
            "/home/mira/.local/opt/browsers/kestrel-nightly/2026-11-24/bin/kestrel",
            60.,
            "/home/…/opt/browsers/kestrel-nightly/2026-11-24/bin/kestrel",
        ),
        (
            "/home/mira/.local/opt/hand/deep/d0aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/\
             d1aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/deep-program",
            46.,
            "/home/mira/.local/opt/hand/deep/…/deep-program",
        ),
        (
            "/run/media/mira/Backup drive 2026/home-sync/mira/.local/share/browser-launcher",
            62.,
            "/run/media/mira/…/home-sync/mira/.local/share/browser-launcher",
        ),
    ] {
        assert_eq!(
            fitted_path(path, slash, px(room), one_per_letter),
            expected,
            "{path} in {room}"
        );
    }
}

#[test]
fn a_path_whose_last_name_alone_is_too_long_keeps_its_head_and_cuts_that_name_keeping_more_end() {
    assert_eq!(
        fitted_path(
            "/home/mira/.local/opt/hand/long/Hand Added Browser With An Extraordinarily Long \
             Program Name",
            slash,
            px(160.),
            four_per_letter
        ),
        "/home/…/Hand Added B…y Long Program Name"
    );
}

#[test]
fn a_path_in_a_room_too_small_for_its_head_and_a_name_is_cut_by_its_letters() {
    assert_eq!(
        fitted_path(
            "/home/mira/.local/opt/hand/long/Hand Added Browser With An Extraordinarily Long \
             Program Name",
            slash,
            px(80.),
            four_per_letter
        ),
        "/home/mi…rogram Name"
    );
}

#[test]
fn a_path_on_a_system_that_separates_with_a_backslash_drops_names_between_backslashes() {
    assert_eq!(
        fitted_path(
            "C:\\Users\\mira\\AppData\\Local\\Kestrel\\Application\\kestrel.exe",
            windows,
            px(40.),
            one_per_letter
        ),
        "C:\\Users\\mira\\…\\Application\\kestrel.exe"
    );
}

#[test]
fn a_path_typed_with_forward_slashes_on_a_system_that_also_takes_them_drops_names() {
    assert_eq!(
        fitted_path(
            "C:/Users/mira/AppData/Local/Kestrel/Application/kestrel.exe",
            windows,
            px(40.),
            one_per_letter
        ),
        "C:/Users/mira/…/Application/kestrel.exe"
    );
}

#[test]
fn a_path_ending_in_a_separator_keeps_its_last_name_with_the_separator() {
    assert_eq!(
        fitted_path(
            "/home/mira/.config/kestrel-nightly/Profiles kept for the quarterly planning review 2026/",
            slash,
            px(70.),
            one_per_letter
        ),
        "/home/mira/…/Profiles kept for the quarterly planning review 2026/"
    );
    assert_eq!(
        fitted_path(
            "/home/mira/.config/kestrel-nightly/Profiles kept for the quarterly planning review 2026/",
            slash,
            px(200.),
            four_per_letter
        ),
        "/home/…/Profiles kept fo…rly planning review 2026/"
    );
}

#[test]
fn a_path_of_three_names_drops_the_one_between_its_first_and_last() {
    assert_eq!(
        fitted_path(
            "/home/mira/kestrel-nightly-build",
            slash,
            px(30.),
            one_per_letter
        ),
        "/home/…/kestrel-nightly-build"
    );
}

proptest! {
    #[test]
    fn a_cut_path_always_fits_its_room(
        names in proptest::collection::vec("[a-zA-Z0-9 ._-]{1,24}", 1..40),
        room in 1_u16..400,
    ) {
        let path = format!("/{}", names.join("/"));
        let room = px(f32::from(room));
        let shown = fitted_path(&path, slash, room, one_per_letter);
        prop_assert!(one_per_letter(&shown) <= room, "{shown:?} in {room:?}");
    }

    #[test]
    fn a_path_cut_by_its_names_shows_every_name_it_keeps_whole(
        names in proptest::collection::vec("[a-z]{1,12}", 4..40),
        room in 30_u16..200,
    ) {
        let path = format!("/{}", names.join("/"));
        let shown = fitted_path(&path, slash, px(f32::from(room)), one_per_letter);
        if let Some((head, tail)) = shown.split_once("/…/") {
            let kept = head.split('/').chain(tail.split('/')).count();
            let all: Vec<&str> = path.split('/').collect();
            prop_assert!(all.starts_with(&head.split('/').collect::<Vec<_>>()), "{shown}");
            prop_assert!(all.ends_with(&tail.split('/').collect::<Vec<_>>()), "{shown}");
            prop_assert!(kept < all.len(), "{shown}");
        }
    }
}
