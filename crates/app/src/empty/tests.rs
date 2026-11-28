use browser_launcher_core::layout::{Folder, FolderIcon, FolderId, Layout};
use browser_launcher_core::session::{Browser, Filter, View};
use browser_launcher_core::table::Family;

use super::{Alone, EmptyState, Glyph, Remedy, alone, balanced, empty_state};
use crate::fixture::named;

fn found() -> Vec<Browser> {
    vec![Browser {
        name: "Quillmere".to_owned(),
        family: Some(Family::Firefox),
        icon: None,
    }]
}

fn filed() -> Layout {
    Layout {
        folders: vec![Folder {
            id: FolderId(6),
            name: "Tidewater".to_owned(),
            icon: FolderIcon::Leaf,
        }],
        ..Layout::default()
    }
}

const fn nothing() -> View<'static> {
    View::Zones {
        pinned: Vec::new(),
        rest: Vec::new(),
    }
}

fn passing_none(query: &str, selected: Filter) -> Option<EmptyState> {
    empty_state(&nothing(), query, selected, &filed())
}

#[test]
fn a_list_showing_a_profile_has_no_empty_state() {
    let tide = named("Tidewater");
    let shown = View::Zones {
        pinned: Vec::new(),
        rest: vec![&tide],
    };

    assert_eq!(empty_state(&shown, "", Filter::Every, &filed()), None);
}

#[test]
fn a_pinned_section_showing_a_profile_has_no_empty_state() {
    let kiln = named("Kiln Rota");
    let shown = View::Zones {
        pinned: vec![&kiln],
        rest: Vec::new(),
    };

    assert_eq!(empty_state(&shown, "", Filter::Every, &filed()), None);
}

#[test]
fn a_search_nothing_passes_has_no_empty_state_of_its_own() {
    assert_eq!(passing_none(" kiln rota ", Filter::Every), None);
}

#[test]
fn a_search_nothing_in_the_selected_folder_passes_has_no_empty_state_of_its_own() {
    assert_eq!(passing_none("kiln", Filter::Folder(FolderId(6))), None);
}

#[test]
fn an_empty_folder_under_a_blank_query_says_so_and_offers_every_profile() {
    assert_eq!(
        passing_none("  ", Filter::Folder(FolderId(6))),
        Some(EmptyState {
            sentence: "No profile is in Tidewater.".to_owned(),
            remedy: Some(Remedy::ShowEvery),
        })
    );
}

#[test]
fn nothing_shown_under_a_blank_query_and_no_folder_says_so_and_offers_nothing() {
    assert_eq!(
        passing_none("", Filter::Every),
        Some(EmptyState {
            sentence: "No profile is shown.".to_owned(),
            remedy: None,
        })
    );
}

fn browser(name: &str) -> Browser {
    Browser {
        name: name.to_owned(),
        family: Some(Family::Chromium),
        icon: None,
    }
}

#[test]
fn a_machine_where_no_browser_was_found_says_so_and_offers_to_add_one_by_hand() {
    assert_eq!(
        alone(&[], &[], &[]),
        Some(Alone {
            glyph: Glyph::Browser,
            sentence: "No browser was found in the usual places on this computer.".to_owned(),
            detail: None,
            remedy: Some(Remedy::AddBrowser),
            gear: false,
        })
    );
}

#[test]
fn browsers_found_without_a_profile_are_named_and_asked_for_one() {
    let found = [browser("Kestrel"), browser("Quillmere"), browser("Wren")];

    assert_eq!(
        alone(&found, &[], &[]),
        Some(Alone {
            glyph: Glyph::Person,
            sentence: "Kestrel, Quillmere and Wren were found, and none of them has a profile yet."
                .to_owned(),
            detail: Some(
                "Make a profile in one of them. It appears here the next time the launcher opens."
                    .to_owned()
            ),
            remedy: None,
            gear: true,
        })
    );
}

#[test]
fn one_or_two_browsers_found_without_a_profile_are_told_in_their_own_words() {
    let sentences = [
        alone(&[browser("Kestrel")], &[], &[]),
        alone(&[browser("Kestrel"), browser("Wren")], &[], &[]),
    ]
    .map(|alone| alone.map(|alone| alone.sentence));

    assert_eq!(
        sentences,
        [
            Some("Kestrel was found, and it has no profile yet.".to_owned()),
            Some("Kestrel and Wren were found, and neither has a profile yet.".to_owned()),
        ]
    );
}

#[test]
fn browsers_whose_profiles_could_not_be_read_are_named_each_once_and_offer_their_reasons() {
    let found = [browser("Kestrel"), browser("Quillmere"), browser("Wren")];

    assert_eq!(
        alone(&found, &[], &["Quillmere", "Kestrel", "Quillmere"]),
        Some(Alone {
            glyph: Glyph::Alert,
            sentence: "Quillmere and Kestrel were found, but their profiles could not be read."
                .to_owned(),
            detail: Some("Point at a browser to see what to do.".to_owned()),
            remedy: None,
            gear: true,
        })
    );
}

#[test]
fn one_browser_whose_profiles_could_not_be_read_is_told_in_the_singular() {
    assert_eq!(
        alone(&[browser("Kestrel")], &[], &["Kestrel"]).map(|alone| alone.sentence),
        Some("Kestrel was found, but its profiles could not be read.".to_owned())
    );
}

#[test]
fn every_empty_window_but_the_one_with_no_browser_shows_the_settings_gear() {
    let found = [browser("Kestrel")];
    let gears = [
        alone(&[], &[], &[]),
        alone(&found, &[], &[]),
        alone(&found, &[], &["Kestrel"]),
    ]
    .map(|alone| alone.map(|alone| alone.gear));

    assert_eq!(gears, [Some(false), Some(true), Some(true)]);
}

#[test]
fn a_window_with_a_profile_is_not_alone() {
    assert_eq!(alone(&found(), &[named("Kiln Rota")], &["Quillmere"]), None);
}

fn letters(text: &str) -> f32 {
    f32::from(u16::try_from(text.chars().count()).unwrap())
}

#[test]
fn a_sentence_that_fits_its_room_keeps_its_own_width() {
    assert!((balanced("Kestrel was found.", 40., letters) - 18.).abs() < 0.01);
}

#[test]
fn a_sentence_wider_than_its_room_takes_the_narrowest_width_that_keeps_its_line_count() {
    let room = balanced("aaaa bbbb cccc dddd eeee", 20., letters);

    assert!((room - 14.).abs() < 0.01, "{room}");
}

#[test]
fn two_browsers_of_one_name_without_a_profile_are_named_once() {
    let found = [
        browser("Firefox"),
        Browser {
            name: "Firefox".to_owned(),
            family: None,
            icon: None,
        },
    ];

    assert_eq!(
        alone(&found, &[], &[]).map(|alone| alone.sentence),
        Some("Firefox was found, and it has no profile yet.".to_owned())
    );
}
