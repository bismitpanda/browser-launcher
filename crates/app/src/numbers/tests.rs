use super::Primary;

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
