use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use browser_launcher_core::DirectoryError;
use browser_launcher_core::catalog::{
    CatalogError, FolderRead, LONGEST_NAME, Origin, Profile, ProfileId, Source, cut_name,
    read_folder,
};
use browser_launcher_core::chromium::UserDataError;
use browser_launcher_core::firefox::{
    BrowserDirError, GroupDatabaseError, ProfileGroupsError, SkippedProfile,
};
use browser_launcher_core::icon::{Icon, IconKind};
use browser_launcher_core::installed::Command;
use browser_launcher_core::picture::{ArgbColor, Drawing, Paint, Picture};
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
        origin: Origin::Unlisted,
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

fn names(catalog: &FolderRead) -> Vec<(&str, &str)> {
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

    let catalog = read_folder(&source("Tidewater", Family::Chromium, &dir));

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

    let catalog = read_folder(&with_icon);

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

    let catalog = read_folder(&with_icon);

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

    let catalog = read_folder(&source("Kestrel", Family::Chromium, &dir));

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
                picture: Picture::Drawing {
                    drawing: Drawing::ChromiumPlaceholder,
                    paint: Some(Paint {
                        fill: ArgbColor(0xFFFF_C107),
                        ink: ArgbColor(0xFF00_0000),
                    }),
                },
                last_used: Some(UNIX_EPOCH + Duration::from_millis(1_650_000_000_250)),
                is_managed: false,
                local_name: None,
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
                picture: Picture::Drawing {
                    drawing: Drawing::ChromiumPlaceholder,
                    paint: Some(Paint {
                        fill: ArgbColor(0xFF2E_7D32),
                        ink: ArgbColor(0xFFFF_F8E1),
                    }),
                },
                last_used: Some(UNIX_EPOCH + Duration::from_millis(1_700_000_000_500)),
                is_managed: true,
                local_name: None,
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

    let catalog = read_folder(&source("Wolfsbane", Family::Firefox, &dir));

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
                picture: Picture::Drawing {
                    drawing: Drawing::Firefox("briefcase"),
                    paint: Some(Paint {
                        fill: ArgbColor(0xFF42_414D),
                        ink: ArgbColor(0xFFFB_FBFE),
                    }),
                },
                last_used: None,
                is_managed: false,
                local_name: None,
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
                picture: Picture::Drawing {
                    drawing: Drawing::Firefox("shopping"),
                    paint: Some(Paint {
                        fill: ArgbColor(0xFFFF_E9C8),
                        ink: ArgbColor(0xFF15_141A),
                    }),
                },
                last_used: None,
                is_managed: false,
                local_name: None,
                icon: None,
            },
        ]
    );
    assert!(catalog.failures.is_empty(), "{:?}", catalog.failures);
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

    let catalog = read_folder(&source("Wolfsbane", Family::Firefox, &dir));

    assert_eq!(names(&catalog), [("Wolfsbane", "Kiln Rota")]);
}

#[test]
fn a_chromium_source_whose_folder_does_not_exist_lists_nothing_and_reports_nothing() {
    let root = TempDir::new().unwrap();

    let catalog = read_folder(&source(
        "Kestrel",
        Family::Chromium,
        &root.path().join("Never Run"),
    ));

    assert!(catalog.profiles.is_empty(), "{:?}", catalog.profiles);
    assert!(catalog.failures.is_empty(), "{:?}", catalog.failures);
}

#[test]
fn a_firefox_source_whose_folder_does_not_exist_lists_nothing_and_reports_nothing() {
    let root = TempDir::new().unwrap();

    let catalog = read_folder(&source(
        "Wolfsbane",
        Family::Firefox,
        &root.path().join("Never Run"),
    ));

    assert!(catalog.profiles.is_empty(), "{:?}", catalog.profiles);
    assert!(catalog.failures.is_empty(), "{:?}", catalog.failures);
}

