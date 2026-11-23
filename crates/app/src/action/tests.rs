use std::path::PathBuf;

use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::launch::LaunchRequest;
use browser_launcher_core::layout::Edit;

use super::{CardAction, Choice, menu};

fn harbour() -> ProfileId {
    ProfileId {
        data_dir: PathBuf::from("/srv/wren/.config/quillmere"),
        selector: "Profile 3".into(),
    }
}

#[test]
fn the_menu_of_an_unpinned_card_offers_open_a_private_window_and_pin() {
    assert_eq!(
        menu(false).map(CardAction::label),
        ["Open", "Open in a private window", "Pin"]
    );
}

#[test]
fn the_menu_of_a_pinned_card_offers_unpin_in_place_of_pin() {
    assert_eq!(
        menu(true).map(CardAction::label),
        ["Open", "Open in a private window", "Unpin"]
    );
}

#[test]
fn opening_asks_for_an_ordinary_launch() {
    assert_eq!(
        CardAction::Open.choice(&harbour()),
        Choice::Launch(LaunchRequest {
            private_window: false,
            link: None,
        })
    );
}

#[test]
fn opening_in_a_private_window_asks_for_a_private_window_and_no_link() {
    assert_eq!(
        CardAction::OpenPrivate.choice(&harbour()),
        Choice::Launch(LaunchRequest {
            private_window: true,
            link: None,
        })
    );
}

#[test]
fn pinning_edits_the_layout_to_pin_that_profile() {
    assert_eq!(
        CardAction::Pin.choice(&harbour()),
        Choice::Edit(Edit::Pin(harbour()))
    );
}

#[test]
fn unpinning_edits_the_layout_to_unpin_that_profile() {
    assert_eq!(
        CardAction::Unpin.choice(&harbour()),
        Choice::Edit(Edit::Unpin(harbour()))
    );
}
