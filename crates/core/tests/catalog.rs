use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use browser_launcher_core::DirectoryError;
use browser_launcher_core::catalog::{
    Catalog, CatalogError, FirefoxPicture, LONGEST_NAME, Picture, Profile, ProfileId, Source,
    cut_name, read_catalog,
};
use browser_launcher_core::chromium::{ArgbColor, Mark, ProfilePicture, UserDataError};
use browser_launcher_core::firefox::{
    BrowserDirError, GroupDatabaseError, ProfileGroupsError, SkippedProfile,
};
use browser_launcher_core::icon::{Icon, IconKind};
use browser_launcher_core::installed::Command;
use browser_launcher_core::table::{Family, LaunchArguments, ProfileSelector};
use proptest::prelude::*;
use rusqlite::Connection;
use tempfile::TempDir;
use unicode_segmentation::UnicodeSegmentation;

const LOCAL_STATE: &str = r#"{
  "profile": {
    "info_cache": {
      "Default": {
        "name": "Saltmarsh Ledger",
        "active_time": 1650000000.25,
        "is_using_default_avatar": false,
        "default_avatar_fill_color": -16121,
        "default_avatar_stroke_color": -16777216
      },
      "Profile 7": {
        "name": "Harbour Lights",
        "user_name": "tamsin.okoro@birchgate.example",
        "gaia_name": "Tamsin Okoro",
        "active_time": 1700000000.5,
        "is_managed": 1,
        "is_using_default_avatar": false,
        "default_avatar_fill_color": -13730510,
        "default_avatar_stroke_color": -1823
      }
    },
    "profiles_order": ["Profile 7", "Default"]
  }
}"#;

const PROFILES_INI: &str = "\
[Profile0]
Name=Kiln Rota
IsRelative=1
Path=Profiles/r5t6y7u8.Kiln
StoreID=5be0c2d4
";

const PROFILES_TABLE: &str = r#"CREATE TABLE "Profiles" (id INTEGER NOT NULL, path TEXT NOT NULL UNIQUE, name TEXT NOT NULL, avatar TEXT NOT NULL, themeId TEXT NOT NULL, themeFg TEXT NOT NULL, themeBg TEXT NOT NULL, PRIMARY KEY(id));
INSERT INTO "Profiles" VALUES (2, 'Profiles/r5t6y7u8.Kiln', 'Kiln Rota', 'briefcase', 'alpenglow@mozilla.org', '#fbfbfe', '#42414d');
INSERT INTO "Profiles" VALUES (6, 'Profiles/a1s2d3f4.Quarry', 'Quarry Accounts', 'shopping', 'lush-bold@mozilla.org', 'rgb(21,20,26)', 'rgb(255,233,200)');"#;

const PERCH: LaunchArguments = LaunchArguments {
    profile: ProfileSelector::Separate { flag: "--perch" },
    private_window: "--hood",
};

fn command(program: &str) -> Command {
    Command {
        program: PathBuf::from(program),
        leading_arguments: vec!["run".to_owned(), "org.kestrel.Kestrel".to_owned()],
    }
}

fn source(browser: &str, family: Family, data_dir: &Path) -> Source {
    Source {
        browser: browser.to_owned(),
        family,
        launch: PERCH,
        command: command(&format!("/opt/{}/run", browser.to_lowercase())),
        data_dir: data_dir.to_path_buf(),
        icon: None,
    }
}

fn chromium_dir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("Local State"), LOCAL_STATE).unwrap();
    dir
}

fn firefox_dir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(dir.join("Profile Groups")).unwrap();
    fs::write(dir.join("profiles.ini"), PROFILES_INI).unwrap();
    Connection::open(dir.join("Profile Groups").join("5be0c2d4.sqlite"))
        .unwrap()
        .execute_batch(PROFILES_TABLE)
        .unwrap();
    dir
}

fn names(catalog: &Catalog) -> Vec<(&str, &str)> {
    catalog
        .profiles
        .iter()
        .map(|profile| (profile.browser.as_str(), profile.name.as_str()))
        .collect()
}

fn kestrel_icon() -> Icon {
    Icon {
        kind: IconKind::Png,
        bytes: b"\x89PNG\r\n\x1a\nkestrel".as_slice().into(),
    }
}

