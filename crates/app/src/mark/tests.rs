use browser_launcher_core::settings::WorkMark;

use super::{Mark, in_footer, on_tile};

#[test]
fn a_managed_profile_carries_the_mark_the_person_chose() {
    for (chosen, expected) in [
        (WorkMark::Badge, Mark::Badge),
        (WorkMark::BeforeName, Mark::BeforeName),
        (WorkMark::Unmarked, Mark::Nothing),
    ] {
        assert_eq!(on_tile(true, chosen), expected, "{chosen:?}");
    }
}

#[test]
fn a_profile_no_organisation_manages_carries_no_mark_whatever_the_choice() {
    for chosen in [WorkMark::Badge, WorkMark::BeforeName, WorkMark::Unmarked] {
        assert_eq!(on_tile(false, chosen), Mark::Nothing, "{chosen:?}");
        assert!(!in_footer(false, chosen), "{chosen:?}");
    }
}

#[test]
fn the_footer_shows_the_building_for_either_mark_and_not_for_no_mark() {
    assert_eq!(
        [WorkMark::Badge, WorkMark::BeforeName, WorkMark::Unmarked]
            .map(|chosen| in_footer(true, chosen)),
        [true, true, false]
    );
}
