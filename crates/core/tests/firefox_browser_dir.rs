use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::DirectoryError;
use browser_launcher_core::firefox::{
    BrowserDirError, FirefoxProfile, ProfilesIniError, read_browser_dir,
};
use tempfile::TempDir;

const PROFILES_INI: &str = "\
[Profile0]
Name=Saltmarsh Archive
IsRelative=1
Path=Profiles/w0b1x2c3.Saltmarsh
StoreID=3fa61c9e
Default=1

[General]
StartWithLastProfile=0
Version=2
";

fn browser_dir_holding(profiles_ini: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("profiles.ini"), profiles_ini).unwrap();
    dir
}

fn listing(dir: &Path) -> Vec<(PathBuf, u64)> {
    let mut entries: Vec<(PathBuf, u64)> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (entry.path(), entry.metadata().unwrap().len())
        })
        .collect();
    entries.sort();
    entries
}

#[test]
fn a_directory_holding_profiles_ini_yields_its_profiles_inside_that_directory() {
    let dir = browser_dir_holding(PROFILES_INI);

    let profiles = read_browser_dir(dir.path()).unwrap();

    assert_eq!(
        profiles,
        vec![FirefoxProfile {
            name: "Saltmarsh Archive".to_owned(),
            directory: dir.path().join("Profiles").join("w0b1x2c3.Saltmarsh"),
            is_default: true,
            store_id: Some("3fa61c9e".to_owned()),
            browser_order: 0,
        }]
    );
}

#[test]
fn reading_a_directory_leaves_its_contents_unchanged() {
    let dir = browser_dir_holding(PROFILES_INI);
    let before = listing(dir.path());

    read_browser_dir(dir.path()).unwrap();

    assert_eq!(listing(dir.path()), before);
    assert_eq!(
        fs::read_to_string(dir.path().join("profiles.ini")).unwrap(),
        PROFILES_INI
    );
}

#[test]
fn a_directory_that_does_not_exist_is_reported_as_missing() {
    let parent = TempDir::new().unwrap();
    let missing = parent.path().join("Vanished Browser");

    let result = read_browser_dir(&missing);

    assert!(
        matches!(&result, Err(BrowserDirError::Directory(DirectoryError::Missing { path })) if *path == missing),
        "{result:?}"
    );
    assert!(!missing.exists());
}

#[test]
fn a_file_in_place_of_the_directory_is_reported_as_not_a_directory() {
    let parent = TempDir::new().unwrap();
    let file = parent.path().join("Browser Data");
    fs::write(&file, "plain text").unwrap();

    let result = read_browser_dir(&file);

    assert!(
        matches!(&result, Err(BrowserDirError::Directory(DirectoryError::NotADirectory { path })) if *path == file),
        "{result:?}"
    );
}

#[test]
fn a_directory_without_profiles_ini_is_not_a_firefox_directory() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("Local State"), "{}").unwrap();

    let result = read_browser_dir(dir.path());

    assert!(
        matches!(&result, Err(BrowserDirError::NotFirefoxDirectory { path }) if path == dir.path()),
        "{result:?}"
    );
    assert!(!dir.path().join("profiles.ini").exists());
}

#[test]
fn a_profiles_ini_that_cannot_be_read_is_reported_as_unreadable() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("profiles.ini")).unwrap();

    let result = read_browser_dir(dir.path());

    assert!(
        matches!(&result, Err(BrowserDirError::Unreadable { path, .. }) if *path == dir.path().join("profiles.ini")),
        "{result:?}"
    );
}

#[test]
fn a_refused_document_is_reported_with_the_reason() {
    let dir = browser_dir_holding("Name=Saltmarsh Archive\nPath=Profiles/w0b1x2c3.Saltmarsh\n");

    let result = read_browser_dir(dir.path());

    assert!(
        matches!(
            &result,
            Err(BrowserDirError::Refused { path, source: ProfilesIniError::NoSection })
                if *path == dir.path().join("profiles.ini")
        ),
        "{result:?}"
    );
}