fn any_name() -> impl Strategy<Value = String> {
    let marked = format!("w{}", "\u{301}".repeat(40));
    let swamped = format!("w{}", "\u{301}".repeat(600));
    prop::collection::vec(
        prop::sample::select(vec![
            "w".to_owned(),
            "é".to_owned(),
            "e\u{301}".to_owned(),
            "\u{1F468}\u{200D}\u{1F467}".to_owned(),
            " ".to_owned(),
            marked,
            swamped,
        ]),
        0..700,
    )
    .prop_map(|pieces| pieces.concat())
}

proptest! {
    #[test]
    fn a_cut_name_is_the_longest_start_of_whole_letters_within_the_longest_code_point_count(
        name in any_name()
    ) {
        let cut = cut_name(&name);
        let next = name[cut.len()..].graphemes(true).next();

        prop_assert!(name.starts_with(cut));
        prop_assert!(cut.chars().count() <= LONGEST_NAME);
        prop_assert!(
            cut.len() == name.len()
                || name.grapheme_indices(true).any(|(at, _)| at == cut.len())
        );
        prop_assert!(next.is_none_or(|next| cut.chars().count() + next.chars().count() > LONGEST_NAME));
    }
}

#[test]
fn a_name_starting_with_a_letter_longer_than_the_longest_is_cut_to_nothing() {
    let name = format!("w{} Saltmarsh", "\u{301}".repeat(LONGEST_NAME));

    assert_eq!(cut_name(&name), "");
}

#[test]
fn a_profile_name_longer_than_the_longest_is_cut_when_read() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("Tidewater");
    fs::create_dir_all(&dir).unwrap();
    let name = "Saltmarsh ".repeat(60);
    fs::write(
        dir.join("Local State"),
        format!(r#"{{"profile":{{"info_cache":{{"Default":{{"name":"{name}"}}}}}}}}"#),
    )
    .unwrap();

    let catalog = read_catalog(&[source("Tidewater", Family::Chromium, &dir)]);

    assert_eq!(catalog.profiles[0].name, name[..LONGEST_NAME]);
}

#[test]
fn each_profile_of_a_source_carries_the_sources_icon() {
    let root = TempDir::new().unwrap();
    let dir = chromium_dir(root.path(), "Tidewater");
    let with_icon = Source {
        icon: Some(kestrel_icon()),
        ..source("Kestrel", Family::Chromium, &dir)
    };

    let catalog = read_catalog(&[with_icon]);

    assert_eq!(
        catalog
            .profiles
            .iter()
            .map(|profile| (profile.name.as_str(), profile.icon.clone()))
            .collect::<Vec<_>>(),
        [
            ("Saltmarsh Ledger", Some(kestrel_icon())),
            ("Harbour Lights", Some(kestrel_icon())),
        ]
    );
}

#[test]
fn the_profiles_of_a_source_share_the_bytes_of_its_icon_rather_than_copying_them() {
    let root = TempDir::new().unwrap();
    let dir = chromium_dir(root.path(), "Tidewater");
    let icon = kestrel_icon();
    let with_icon = Source {
        icon: Some(icon.clone()),
        ..source("Kestrel", Family::Chromium, &dir)
    };

    let catalog = read_catalog(&[with_icon]);

    assert!(catalog.profiles.iter().all(|profile| {
        profile
            .icon
            .as_ref()
            .is_some_and(|carried| Arc::ptr_eq(&carried.bytes, &icon.bytes))
    }));
}

#[test]
fn a_chromium_source_lists_each_profile_with_what_a_launch_needs() {
    let root = TempDir::new().unwrap();
    let dir = chromium_dir(root.path(), "Tidewater");

    let catalog = read_catalog(&[source("Kestrel", Family::Chromium, &dir)]);

    assert_eq!(
        catalog.profiles,
        vec![
            Profile {
                id: ProfileId {
                    data_dir: dir.clone(),
                    selector: "Default".into(),
                },
                browser: "Kestrel".to_owned(),
                family: Family::Chromium,
                launch: PERCH,
                command: command("/opt/kestrel/run"),
                name: "Saltmarsh Ledger".to_owned(),
                account: None,
                account_name: None,
                picture: Picture::Chromium(ProfilePicture::Mark(Mark {
                    initial: "S".to_owned(),
                    fill: ArgbColor(0xFFFF_C107),
                    letter: ArgbColor(0xFF00_0000),
                })),
                last_used: Some(UNIX_EPOCH + Duration::from_millis(1_650_000_000_250)),
                is_managed: false,
                icon: None,
            },
            Profile {
                id: ProfileId {
                    data_dir: dir,
                    selector: "Profile 7".into(),
                },
                browser: "Kestrel".to_owned(),
                family: Family::Chromium,
                launch: PERCH,
                command: command("/opt/kestrel/run"),
                name: "Harbour Lights".to_owned(),
                account: Some("tamsin.okoro@birchgate.example".to_owned()),
                account_name: Some("Tamsin Okoro".to_owned()),
                picture: Picture::Chromium(ProfilePicture::Mark(Mark {
                    initial: "H".to_owned(),
                    fill: ArgbColor(0xFF2E_7D32),
                    letter: ArgbColor(0xFFFF_F8E1),
                })),
                last_used: Some(UNIX_EPOCH + Duration::from_millis(1_700_000_000_500)),
                is_managed: true,
                icon: None,
            },
        ]
    );
    assert!(catalog.failures.is_empty(), "{:?}", catalog.failures);
}

