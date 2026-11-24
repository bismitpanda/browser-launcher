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
        actions(&menu(true, Some(FolderId(4)), &folders())),
        [
            (TileAction::Open, false),
            (TileAction::OpenPrivate, false),
            (TileAction::Unpin, false),
            (TileAction::File(FolderId(9)), false),
            (TileAction::File(FolderId(4)), true),
            (TileAction::NewFolder, false),
            (TileAction::Unfile, false),
        ]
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
    let lines = menu(true, Some(FolderId(4)), &folders());
    for (from, step, expected) in [
        (at(0, None), Some(Step::Down), at(1, None)),
        (at(1, None), Some(Step::Down), at(3, None)),
        (at(0, None), Some(Step::Up), at(5, None)),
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
