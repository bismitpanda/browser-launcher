use std::fs;

use browser_launcher_core::table::{
    BrowserEntry, Family, LaunchArguments, Linux, Macos, ProfileSelector, Windows,
};
use tempfile::TempDir;

pub const fn entry() -> BrowserEntry {
    BrowserEntry {
        id: "quillmere",
        name: "Quillmere",
        family: Family::Firefox,
        launch: LaunchArguments {
            profile: ProfileSelector::Separate { flag: "--quill" },
            private_window: "--hush",
        },
        linux: Linux {
            data_dirs: &[],
            executables: &["quillmere"],
            desktop_ids: &["quillmere.desktop"],
        },
        macos: Macos {
            data_dirs: &[],
            executables: &[],
            bundle_ids: &["org.quillmere.Quillmere"],
        },
        windows: Windows {
            data_dirs: &[],
            executables: &[],
        },
    }
}

pub fn folders(folders: &[&str]) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    for folder in folders {
        fs::create_dir_all(root.path().join(folder)).unwrap();
    }
    root
}