#[test]
fn a_firefox_source_lists_each_profile_with_its_directory_as_the_selector_and_its_avatar() {
    let root = TempDir::new().unwrap();
    let dir = firefox_dir(root.path(), "Fernhollow");

    let catalog = read_catalog(&[source("Wolfsbane", Family::Firefox, &dir)]);

    assert_eq!(
        catalog.profiles,
        vec![
            Profile {
                id: ProfileId {
                    data_dir: dir.clone(),
                    selector: dir.join("Profiles").join("r5t6y7u8.Kiln").into(),
                },
                browser: "Wolfsbane".to_owned(),
                family: Family::Firefox,
                launch: PERCH,
                command: command("/opt/wolfsbane/run"),
                name: "Kiln Rota".to_owned(),
                account: None,
                account_name: None,
                picture: Picture::Firefox(FirefoxPicture {
                    avatar: Some("briefcase".to_owned()),
                    theme_foreground: Some("#fbfbfe".to_owned()),
                    theme_background: Some("#42414d".to_owned()),
                }),
                last_used: None,
                is_managed: false,
                icon: None,
            },
            Profile {
                id: ProfileId {
                    data_dir: dir.clone(),
                    selector: dir.join("Profiles").join("a1s2d3f4.Quarry").into(),
                },
                browser: "Wolfsbane".to_owned(),
                family: Family::Firefox,
                launch: PERCH,
                command: command("/opt/wolfsbane/run"),
                name: "Quarry Accounts".to_owned(),
                account: None,
                account_name: None,
                picture: Picture::Firefox(FirefoxPicture {
                    avatar: Some("shopping".to_owned()),
                    theme_foreground: Some("rgb(21,20,26)".to_owned()),
                    theme_background: Some("rgb(255,233,200)".to_owned()),
                }),
                last_used: None,
                is_managed: false,
                icon: None,
            },
        ]
    );
    assert!(catalog.failures.is_empty(), "{:?}", catalog.failures);
}

#[test]
fn the_profiles_of_each_source_follow_those_of_the_source_before_it() {
    let root = TempDir::new().unwrap();
    let firefox = firefox_dir(root.path(), "Fernhollow");
    let chromium = chromium_dir(root.path(), "Tidewater");

    let catalog = read_catalog(&[
        source("Wolfsbane", Family::Firefox, &firefox),
        source("Kestrel", Family::Chromium, &chromium),
    ]);

    assert_eq!(
        names(&catalog),
        [
            ("Wolfsbane", "Kiln Rota"),
            ("Wolfsbane", "Quarry Accounts"),
            ("Kestrel", "Saltmarsh Ledger"),
            ("Kestrel", "Harbour Lights"),
        ]
    );
}

#[test]
fn a_folder_claimed_by_two_sources_that_cannot_be_read_is_reported_once_for_the_first() {
    let root = TempDir::new().unwrap();
    let file = root.path().join("Tidewater");
    fs::write(&file, "").unwrap();

    let catalog = read_catalog(&[
        source("Kestrel", Family::Chromium, &file),
        source("Kestrel Flatpak", Family::Chromium, &file),
    ]);

    assert!(
        matches!(
            catalog.failures.as_slice(),
            [CatalogError::Chromium { browser, .. }] if browser == "Kestrel"
        ),
        "{:?}",
        catalog.failures
    );
}