#[test]
fn a_chromium_folder_that_is_a_file_is_reported() {
    let root = TempDir::new().unwrap();
    let file = root.path().join("Tidewater");
    fs::write(&file, "").unwrap();

    let catalog = read_folder(&source("Kestrel", Family::Chromium, &file));

    assert!(catalog.profiles.is_empty(), "{:?}", catalog.profiles);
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
fn a_firefox_folder_that_is_a_file_is_reported() {
    let root = TempDir::new().unwrap();
    let file = root.path().join("Fernhollow");
    fs::write(&file, "").unwrap();

    let catalog = read_folder(&source("Wolfsbane", Family::Firefox, &file));

    assert!(catalog.profiles.is_empty(), "{:?}", catalog.profiles);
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

    let catalog = read_folder(&source("Wolfsbane", Family::Firefox, &dir));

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

    let catalog = read_folder(&source("Wolfsbane", Family::Firefox, &dir));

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
    assert!(!catalog.whole);
}

#[test]
fn a_folder_of_either_family_read_without_a_failure_is_read_whole() {
    let root = TempDir::new().unwrap();
    let firefox = firefox_dir(root.path(), "Fernhollow");
    let chromium = chromium_dir(root.path(), "Tidewater");

    let whole = [
        read_folder(&source("Wolfsbane", Family::Firefox, &firefox)).whole,
        read_folder(&source("Kestrel", Family::Chromium, &chromium)).whole,
    ];

    assert_eq!(whole, [true, true]);
}

#[test]
fn a_folder_that_does_not_exist_is_not_read_whole() {
    let root = TempDir::new().unwrap();

    let whole = [
        read_folder(&source(
            "Kestrel",
            Family::Chromium,
            &root.path().join("Never Run"),
        ))
        .whole,
        read_folder(&source(
            "Wolfsbane",
            Family::Firefox,
            &root.path().join("Never Run Either"),
        ))
        .whole,
    ];

    assert_eq!(whole, [false, false]);
}

#[test]
fn a_folder_that_cannot_be_read_is_not_read_whole() {
    let root = TempDir::new().unwrap();
    let chromium = root.path().join("Tidewater");
    fs::write(&chromium, "").unwrap();
    let firefox = root.path().join("Fernhollow");
    fs::write(&firefox, "").unwrap();

    let whole = [
        read_folder(&source("Kestrel", Family::Chromium, &chromium)).whole,
        read_folder(&source("Wolfsbane", Family::Firefox, &firefox)).whole,
    ];

    assert_eq!(whole, [false, false]);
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

    let catalog = read_folder(&source("Wolfsbane", Family::Firefox, &dir));

    assert!(!catalog.whole);
}

#[test]
fn a_signed_in_firefox_profile_carries_its_accounts_address() {
    let root = TempDir::new().unwrap();
    let dir = firefox_dir(root.path(), "Fernhollow");
    let kiln = dir.join("Profiles").join("r5t6y7u8.Kiln");
    fs::create_dir_all(&kiln).unwrap();
    fs::write(
        kiln.join("signedInUser.json"),
        r#"{"version":1,"accountData":{"email":"orrin.vale@kilnworks.example","uid":"9c1e5a3f7b2d4e6a8c0b1d3f5e7a9c2b","sessionToken":"5e7a9c2b"}}"#,
    )
    .unwrap();

    let catalog = read_folder(&source("Wolfsbane", Family::Firefox, &dir));

    assert_eq!(
        catalog
            .profiles
            .iter()
            .map(|profile| (profile.name.as_str(), profile.account.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("Kiln Rota", Some("orrin.vale@kilnworks.example")),
            ("Quarry Accounts", None)
        ]
    );
}

#[test]
fn a_firefox_profile_with_a_picture_of_its_own_carries_the_file_firefox_keeps() {
    let root = TempDir::new().unwrap();
    let dir = firefox_dir(root.path(), "Fernhollow");
    let avatar = "0b7e2c94-51d3-4a6f-9e8b-27c4f1a05d63";
    Connection::open(dir.join("Profile Groups").join("5be0c2d4.sqlite"))
        .unwrap()
        .execute(
            r#"UPDATE "Profiles" SET avatar = ?1 WHERE id = 6"#,
            [avatar],
        )
        .unwrap();
    let avatars = dir.join("Profile Groups").join("avatars");
    fs::create_dir_all(&avatars).unwrap();
    let mut picture = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    picture.extend(96_u32.to_be_bytes());
    picture.extend(96_u32.to_be_bytes());
    picture.extend([8, 6, 0, 0, 0]);
    fs::write(avatars.join(avatar), &picture).unwrap();

    let catalog = read_folder(&source("Wolfsbane", Family::Firefox, &dir));

    assert!(
        matches!(&catalog.profiles[1].picture, Picture::File { file, .. } if file.path == avatars.join(avatar)),
        "{:?}",
        catalog.profiles[1].picture
    );
}
