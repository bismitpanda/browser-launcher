use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::installed::Identifier;
use browser_launcher_core::locate::{existing_dirs, linux_data_dirs};
use browser_launcher_core::table::{Linux, LinuxBase, Location, Native, Package, Sandbox};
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

const NATIVE_DIRS: &[Location<LinuxBase>] = &[
    Location {
        base: LinuxBase::XdgConfigHome,
        relative: &["marrowby"],
    },
    Location {
        base: LinuxBase::Home,
        relative: &[".marrowby"],
    },
];

const FLATPAK_DIR: Location<LinuxBase> = Location {
    base: LinuxBase::Home,
    relative: &[".var", "app", "org.marrowby.Marrowby", ".marrowby"],
};

const SNAP_DIR: Location<LinuxBase> = Location {
    base: LinuxBase::Home,
    relative: &["snap", "marrowby", "common", ".marrowby"],
};

const MARROWBY: Linux = Linux {
    native: Native {
        data_dirs: NATIVE_DIRS,
        executables: &["marrowby-bin"],
        desktop_ids: &["marrowby.desktop", "marrowby-nightly.desktop"],
    },
    packages: &[
        Package {
            sandbox: Sandbox::Flatpak,
            desktop_id: "org.marrowby.Marrowby.desktop",
            data_dir: Some(FLATPAK_DIR),
        },
        Package {
            sandbox: Sandbox::Snap,
            desktop_id: "marrowby_marrowby.desktop",
            data_dir: Some(SNAP_DIR),
        },
        Package {
            sandbox: Sandbox::Flatpak,
            desktop_id: "org.marrowby.Unproven.desktop",
            data_dir: None,
        },
    ],
};

#[test]
fn an_executable_found_on_path_reads_the_native_folders() {
    let read = linux_data_dirs(&MARROWBY, Identifier::ExecutableName("marrowby-bin"));

    assert_eq!(read, NATIVE_DIRS);
}

#[test]
fn a_native_desktop_id_reads_the_native_folders() {
    let read = linux_data_dirs(&MARROWBY, Identifier::DesktopId("marrowby-nightly.desktop"));

    assert_eq!(read, NATIVE_DIRS);
}

#[test]
fn a_flatpak_desktop_id_reads_only_its_flatpak_folder() {
    let read = linux_data_dirs(
        &MARROWBY,
        Identifier::DesktopId("org.marrowby.Marrowby.desktop"),
    );

    assert_eq!(read, [FLATPAK_DIR]);
}

#[test]
fn a_snap_desktop_id_reads_only_its_snap_folder() {
    let read = linux_data_dirs(
        &MARROWBY,
        Identifier::DesktopId("marrowby_marrowby.desktop"),
    );

    assert_eq!(read, [SNAP_DIR]);
}

#[test]
fn a_package_with_no_confirmed_folder_reads_no_folder() {
    let read = linux_data_dirs(
        &MARROWBY,
        Identifier::DesktopId("org.marrowby.Unproven.desktop"),
    );

    assert_eq!(read, []);
}

#[test]
fn a_desktop_id_the_entry_does_not_hold_reads_no_folder() {
    let read = linux_data_dirs(&MARROWBY, Identifier::DesktopId("thornbury.desktop"));

    assert_eq!(read, []);
}

#[test]
fn an_identifier_of_another_system_reads_no_linux_folder() {
    let read = linux_data_dirs(&MARROWBY, Identifier::BundleId("org.marrowby.Marrowby"));

    assert_eq!(read, []);
}
