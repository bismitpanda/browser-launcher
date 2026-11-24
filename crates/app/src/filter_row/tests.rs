use browser_launcher_core::layout::{Folder, FolderIcon, FolderId, Layout};
use browser_launcher_core::session::Filter;
use gpui_kit::px;

use super::{entries, kept, surviving};

fn filed() -> Layout {
    Layout {
        folders: vec![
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
        ],
        ..Layout::default()
    }
}

#[test]
fn a_layout_without_folders_has_no_filter_row() {
    assert_eq!(entries(&Layout::default()), Vec::new());
}

#[test]
fn a_selected_folder_still_in_the_layout_stays_selected() {
    assert_eq!(
        surviving(Filter::Folder(FolderId(4)), &filed()),
        Filter::Folder(FolderId(4))
    );
}

#[test]
fn a_selected_folder_gone_from_the_layout_returns_the_selection_to_all() {
    assert_eq!(
        surviving(Filter::Folder(FolderId(5)), &filed()),
        Filter::Every
    );
}

#[test]
fn segments_that_fit_the_room_are_all_kept() {
    let widths = [px(60.), px(100.), px(80.)];

    assert_eq!(kept(&widths, px(4.), px(248.), |_| px(90.)), 3);
}

#[test]
fn segments_past_the_room_fold_into_the_more_segment_beside_those_kept() {
    let widths = [px(60.), px(100.), px(80.), px(120.), px(70.)];

    assert_eq!(kept(&widths, px(4.), px(300.), |_| px(90.)), 2);
}

#[test]
fn the_more_segment_grows_with_its_count_and_folds_one_more() {
    let widths = [px(60.), px(100.), px(80.), px(120.)];

    assert_eq!(
        kept(&widths, px(4.), px(258.), |hidden| [
            px(80.),
            px(90.),
            px(100.)
        ][hidden - 1]),
        2
    );
    assert_eq!(
        kept(&widths, px(4.), px(258.), |hidden| [
            px(100.),
            px(120.),
            px(140.)
        ][hidden - 1]),
        1
    );
}

#[test]
fn the_first_segment_is_kept_however_narrow_the_room() {
    let widths = [px(60.), px(100.)];

    assert_eq!(kept(&widths, px(4.), px(10.), |_| px(90.)), 1);
}
