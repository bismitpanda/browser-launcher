use browser_launcher_core::layout::{Folder, FolderIcon, FolderId, Layout};
use browser_launcher_core::session::{Browser, Filter, View};
use browser_launcher_core::table::Family;

use super::{EmptyState, Remedy, empty_state};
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
        quick: Vec::new(),
        rest: Vec::new(),
    }
}

fn passing_none(query: &str, selected: Filter) -> Option<EmptyState> {
    empty_state(
        &found(),
        &[named("Harbour Lights")],
        &nothing(),
        query,
        selected,
        &filed(),
    )
}

#[test]
fn a_rest_showing_a_profile_has_no_empty_state() {
    let tide = named("Tidewater");
    let shown = View::Zones {
        quick: Vec::new(),
        rest: vec![&tide],
    };

    assert_eq!(
        empty_state(
            &found(),
            &[named("Tidewater")],
            &shown,
            "",
            Filter::Every,
            &filed()
        ),
        None
    );
}

#[test]
fn a_quick_row_showing_a_profile_has_no_empty_state() {
    let kiln = named("Kiln Rota");
    let shown = View::Zones {
        quick: vec![&kiln],
        rest: Vec::new(),
    };

    assert_eq!(
        empty_state(
            &found(),
            &[named("Kiln Rota")],
            &shown,
            "",
            Filter::Every,
            &filed()
        ),
        None
    );
}

#[test]
fn a_machine_where_no_browser_was_found_says_so_and_offers_to_add_one_by_hand() {
    assert_eq!(
        empty_state(&[], &[], &nothing(), "", Filter::Every, &filed()),
        Some(EmptyState {
            sentence: "No browser was found in the usual places on this computer.".to_owned(),
            remedy: Some(Remedy::AddBrowser),
        })
    );
}

#[test]
fn browsers_found_without_a_profile_say_so_and_offer_nothing() {
    assert_eq!(
        empty_state(&found(), &[], &nothing(), "kiln", Filter::Every, &filed()),
        Some(EmptyState {
            sentence: "None of the browsers found has a profile.".to_owned(),
            remedy: None,
        })
    );
}

#[test]
fn a_search_nothing_passes_names_what_was_searched_for_and_offers_to_clear_it() {
    assert_eq!(
        passing_none(" kiln rota ", Filter::Every),
        Some(EmptyState {
            sentence: "No profile matches “kiln rota”.".to_owned(),
            remedy: Some(Remedy::ClearSearch),
        })
    );
}

#[test]
fn a_search_nothing_in_the_selected_folder_passes_names_that_folder_too() {
    assert_eq!(
        passing_none("kiln", Filter::Folder(FolderId(6))),
        Some(EmptyState {
            sentence: "No profile in Tidewater matches “kiln”.".to_owned(),
            remedy: Some(Remedy::ClearSearch),
        })
    );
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

#[test]
fn each_remedy_is_offered_under_its_own_label() {
    assert_eq!(
        [Remedy::AddBrowser, Remedy::ClearSearch, Remedy::ShowEvery].map(Remedy::label),
        [
            "Add a browser by hand…",
            "Clear the search",
            "Show every profile"
        ]
    );
}
