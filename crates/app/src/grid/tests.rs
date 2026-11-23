use browser_launcher_core::session::View;

use super::{empty_line, first};
use crate::fixture::named;

fn name_of(shown: &View<'_>) -> Option<String> {
    first(shown).map(|profile| profile.name.clone())
}

#[test]
fn enter_starts_the_first_pinned_profile_when_the_band_shows_one() {
    let (kiln, harbour, tide) = (
        named("Kiln Rota"),
        named("Harbour Lights"),
        named("Tidewater"),
    );
    let shown = View {
        pinned: vec![&kiln, &harbour],
        grid: vec![&tide],
    };

    assert_eq!(name_of(&shown), Some("Kiln Rota".to_owned()));
}

#[test]
fn enter_starts_the_first_profile_of_the_grid_when_the_band_is_empty() {
    let (harbour, tide) = (named("Harbour Lights"), named("Tidewater"));
    let shown = View {
        pinned: Vec::new(),
        grid: vec![&harbour, &tide],
    };

    assert_eq!(name_of(&shown), Some("Harbour Lights".to_owned()));
}

#[test]
fn enter_starts_nothing_when_no_profile_is_shown() {
    let shown = View {
        pinned: Vec::new(),
        grid: Vec::new(),
    };

    assert_eq!(name_of(&shown), None);
}

#[test]
fn a_grid_showing_a_profile_has_no_empty_line() {
    let tide = named("Tidewater");
    let shown = View {
        pinned: Vec::new(),
        grid: vec![&tide],
    };

    assert_eq!(empty_line(&[named("Tidewater")], &shown), None);
}

#[test]
fn a_band_showing_a_profile_has_no_empty_line() {
    let kiln = named("Kiln Rota");
    let shown = View {
        pinned: vec![&kiln],
        grid: Vec::new(),
    };

    assert_eq!(empty_line(&[named("Kiln Rota")], &shown), None);
}

#[test]
fn a_machine_without_profiles_says_none_were_found() {
    let shown = View {
        pinned: Vec::new(),
        grid: Vec::new(),
    };

    assert_eq!(
        empty_line(&[], &shown),
        Some("No browser profiles were found.")
    );
}

#[test]
fn profiles_that_all_fail_the_search_or_folder_say_none_matches() {
    let shown = View {
        pinned: Vec::new(),
        grid: Vec::new(),
    };

    assert_eq!(
        empty_line(&[named("Harbour Lights")], &shown),
        Some("No profile matches.")
    );
}
