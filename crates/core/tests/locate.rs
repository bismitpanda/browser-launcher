use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::locate::existing_dirs;
use browser_launcher_core::table::Location;
use tempfile::TempDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Base {
    Known,
    Unknown,
}

fn under(root: &Path) -> impl Fn(Base) -> Option<PathBuf> {
    move |base| match base {
        Base::Known => Some(root.to_path_buf()),
        Base::Unknown => None,
    }
}

fn root_with(folders: &[&str]) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    for folder in folders {
        fs::create_dir_all(root.path().join(folder)).unwrap();
    }
    root
}

#[test]
fn existing_folders_are_returned_in_the_order_of_their_locations() {
    let root = root_with(&["Alder/Wren", "Birch", "Cedar"]);
    let locations = [
        Location {
            base: Base::Known,
            relative: &["Cedar"],
        },
        Location {
            base: Base::Known,
            relative: &["Alder", "Wren"],
        },
        Location {
            base: Base::Known,
            relative: &["Birch"],
        },
    ];

    let found = existing_dirs(&locations, under(root.path()));

    assert_eq!(
        found,
        vec![
            root.path().join("Cedar"),
            root.path().join("Alder").join("Wren"),
            root.path().join("Birch"),
        ]
    );
}

#[test]
fn a_location_under_an_unresolved_base_is_skipped_and_the_rest_are_returned() {
    let root = root_with(&["Cedar", "Birch"]);
    let locations = [
        Location {
            base: Base::Unknown,
            relative: &["Cedar"],
        },
        Location {
            base: Base::Known,
            relative: &["Birch"],
        },
    ];

    let found = existing_dirs(&locations, under(root.path()));

    assert_eq!(found, vec![root.path().join("Birch")]);
}

#[test]
fn a_location_whose_folder_is_absent_is_skipped_and_not_created() {
    let root = root_with(&["Birch"]);
    let locations = [
        Location {
            base: Base::Known,
            relative: &["Alder", "Wren"],
        },
        Location {
            base: Base::Known,
            relative: &["Birch"],
        },
    ];

    let found = existing_dirs(&locations, under(root.path()));

    assert_eq!(found, vec![root.path().join("Birch")]);
    assert!(!root.path().join("Alder").exists());
}

#[test]
fn a_location_that_names_a_file_is_skipped() {
    let root = root_with(&["Birch"]);
    fs::write(root.path().join("Cedar"), "Quillmere").unwrap();
    let locations = [
        Location {
            base: Base::Known,
            relative: &["Cedar"],
        },
        Location {
            base: Base::Known,
            relative: &["Birch"],
        },
    ];

    let found = existing_dirs(&locations, under(root.path()));

    assert_eq!(found, vec![root.path().join("Birch")]);
}