#[test]
fn a_profile_directory_listed_twice_in_one_folder_is_listed_once() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("Fernhollow");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("profiles.ini"),
        "[Profile0]\nName=Kiln Rota\nPath=Profiles/r5t6y7u8.Kiln\n\n\
         [Profile1]\nName=Kiln Copy\nPath=Profiles/r5t6y7u8.Kiln\n",
    )
    .unwrap();

    let catalog = read_catalog(&[source("Wolfsbane", Family::Firefox, &dir)]);

    assert_eq!(names(&catalog), [("Wolfsbane", "Kiln Rota")]);
}

#[test]
fn a_chromium_source_whose_folder_does_not_exist_lists_nothing_and_reports_nothing() {
    let root = TempDir::new().unwrap();

    let catalog = read_catalog(&[source(
        "Kestrel",
        Family::Chromium,
        &root.path().join("Never Run"),
    )]);

    assert!(catalog.profiles.is_empty(), "{:?}", catalog.profiles);
    assert!(catalog.failures.is_empty(), "{:?}", catalog.failures);
}

#[test]
fn a_firefox_source_whose_folder_does_not_exist_lists_nothing_and_reports_nothing() {
    let root = TempDir::new().unwrap();

    let catalog = read_catalog(&[source(
        "Wolfsbane",
        Family::Firefox,
        &root.path().join("Never Run"),
    )]);

    assert!(catalog.profiles.is_empty(), "{:?}", catalog.profiles);
    assert!(catalog.failures.is_empty(), "{:?}", catalog.failures);
}

#[test]
fn a_chromium_source_whose_folder_is_a_file_is_reported_and_the_other_sources_are_listed() {
    let root = TempDir::new().unwrap();
    let file = root.path().join("Tidewater");
    fs::write(&file, "").unwrap();
    let firefox = firefox_dir(root.path(), "Fernhollow");

    let catalog = read_catalog(&[
        source("Kestrel", Family::Chromium, &file),
        source("Wolfsbane", Family::Firefox, &firefox),
    ]);

    assert_eq!(
        names(&catalog),
        [("Wolfsbane", "Kiln Rota"), ("Wolfsbane", "Quarry Accounts")]
    );
    assert!(
        matches!(
            catalog.failures.as_slice(),
            [CatalogError::Chromium {
                browser,
                data_dir,
                source: UserDataError::Directory(DirectoryError::NotADirectory { .. }),
            }] if browser == "Kestrel" && *data_dir == file
        ),
        "{:?}",
        catalog.failures
    );
}

#[test]
fn a_firefox_source_whose_folder_is_a_file_is_reported_and_the_other_sources_are_listed() {
    let root = TempDir::new().unwrap();
    let file = root.path().join("Fernhollow");
    fs::write(&file, "").unwrap();
    let chromium = chromium_dir(root.path(), "Tidewater");

    let catalog = read_catalog(&[
        source("Wolfsbane", Family::Firefox, &file),
        source("Kestrel", Family::Chromium, &chromium),
    ]);

    assert_eq!(
        names(&catalog),
        [
            ("Kestrel", "Saltmarsh Ledger"),
            ("Kestrel", "Harbour Lights")
        ]
    );
    assert!(
        matches!(
            catalog.failures.as_slice(),
            [CatalogError::Firefox {
                browser,
                data_dir,
                source: BrowserDirError::Directory(DirectoryError::NotADirectory { .. }),
            }] if browser == "Wolfsbane" && *data_dir == file
        ),
        "{:?}",
        catalog.failures
    );
}

#[test]
fn a_firefox_group_database_that_cannot_be_read_is_reported_and_the_listed_profiles_are_kept() {
    let root = TempDir::new().unwrap();
    let dir = firefox_dir(root.path(), "Fernhollow");
    let database = dir.join("Profile Groups").join("5be0c2d4.sqlite");
    fs::write(&database, "not a database at all").unwrap();

    let catalog = read_catalog(&[source("Wolfsbane", Family::Firefox, &dir)]);

    assert_eq!(names(&catalog), [("Wolfsbane", "Kiln Rota")]);
    assert!(
        matches!(
            catalog.failures.as_slice(),
            [CatalogError::ProfileGroup {
                browser,
                data_dir,
                source: ProfileGroupsError::Database(GroupDatabaseError::Unreadable { path, .. }),
            }] if browser == "Wolfsbane" && *data_dir == dir && *path == database
        ),
        "{:?}",
        catalog.failures
    );
}

