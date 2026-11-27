use std::path::PathBuf;

use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::launch::{LaunchRequest, Link};
use browser_launcher_core::layout::{Folder, FolderIcon, FolderId};
use browser_launcher_core::session::Step;

use super::{Choice, Cursor, Line, TileAction, menu, opened, stepped};

fn harbour() -> ProfileId {
    ProfileId {
        data_dir: PathBuf::from("/srv/wren/.config/quillmere"),
        selector: "Profile 3".into(),
    }
}

fn actions(lines: &[Line]) -> Vec<(TileAction, bool)> {
    lines
        .iter()
        .flat_map(|line| match line {
            Line::Item(item) => vec![(item.action, item.checked)],
            Line::Submenu { lines, .. } => actions(lines),
            Line::Separator => Vec::new(),
        })
        .collect()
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
            icon: FolderIcon::Wallet,
        },
    ]
}

#[test]
fn a_pinned_filed_profile_is_offered_unpin_its_folder_checked_and_removal() {
    assert_eq!(
        actions(&menu(true, Some(FolderId(4)), &folders(), None)),
        [
            (TileAction::Open, false),
            (TileAction::OpenPrivate, false),
            (TileAction::Unpin, false),
            (TileAction::File(FolderId(9)), false),
            (TileAction::File(FolderId(4)), true),
            (TileAction::NewFolder, false),
            (TileAction::Unfile, false),
            (TileAction::Rename, false),
        ]
    );
}

fn labels(lines: &[Line]) -> Vec<Option<String>> {
    lines
        .iter()
        .map(|line| match line {
            Line::Item(item) => Some(item.label.clone()),
            Line::Submenu { label, .. } => Some(label.clone()),
            Line::Separator => None,
        })
        .collect()
}

#[test]
fn renaming_follows_a_separator_after_the_folder_entries() {
    assert_eq!(
        labels(&menu(false, None, &folders(), None)),
        [
            Some("Open".to_owned()),
            Some("Open in a private window".to_owned()),
            None,
            Some("Pin".to_owned()),
            Some("Move to folder".to_owned()),
            None,
            Some("Rename…".to_owned()),
        ]
    );
}

#[test]
fn a_profile_with_a_name_of_its_own_is_offered_the_browsers_name_back() {
    let lines = menu(false, Some(FolderId(9)), &folders(), Some("Saltmarsh"));

    assert_eq!(
        (labels(&lines[5..]), actions(&lines[5..])),
        (
            vec![
                Some("Remove from folder".to_owned()),
                None,
                Some("Rename…".to_owned()),
                Some("Use the browser’s name, “Saltmarsh”".to_owned()),
            ],
            vec![
                (TileAction::Unfile, false),
                (TileAction::Rename, false),
                (TileAction::UseBrowsersName, false),
            ]
        )
    );
}

#[test]
fn a_long_browsers_name_is_cut_inside_its_quotation_marks() {
    let lines = menu(
        false,
        None,
        &folders(),
        Some("Client: a very long client name that will not fit"),
    );

    assert_eq!(
        labels(&lines).last().cloned().flatten(),
        Some("Use the browser’s name, “Client: a v…”".to_owned())
    );
}

#[test]
fn renaming_and_the_browsers_name_back_are_chosen_as_themselves() {
    assert_eq!(
        [TileAction::Rename, TileAction::UseBrowsersName]
            .map(|action| action.choice(&harbour(), None)),
        [Choice::Rename, Choice::UseBrowsersName]
    );
}

#[test]
fn opening_while_a_link_is_pending_carries_that_link_in_both_kinds_of_window() {
    let tide: Link = "https://larchmere.example/tide".parse().unwrap();

    assert_eq!(
        [TileAction::Open, TileAction::OpenPrivate]
            .map(|action| action.choice(&harbour(), Some(&tide))),
        [false, true].map(|private_window| Choice::Launch(LaunchRequest {
            private_window,
            link: Some(tide.clone()),
        }))
    );
}

const fn at(row: usize, sub: Option<usize>) -> Cursor {
    Cursor { row, sub }
}

#[test]
fn the_menu_keys_skip_separators_wrap_and_open_moving_at_the_current_folder() {
    let lines = menu(true, Some(FolderId(4)), &folders(), None);
    for (from, step, expected) in [
        (at(0, None), Some(Step::Down), at(1, None)),
        (at(1, None), Some(Step::Down), at(3, None)),
        (at(0, None), Some(Step::Up), at(7, None)),
        (at(3, None), Some(Step::Right), at(3, None)),
        (at(4, None), Some(Step::Right), at(4, Some(1))),
        (at(4, Some(1)), Some(Step::Down), at(4, Some(3))),
        (at(4, Some(0)), Some(Step::Up), at(4, Some(3))),
        (at(4, Some(1)), Some(Step::Left), at(4, None)),
        (at(0, None), None, at(4, Some(1))),
    ] {
        let moved = step.map_or_else(|| opened(&lines, from), |step| stepped(&lines, from, step));
        assert_eq!(moved, expected, "{step:?} from {from:?}");
    }
}
