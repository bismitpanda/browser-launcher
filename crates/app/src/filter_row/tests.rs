use browser_launcher_core::layout::{Folder, FolderIcon, FolderId, Layout};
use browser_launcher_core::session::Filter;

use super::{Entry, entries, surviving};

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
fn the_filter_row_offers_all_then_each_folder_in_the_layouts_order() {
    assert_eq!(
        entries(&filed()),
        [
            Entry {
                filter: Filter::Every,
                label: "All".to_owned(),
            },
            Entry {
                filter: Filter::Folder(FolderId(9)),
                label: "Tidewater".to_owned(),
            },
            Entry {
                filter: Filter::Folder(FolderId(4)),
                label: "Kiln".to_owned(),
            },
        ]
    );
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