#[test]
fn a_firefox_profile_skipped_for_its_path_is_reported_and_its_folder_is_not_read_whole() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("Fernhollow");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("profiles.ini"),
        "[Profile0]\nName=Kiln Rota\nPath=Profiles/r5t6y7u8.Kiln\n\n\
         [Profile1]\nName=Quarry Accounts\nIsRelative=0\nPath=Profiles/a1s2d3f4.Quarry\n",
    )
    .unwrap();

    let catalog = read_catalog(&[source("Wolfsbane", Family::Firefox, &dir)]);

    assert_eq!(names(&catalog), [("Wolfsbane", "Kiln Rota")]);
    assert!(
        matches!(
            catalog.failures.as_slice(),
            [CatalogError::Skipped { browser, data_dir, profile }]
                if browser == "Wolfsbane"
                    && *data_dir == dir
                    && *profile == SkippedProfile {
                        name: "Quarry Accounts".to_owned(),
                        written: "Profiles/a1s2d3f4.Quarry".to_owned(),
                    }
        ),
        "{:?}",
        catalog.failures
    );
    assert_eq!(catalog.read_whole, BTreeSet::new());
}

#[test]
fn a_folder_named_again_through_a_parent_reference_is_read_once_by_its_first_source() {
    let root = TempDir::new().unwrap();
    let dir = chromium_dir(root.path(), "Tidewater");
    fs::create_dir(dir.join("Default")).unwrap();

    let catalog = read_catalog(&[
        source("Kestrel", Family::Chromium, &dir),
        source(
            "Heronwick",
            Family::Chromium,
            &dir.join("Default").join(".."),
        ),
    ]);

    assert_eq!(
        names(&catalog),
        [
            ("Kestrel", "Saltmarsh Ledger"),
            ("Kestrel", "Harbour Lights")
        ]
    );
}

#[test]
fn every_folder_read_without_a_failure_is_read_whole() {
    let root = TempDir::new().unwrap();
    let firefox = firefox_dir(root.path(), "Fernhollow");
    let chromium = chromium_dir(root.path(), "Tidewater");

    let catalog = read_catalog(&[
        source("Wolfsbane", Family::Firefox, &firefox),
        source("Kestrel", Family::Chromium, &chromium),
    ]);

    assert_eq!(
        catalog.read_whole,
        BTreeSet::from([
            root.path().join("Fernhollow"),
            root.path().join("Tidewater")
        ])
    );
}

#[test]
fn a_folder_that_does_not_exist_is_not_read_whole() {
    let root = TempDir::new().unwrap();

    let catalog = read_catalog(&[
        source("Kestrel", Family::Chromium, &root.path().join("Never Run")),
        source(
            "Wolfsbane",
            Family::Firefox,
            &root.path().join("Never Run Either"),
        ),
    ]);

    assert_eq!(catalog.read_whole, BTreeSet::new());
}

#[test]
fn a_folder_that_cannot_be_read_is_not_read_whole() {
    let root = TempDir::new().unwrap();
    let chromium = root.path().join("Tidewater");
    fs::write(&chromium, "").unwrap();
    let firefox = root.path().join("Fernhollow");
    fs::write(&firefox, "").unwrap();

    let catalog = read_catalog(&[
        source("Kestrel", Family::Chromium, &chromium),
        source("Wolfsbane", Family::Firefox, &firefox),
    ]);

    assert_eq!(catalog.read_whole, BTreeSet::new());
}

#[test]
fn a_firefox_folder_whose_group_database_cannot_be_read_is_not_read_whole() {
    let root = TempDir::new().unwrap();
    let dir = firefox_dir(root.path(), "Fernhollow");
    fs::write(
        dir.join("Profile Groups").join("5be0c2d4.sqlite"),
        "not a database at all",
    )
    .unwrap();

    let catalog = read_catalog(&[source("Wolfsbane", Family::Firefox, &dir)]);

    assert_eq!(catalog.read_whole, BTreeSet::new());
}

#[test]
fn a_failure_in_one_folder_leaves_the_folders_read_after_it_read_whole() {
    let root = TempDir::new().unwrap();
    let file = root.path().join("Tidewater");
    fs::write(&file, "").unwrap();
    let firefox = firefox_dir(root.path(), "Fernhollow");

    let catalog = read_catalog(&[
        source("Kestrel", Family::Chromium, &file),
        source("Wolfsbane", Family::Firefox, &firefox),
    ]);

    assert_eq!(
        catalog.read_whole,
        BTreeSet::from([root.path().join("Fernhollow")])
    );
}
