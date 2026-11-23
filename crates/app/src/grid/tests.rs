use browser_launcher_core::session::View;

use super::first;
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
