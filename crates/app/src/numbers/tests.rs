use gpui_kit::{Pixels, px};

use super::{Primary, rows_in_view};

fn grid(heights: &[(f32, bool)]) -> Vec<(Pixels, bool)> {
    heights
        .iter()
        .map(|(height, tiles)| (px(*height), *tiles))
        .collect()
}

const ZONES: [(f32, bool); 6] = [
    (96., true),
    (32., false),
    (96., true),
    (96., true),
    (96., true),
    (96., true),
];

#[test]
fn at_the_top_every_row_whose_top_is_in_view_counts() {
    assert_eq!(rows_in_view(grid(&ZONES), px(0.), px(0.), px(330.)), 0..4);
}

#[test]
fn a_row_cut_at_the_top_takes_no_number_and_the_next_row_starts_the_count() {
    assert_eq!(rows_in_view(grid(&ZONES), px(0.), px(136.), px(330.)), 2..5);
}

#[test]
fn a_row_resting_a_pixel_above_the_top_still_counts() {
    assert_eq!(rows_in_view(grid(&ZONES), px(0.), px(129.), px(330.)), 1..5);
}

#[test]
fn the_rows_start_below_the_lists_own_top() {
    let label_first = [(24., false), (96., true), (96., true)];

    assert_eq!(
        rows_in_view(grid(&label_first), px(38.), px(0.), px(140.)),
        0..1
    );
}

#[test]
fn a_list_not_yet_measured_counts_every_row_from_its_top() {
    assert_eq!(rows_in_view(grid(&ZONES), px(0.), px(0.), px(0.)), 0..5);
}

#[test]
fn a_list_with_no_rows_numbers_none() {
    assert_eq!(
        rows_in_view(grid(&[(24., false)]), px(0.), px(0.), px(300.)),
        0..0
    );
}

#[test]
fn pressing_the_modifier_alone_waits_and_shows_nothing_yet() {
    let held = Primary::Up.modifiers(true);

    assert_eq!(held, Primary::Waiting);
    assert!(!held.shown());
}

#[test]
fn the_numbers_show_once_the_modifier_has_been_held_the_whole_wait() {
    let held = Primary::Up.modifiers(true).waited();

    assert_eq!(held, Primary::Shown);
    assert!(held.shown());
}

#[test]
fn a_key_pressed_during_the_wait_keeps_the_numbers_away_while_the_modifier_stays_down() {
    let held = Primary::Up.modifiers(true).key().waited().modifiers(true);

    assert_eq!(held, Primary::Spent);
    assert!(!held.shown());
}

#[test]
fn a_key_pressed_while_the_numbers_show_hides_them() {
    assert_eq!(Primary::Shown.key(), Primary::Spent);
}

#[test]
fn releasing_the_modifier_hides_the_numbers_and_a_late_wait_brings_nothing_back() {
    for held in [Primary::Waiting, Primary::Shown, Primary::Spent] {
        assert_eq!(held.modifiers(false).waited(), Primary::Up, "{held:?}");
    }
}

#[test]
fn a_repeated_report_of_the_same_modifier_changes_nothing() {
    for held in [Primary::Waiting, Primary::Shown, Primary::Spent] {
        assert_eq!(held.modifiers(true), held, "{held:?}");
    }
}

#[test]
fn a_key_with_no_modifier_down_leaves_nothing_to_hide() {
    assert_eq!(Primary::Up.key(), Primary::Up);
}
