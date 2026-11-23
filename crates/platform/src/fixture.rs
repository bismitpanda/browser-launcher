use std::fs;
use std::path::Path;

use browser_launcher_core::table::{
    BrowserEntry, Family, LaunchArguments, Linux, Macos, Native, ProfileSelector, Windows,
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
            native: Native {
                data_dirs: &[],
                executables: &["quillmere"],
                desktop_ids: &["quillmere.desktop"],
            },
            packages: &[],
        },
        macos: Macos {
            data_dirs: &[],
            executables: &[],
            bundle_ids: &["org.quillmere.Quillmere"],
        },
        windows: Windows {
            data_dirs: &[],
            executables: &[],
            executable_name: None,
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

pub fn file(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

pub fn chromium_dir(dir: &Path) {
    file(
        &dir.join("Local State"),
        r#"{ "profile": { "info_cache": { "Profile 2": { "name": "Saltmarsh" } } } }"#,
    );
}

pub fn firefox_dir(dir: &Path) {
    file(
        &dir.join("profiles.ini"),
        "[Profile0]\nName=Lanternfish\nPath=x7k2.lanternfish\n",
    );
}
