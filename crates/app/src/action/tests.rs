use std::path::PathBuf;

use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::launch::{LaunchRequest, Link};
use browser_launcher_core::layout::{Edit, Folder, FolderIcon, FolderId};

use super::{CardAction, Choice, Item, MenuEntry, menu, pin_toggle};

fn harbour() -> ProfileId {
    ProfileId {
        data_dir: PathBuf::from("/srv/wren/.config/quillmere"),
        selector: "Profile 3".into(),
    }
}

fn tide() -> Link {
    "https://larchmere.example/tide".parse().unwrap()
}

fn folders() -> [Folder; 2] {
    [
        Folder {
            id: FolderId(9),
            name: "Tidewater".to_owned(),
            icon: FolderIcon::Leaf,
        },
        Folder {
            id: FolderId(4),
            name: "Kiln".to_owned(),
            icon: FolderIcon::Leaf,
        },
    ]
}

fn item(label: &str, action: CardAction) -> MenuEntry {
    MenuEntry::Item(Item {
        label: label.to_owned(),
        action,
        checked: false,
    })
}

#[test]
fn the_menu_of_an_unpinned_card_with_no_folder_to_move_to_offers_open_a_private_window_and_pin() {
    assert_eq!(
        menu(false, None, &[]),
        [
            item("Open", CardAction::Open),
            item("Open in a private window", CardAction::OpenPrivate),
            item("Pin", CardAction::Pin),
        ]
    );
}

#[test]
fn the_menu_of_a_pinned_card_offers_unpin_in_place_of_pin() {
    assert_eq!(
        menu(true, None, &[]),
        [
            item("Open", CardAction::Open),
            item("Open in a private window", CardAction::OpenPrivate),
            item("Unpin", CardAction::Unpin),
        ]
    );
}

#[test]
fn the_menu_of_an_unfiled_card_offers_each_folder_in_order_under_move_to_folder() {
    assert_eq!(
        menu(false, None, &folders())[3..],
        [MenuEntry::Submenu {
            label: "Move to folder".to_owned(),
            items: vec![
                Item {
                    label: "Tidewater".to_owned(),
                    action: CardAction::File(FolderId(9)),
                    checked: false,
                },
                Item {
                    label: "Kiln".to_owned(),
                    action: CardAction::File(FolderId(4)),
                    checked: false,
                },
            ],
        }]
    );
}

#[test]
fn the_menu_of_a_filed_card_checks_its_folder_and_offers_remove_from_folder() {
    assert_eq!(
        menu(true, Some(FolderId(4)), &folders())[3..],
        [
            MenuEntry::Submenu {
                label: "Move to folder".to_owned(),
                items: vec![
                    Item {
                        label: "Tidewater".to_owned(),
                        action: CardAction::File(FolderId(9)),
                        checked: false,
                    },
                    Item {
                        label: "Kiln".to_owned(),
                        action: CardAction::File(FolderId(4)),
                        checked: true,
                    },
                ],
            },
            item("Remove from folder", CardAction::Unfile),
        ]
    );
}

#[test]
fn the_pin_control_of_an_unpinned_card_pins() {
    assert_eq!(
        pin_toggle(false),
        Item {
            label: "Pin".to_owned(),
            action: CardAction::Pin,
            checked: false,
        }
    );
}

#[test]
fn the_pin_control_of_a_pinned_card_unpins() {
    assert_eq!(
        pin_toggle(true),
        Item {
            label: "Unpin".to_owned(),
            action: CardAction::Unpin,
            checked: false,
        }
    );
}

#[test]
fn opening_without_a_pending_link_asks_for_an_ordinary_launch() {
    assert_eq!(
        CardAction::Open.choice(&harbour(), None),
        Choice::Launch(LaunchRequest {
            private_window: false,
            link: None,
        })
    );
}

#[test]
fn opening_in_a_private_window_without_a_pending_link_asks_for_a_private_window_and_no_link() {
    assert_eq!(
        CardAction::OpenPrivate.choice(&harbour(), None),
        Choice::Launch(LaunchRequest {
            private_window: true,
            link: None,
        })
    );
}

#[test]
fn opening_while_a_link_is_pending_carries_that_link() {
    assert_eq!(
        CardAction::Open.choice(&harbour(), Some(&tide())),
        Choice::Launch(LaunchRequest {
            private_window: false,
            link: Some(tide()),
        })
    );
}

#[test]
fn opening_in_a_private_window_while_a_link_is_pending_carries_that_link() {
    assert_eq!(
        CardAction::OpenPrivate.choice(&harbour(), Some(&tide())),
        Choice::Launch(LaunchRequest {
            private_window: true,
            link: Some(tide()),
        })
    );
}

#[test]
fn pinning_edits_the_layout_to_pin_that_profile() {
    assert_eq!(
        CardAction::Pin.choice(&harbour(), None),
        Choice::Edit(Edit::Pin(harbour()))
    );
}

#[test]
fn unpinning_edits_the_layout_to_unpin_that_profile() {
    assert_eq!(
        CardAction::Unpin.choice(&harbour(), None),
        Choice::Edit(Edit::Unpin(harbour()))
    );
}

#[test]
fn moving_to_a_folder_files_that_profile_in_that_folder() {
    assert_eq!(
        CardAction::File(FolderId(4)).choice(&harbour(), None),
        Choice::Edit(Edit::File {
            profile: harbour(),
            folder: FolderId(4),
        })
    );
}

#[test]
fn removing_from_its_folder_unfiles_that_profile() {
    assert_eq!(
        CardAction::Unfile.choice(&harbour(), None),
        Choice::Edit(Edit::Unfile(harbour()))
    );
}
