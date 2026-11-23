use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::DirectoryError;
use browser_launcher_core::chromium::{
    LocalStateError, ProfileKey, UserDataError, read_user_data_dir,
};
use tempfile::TempDir;

const LOCAL_STATE: &str = r#"{
  "profile": {
    "info_cache": {
      "Profile 4": { "name": "Harbour Lights", "user_name": "tamsin.okoro@birchgate.example" }
    },
    "last_used": "Profile 4"
  }
}"#;

fn user_data_dir_holding(local_state: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("Local State"), local_state).unwrap();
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
fn a_directory_holding_local_state_yields_its_profiles() {
    let dir = user_data_dir_holding(LOCAL_STATE);

    let state = read_user_data_dir(dir.path()).unwrap();

    assert_eq!(
        state
            .profiles
            .iter()
            .map(|profile| (
                profile.key.as_str(),
                profile.name.as_str(),
                profile.account.as_deref()
            ))
            .collect::<Vec<_>>(),
        vec![(
            "Profile 4",
            "Harbour Lights",
            Some("tamsin.okoro@birchgate.example")
        )]
    );
    assert_eq!(state.last_used, Some(ProfileKey::new("Profile 4")));
}

#[test]
fn reading_a_directory_leaves_its_contents_unchanged() {
    let dir = user_data_dir_holding(LOCAL_STATE);
    let before = listing(dir.path());

    read_user_data_dir(dir.path()).unwrap();

    assert_eq!(listing(dir.path()), before);
    assert_eq!(
        fs::read_to_string(dir.path().join("Local State")).unwrap(),
        LOCAL_STATE
    );
}

#[test]
fn a_directory_that_does_not_exist_is_reported_as_missing() {
    let parent = TempDir::new().unwrap();
    let missing = parent.path().join("Vanished Browser");

    let result = read_user_data_dir(&missing);

    assert!(
        matches!(&result, Err(UserDataError::Directory(DirectoryError::Missing { path })) if *path == missing),
        "{result:?}"
    );
    assert!(!missing.exists());
}

#[test]
fn a_file_in_place_of_the_directory_is_reported_as_not_a_directory() {
    let parent = TempDir::new().unwrap();
    let file = parent.path().join("Browser Data");
    fs::write(&file, "plain text").unwrap();

    let result = read_user_data_dir(&file);

    assert!(
        matches!(&result, Err(UserDataError::Directory(DirectoryError::NotADirectory { path })) if *path == file),
        "{result:?}"
    );
}

#[test]
fn a_directory_without_local_state_is_not_a_chromium_directory() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("profiles.ini"), "[General]\n").unwrap();

    let result = read_user_data_dir(dir.path());

    assert!(
        matches!(&result, Err(UserDataError::NotChromiumDirectory { path }) if path == dir.path()),
        "{result:?}"
    );
    assert!(!dir.path().join("Local State").exists());
}

#[test]
fn a_local_state_that_cannot_be_read_is_reported_as_unreadable() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("Local State")).unwrap();

    let result = read_user_data_dir(dir.path());

    assert!(
        matches!(&result, Err(UserDataError::Unreadable { path, .. }) if *path == dir.path().join("Local State")),
        "{result:?}"
    );
}

#[test]
fn a_refused_document_is_reported_with_the_reason() {
    let dir = user_data_dir_holding(r#"{ "profile": { "last_used": "Profile 4" } }"#);

    let result = read_user_data_dir(dir.path());

    assert!(
        matches!(
            &result,
            Err(UserDataError::Refused { path, source: LocalStateError::NoInfoCache })
                if *path == dir.path().join("Local State")
        ),
        "{result:?}"
    );
}

#[test]
fn a_directory_below_a_file_is_reported_as_missing() {
    let parent = TempDir::new().unwrap();
    let file = parent.path().join("Browser Data");
    fs::write(&file, "plain text").unwrap();
    let below = file.join("Default");

    let result = read_user_data_dir(&below);

    assert!(
        matches!(&result, Err(UserDataError::Directory(DirectoryError::Missing { path })) if *path == below),
        "{result:?}"
    );
}
