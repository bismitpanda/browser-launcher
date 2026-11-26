use std::time::Duration;

use super::{Pending, Progress, chosen, dismissed, progress};

const fn waiting(browser: &str, seconds: u64) -> Pending<'_> {
    Pending {
        browser: Some(browser),
        waited: Duration::from_secs(seconds),
        answered_before: false,
        hidden: false,
    }
}

const fn read_again(browser: &str, seconds: u64) -> Pending<'_> {
    Pending {
        answered_before: true,
        ..waiting(browser, seconds)
    }
}

const fn finding(seconds: u64, found_before: bool) -> Pending<'static> {
    Pending {
        browser: None,
        waited: Duration::from_secs(seconds),
        answered_before: found_before,
        hidden: false,
    }
}

fn reading(text: &str) -> Progress {
    Progress {
        text: text.to_owned(),
        slow: false,
    }
}

fn slow(text: &str) -> Progress {
    Progress {
        text: text.to_owned(),
        slow: true,
    }
}

#[test]
fn a_read_that_answers_within_a_moment_shows_no_card() {
    let pending = [Pending {
        waited: Duration::from_millis(120),
        ..waiting("Quillmere", 0)
    }];

    assert_eq!(progress(&pending, true), None);
}

#[test]
fn while_the_browsers_are_first_looked_for_the_card_says_so() {
    assert_eq!(
        progress(&[finding(1, false)], true),
        Some(reading("Looking for the browsers on this computer…"))
    );
}

#[test]
fn looking_for_browsers_again_shows_no_card_until_thirty_seconds_pass() {
    assert_eq!(
        (
            progress(&[finding(29, true)], false),
            progress(&[finding(30, true)], false)
        ),
        (
            None,
            Some(slow(
                "Looking for browsers has taken over 30 seconds. A folder may be on a drive that \
                 is slow or not connected."
            ))
        )
    );
}

#[test]
fn while_no_browser_has_answered_the_card_names_every_one_being_read() {
    let pending = [
        waiting("Quillmere", 1),
        waiting("Saltmarsh Browser", 1),
        waiting("Kiln", 1),
    ];

    assert_eq!(
        progress(&pending, true),
        Some(reading("Reading Quillmere, Saltmarsh Browser and Kiln…"))
    );
}

#[test]
fn once_some_browsers_answered_the_card_names_the_one_still_read_and_where_its_profiles_go() {
    assert_eq!(
        progress(&[waiting("Kiln", 4)], false),
        Some(reading(
            "Still reading Kiln. Its profiles appear here when it answers."
        ))
    );
}

#[test]
fn two_browsers_still_read_are_told_of_together() {
    let pending = [waiting("Kiln", 4), waiting("Quillmere", 4)];

    assert_eq!(
        progress(&pending, false),
        Some(reading(
            "Still reading Kiln and Quillmere. Their profiles appear here when they answer."
        ))
    );
}

#[test]
fn a_browser_read_again_whose_earlier_profiles_show_has_no_card_before_thirty_seconds() {
    let pending = [read_again("Kiln", 29), read_again("Quillmere", 2)];

    assert_eq!(progress(&pending, false), None);
}

#[test]
fn every_browser_read_again_at_once_is_not_told_as_read_for_the_first_time() {
    let pending = [read_again("Kiln", 5), read_again("Quillmere", 5)];

    assert_eq!(progress(&pending, false), None);
}

#[test]
fn a_browser_read_again_silent_for_thirty_seconds_is_told_as_slow() {
    assert_eq!(
        progress(&[read_again("Kiln", 31), read_again("Quillmere", 2)], false),
        Some(slow(
            "Kiln has not answered for 30 seconds. Its folder may be on a drive that is slow or \
             not connected."
        ))
    );
}

#[test]
fn two_silent_browsers_are_told_of_with_their_folders() {
    let pending = [waiting("Kiln", 41), waiting("Quillmere", 33)];

    assert_eq!(
        progress(&pending, true),
        Some(slow(
            "Kiln and Quillmere have not answered for 30 seconds. Their folders may be on a \
             drive that is slow or not connected."
        ))
    );
}

#[test]
fn one_browser_silent_in_two_folders_is_named_once_with_both_folders() {
    let pending = [waiting("Kiln", 41), waiting("Kiln", 33)];

    assert_eq!(
        progress(&pending, false),
        Some(slow(
            "Kiln has not answered for 30 seconds. Its folders may be on a drive that is slow \
             or not connected."
        ))
    );
}

#[test]
fn a_browser_silent_for_thirty_seconds_is_told_at_once_beside_one_read_for_a_shorter_time() {
    let pending = [waiting("Kiln", 45), waiting("Quillmere", 2)];

    assert_eq!(
        progress(&pending, false),
        Some(slow(
            "Kiln has not answered for 30 seconds. Its folder may be on a drive that is slow or \
             not connected."
        ))
    );
}

#[test]
fn a_dismissed_browser_is_left_out_of_the_card() {
    let pending = [
        Pending {
            hidden: true,
            ..waiting("Kiln", 45)
        },
        waiting("Quillmere", 2),
    ];

    assert_eq!(
        progress(&pending, false),
        Some(reading(
            "Still reading Quillmere. Its profiles appear here when it answers."
        ))
    );
}

#[test]
fn dismissing_hides_the_browsers_the_card_names_and_no_other() {
    let pending = [
        waiting("Kiln", 45),
        Pending {
            waited: Duration::from_millis(80),
            ..waiting("Quillmere", 0)
        },
        Pending {
            hidden: true,
            ..waiting("Saltmarsh", 50)
        },
        waiting("Tidewater", 31),
        read_again("Wren", 12),
        waiting("Umber", 4),
    ];

    assert_eq!(dismissed(&pending), [0, 3]);
}

#[test]
fn a_name_with_a_line_break_is_told_on_one_line() {
    assert_eq!(
        progress(&[waiting("Kiln\nNightly", 4)], true),
        Some(reading("Reading Kiln Nightly…"))
    );
}

#[test]
fn as_profiles_arrive_a_selection_nobody_moved_follows_the_default() {
    assert_eq!(chosen(Some(&"Kiln"), Some(&"Kiln"), true), None);
}

#[test]
fn as_profiles_arrive_a_selection_the_person_moved_stays() {
    assert_eq!(
        chosen(Some(&"Quillmere"), Some(&"Kiln"), true),
        Some(&"Quillmere")
    );
}

#[test]
fn between_answers_the_selection_stays_where_it_is() {
    assert_eq!(chosen(Some(&"Kiln"), Some(&"Kiln"), false), Some(&"Kiln"));
}
