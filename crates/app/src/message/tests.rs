use super::{Events, Held, Lines, Message, Slot, card_lines, card_tip, stacked};
use crate::link::Pending;

fn note(text: &str) -> Message {
    Message {
        lead: "Wren:",
        quote: None,
        text: text.to_owned(),
        cause: None,
    }
}

#[test]
fn messages_stack_by_importance_and_only_those_naming_a_moment_can_be_dismissed() {
    let pending = Pending {
        link: "https://tessel.example/ledger".parse().unwrap(),
        always: true,
    };
    let held = Held {
        unreadable: Some(note("the ledger is sealed.")),
        reading: Some(note("the kiln is still warming.")),
        slow: None,
        unread: vec![
            note("the kestrel shelf is shut."),
            note("the heron shelf is shut."),
        ],
        skipped: vec![
            note("the osprey ledger was passed over."),
            note("the wren ledger was passed over."),
        ],
        unclaimed: Some(note("the second key is lost.")),
        font: Some(note("the quill is blunt.")),
    };
    let events = Events {
        start: Some(note("the tide did not turn.")),
        refused: Some(note("the gate stayed shut.")),
        change: Some(note("the map was not redrawn.")),
    };

    let stack: Vec<(Slot, bool)> = stacked(held, &events, Some(&pending))
        .iter()
        .map(|card| (card.slot, card.slot.dismissible()))
        .collect();

    assert_eq!(
        stack,
        [
            (Slot::Unreadable, false),
            (Slot::Start, true),
            (Slot::Refused, true),
            (Slot::Change, true),
            (Slot::Reading, false),
            (Slot::Unread, false),
            (Slot::Unread, false),
            (Slot::Skipped(0), true),
            (Slot::Skipped(1), true),
            (Slot::Unclaimed, false),
            (Slot::Font, false),
            (Slot::Link, true),
        ]
    );
}

#[test]
fn only_reading_a_skipped_profile_and_a_pending_link_are_told_in_the_neutral_look() {
    let neutral = [
        Slot::Unreadable,
        Slot::Start,
        Slot::Refused,
        Slot::Change,
        Slot::Reading,
        Slot::Slow,
        Slot::Unread,
        Slot::Skipped(0),
        Slot::Unclaimed,
        Slot::Font,
        Slot::Link,
    ]
    .map(Slot::neutral);

    assert_eq!(
        neutral,
        [
            false, false, false, false, true, true, false, true, false, false, true
        ]
    );
}

#[test]
fn a_browser_silent_too_long_is_told_where_the_reading_card_stands_and_can_be_dismissed() {
    let held = Held {
        slow: Some(note("the kiln has gone quiet.")),
        unread: vec![note("the kestrel shelf is shut.")],
        ..Held::default()
    };

    let stack: Vec<(Slot, bool)> = stacked(held, &Events::default(), None)
        .iter()
        .map(|card| (card.slot, card.slot.dismissible()))
        .collect();

    assert_eq!(stack, [(Slot::Slow, true), (Slot::Unread, false)]);
}

#[test]
fn a_card_takes_one_line_two_lines_or_is_cut_past_two() {
    assert_eq!(
        [0, 1, 2, 3, 7].map(card_lines),
        [Lines::One, Lines::One, Lines::Two, Lines::Cut, Lines::Cut]
    );
}

#[test]
fn a_card_cut_past_two_lines_tells_its_whole_sentence_and_cause_in_its_tooltip() {
    let message = Message {
        cause: Some("Kiln’s folder is on a drive that is not connected.".to_owned()),
        ..note("the profiles of Kiln are not shown.")
    };
    assert_eq!(
        card_tip(&message, Lines::Cut).as_deref(),
        Some(
            "Wren: the profiles of Kiln are not shown. Kiln’s folder is on a drive that is not \
             connected."
        )
    );
    assert_eq!(
        card_tip(&message, Lines::Two).as_deref(),
        Some("Kiln’s folder is on a drive that is not connected.")
    );
}
