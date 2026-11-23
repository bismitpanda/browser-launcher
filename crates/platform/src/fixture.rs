use std::ffi::OsString;
use std::path::Path;
use std::time::{Duration, Instant};
use std::{fs, thread};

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

pub const ARGUMENTS_TO_RECORD: [&str; 4] = [
    "--profile-directory=Profile 3",
    "say \"hello\" twice",
    "it's",
    "https://birchgate.example/ledger?week=12&sort=desc",
];

pub fn arguments_to_record() -> Vec<OsString> {
    ARGUMENTS_TO_RECORD
        .into_iter()
        .map(OsString::from)
        .collect()
}

pub fn recorded(dir: &Path) -> Vec<u8> {
    let record = dir.join("record");
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Ok(bytes) = fs::read(&record) {
            return bytes;
        }
        assert!(
            Instant::now() < deadline,
            "the stand-in wrote no record into {}",
            dir.display()
        );
        thread::sleep(Duration::from_millis(20));
    }
}

pub fn recorded_arguments(dir: &Path) -> Vec<String> {
    String::from_utf8(recorded(dir))
        .unwrap()
        .split_terminator('\0')
        .map(str::to_owned)
        .collect()
}

pub fn returns_while_running(start: impl FnOnce()) {
    let began = Instant::now();
    start();
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "starting took {:?}",
        began.elapsed()
    );
}
