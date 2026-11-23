use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::DirectoryError;
use browser_launcher_core::firefox::{
    BrowserDirError, FirefoxProfile, FirefoxProfiles, GroupDatabaseError, ProfileGroupsError,
    ProfilesIniError, read_browser_dir,
};
use rusqlite::Connection;
use tempfile::TempDir;

const PROFILES_INI: &str = "\
[Profile0]
Name=Saltmarsh Archive
IsRelative=1
Path=Profiles/w0b1x2c3.Saltmarsh
StoreID=3fa61c9e
Default=1

[Profile1]
Name=Kiln Rota
IsRelative=1
Path=Profiles/r5t6y7u8.Kiln

[General]
StartWithLastProfile=0
Version=2
";

const PROFILES_TABLE: &str = r#"CREATE TABLE "Profiles" (id INTEGER NOT NULL, path TEXT NOT NULL UNIQUE, name TEXT NOT NULL, avatar TEXT NOT NULL, themeId TEXT NOT NULL, themeFg TEXT NOT NULL, themeBg TEXT NOT NULL, PRIMARY KEY(id));"#;

const QUARRY_ROW: &str = "(5, 'Profiles/a1s2d3f4.Quarry', 'Quarry Accounts', 'shopping', 'alpenglow@mozilla.org', '#fbfbfe', '#42414d')";
const HERON_ROW: &str = "(9, 'Profiles/e3d4c5b6.Heron', 'Heron Watch', 'flower', 'lush-bold@mozilla.org', 'rgb(21,20,26)', 'rgb(255,233,200)')";

fn browser_dir_holding(profiles_ini: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("profiles.ini"), profiles_ini).unwrap();
    dir
}

fn profile_groups(browser_dir: &Path) -> PathBuf {
    let groups = browser_dir.join("Profile Groups");
    fs::create_dir_all(&groups).unwrap();
    groups
}

fn group_database(browser_dir: &Path, store_id: &str, rows: &[&str]) -> PathBuf {
    let database = profile_groups(browser_dir).join(format!("{store_id}.sqlite"));
    let connection = Connection::open(&database).unwrap();
    connection.execute_batch(PROFILES_TABLE).unwrap();
    for row in rows {
        connection
            .execute_batch(&format!(r#"INSERT INTO "Profiles" VALUES {row};"#))
            .unwrap();
    }
    database
}

fn saltmarsh(dir: &Path, browser_order: usize) -> FirefoxProfile {
    FirefoxProfile {
        name: "Saltmarsh Archive".to_owned(),
        directory: dir.join("Profiles").join("w0b1x2c3.Saltmarsh"),
        is_default: true,
        store_id: Some("3fa61c9e".to_owned()),
        browser_order,
        avatar: None,
        theme_foreground: None,
        theme_background: None,
    }
}

fn kiln(dir: &Path, browser_order: usize) -> FirefoxProfile {
    FirefoxProfile {
        name: "Kiln Rota".to_owned(),
        directory: dir.join("Profiles").join("r5t6y7u8.Kiln"),
        is_default: false,
        store_id: None,
        browser_order,
        avatar: None,
        theme_foreground: None,
        theme_background: None,
    }
}

fn quarry(dir: &Path, store_id: &str, browser_order: usize) -> FirefoxProfile {
    FirefoxProfile {
        name: "Quarry Accounts".to_owned(),
        directory: dir.join("Profiles").join("a1s2d3f4.Quarry"),
        is_default: false,
        store_id: Some(store_id.to_owned()),
        browser_order,
        avatar: Some("shopping".to_owned()),
        theme_foreground: Some("#fbfbfe".to_owned()),
        theme_background: Some("#42414d".to_owned()),
    }
}

fn heron(dir: &Path, store_id: &str, browser_order: usize) -> FirefoxProfile {
    FirefoxProfile {
        name: "Heron Watch".to_owned(),
        directory: dir.join("Profiles").join("e3d4c5b6.Heron"),
        is_default: false,
        store_id: Some(store_id.to_owned()),
        browser_order,
        avatar: Some("flower".to_owned()),
        theme_foreground: Some("rgb(21,20,26)".to_owned()),
        theme_background: Some("rgb(255,233,200)".to_owned()),
    }
}

fn read_without_failures(dir: &Path) -> Vec<FirefoxProfile> {
    let FirefoxProfiles {
        profiles,
        unread_groups,
    } = read_browser_dir(dir).unwrap();
    assert!(unread_groups.is_empty(), "{unread_groups:?}");
    profiles
}

fn contents(dir: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            entries.extend(contents(&path));
            entries.push((path, None));
        } else {
            let bytes = fs::read(&path).unwrap();
            entries.push((path, Some(bytes)));
        }
    }
    entries.sort();
    entries
}

#[test]
fn a_directory_holding_profiles_ini_alone_yields_its_profiles_inside_that_directory() {
    let dir = browser_dir_holding(PROFILES_INI);

    assert_eq!(
        read_without_failures(dir.path()),
        vec![saltmarsh(dir.path(), 0), kiln(dir.path(), 1)]
    );
}

#[test]
fn a_gap_between_section_numbers_leaves_no_gap_in_browser_order() {
    let dir = browser_dir_holding(&PROFILES_INI.replace("[Profile1]", "[Profile4]"));

    assert_eq!(
        read_without_failures(dir.path()),
        vec![saltmarsh(dir.path(), 0), kiln(dir.path(), 1)]
    );
}

#[test]
fn an_empty_profile_groups_folder_adds_no_profile() {
    let dir = browser_dir_holding(PROFILES_INI);
    profile_groups(dir.path());

    assert_eq!(
        read_without_failures(dir.path()),
        vec![saltmarsh(dir.path(), 0), kiln(dir.path(), 1)]
    );
}

#[test]
fn group_databases_with_empty_profile_tables_add_no_profile() {
    let dir = browser_dir_holding(PROFILES_INI);
    group_database(dir.path(), "3fa61c9e", &[]);
    group_database(dir.path(), "b7e2a90d", &[]);

    assert_eq!(
        read_without_failures(dir.path()),
        vec![saltmarsh(dir.path(), 0), kiln(dir.path(), 1)]
    );
}

#[test]
fn a_row_naming_the_directory_of_a_listed_profile_gives_it_the_rows_name_avatar_and_theme() {
    let dir = browser_dir_holding(PROFILES_INI);
    group_database(
        dir.path(),
        "b7e2a90d",
        &[
            "(2, 'Profiles/w0b1x2c3.Saltmarsh', 'Saltmarsh Field Office', 'star', 'expenses-midnight@mozilla.org', '#f9f9fb', '#2b2a33')",
        ],
    );

    assert_eq!(
        read_without_failures(dir.path()),
        vec![
            FirefoxProfile {
                name: "Saltmarsh Field Office".to_owned(),
                avatar: Some("star".to_owned()),
                theme_foreground: Some("#f9f9fb".to_owned()),
                theme_background: Some("#2b2a33".to_owned()),
                ..saltmarsh(dir.path(), 0)
            },
            kiln(dir.path(), 1),
        ]
    );
}

#[test]
fn a_matched_row_with_a_blank_name_leaves_the_name_profiles_ini_gives() {
    let dir = browser_dir_holding(PROFILES_INI);
    group_database(
        dir.path(),
        "3fa61c9e",
        &[
            "(2, 'Profiles/w0b1x2c3.Saltmarsh', '', 'star', 'expenses-midnight@mozilla.org', '#f9f9fb', '#2b2a33')",
        ],
    );

    assert_eq!(
        read_without_failures(dir.path())[0].name,
        "Saltmarsh Archive"
    );
}

#[test]
fn a_matched_profile_without_a_store_id_in_profiles_ini_keeps_none() {
    let dir = browser_dir_holding(PROFILES_INI);
    group_database(
        dir.path(),
        "5d1c8e3f",
        &[
            "(4, 'Profiles/r5t6y7u8.Kiln', 'Kiln Rota Weekly', 'briefcase', 'lush-soft@mozilla.org', '#15141a', '#e0f0ff')",
        ],
    );

    assert_eq!(
        read_without_failures(dir.path()),
        vec![
            saltmarsh(dir.path(), 0),
            FirefoxProfile {
                name: "Kiln Rota Weekly".to_owned(),
                avatar: Some("briefcase".to_owned()),
                theme_foreground: Some("#15141a".to_owned()),
                theme_background: Some("#e0f0ff".to_owned()),
                ..kiln(dir.path(), 1)
            },
        ]
    );
}

#[test]
fn rows_naming_no_listed_profile_follow_the_profile_carrying_their_store_id_in_id_order() {
    let dir = browser_dir_holding(PROFILES_INI);
    group_database(dir.path(), "3fa61c9e", &[HERON_ROW, QUARRY_ROW]);

    assert_eq!(
        read_without_failures(dir.path()),
        vec![
            saltmarsh(dir.path(), 0),
            quarry(dir.path(), "3fa61c9e", 1),
            heron(dir.path(), "3fa61c9e", 2),
            kiln(dir.path(), 3),
        ]
    );
}

#[test]
fn rows_of_a_group_no_listed_profile_carries_follow_every_listed_profile() {
    let dir = browser_dir_holding(PROFILES_INI);
    group_database(dir.path(), "b7e2a90d", &[HERON_ROW, QUARRY_ROW]);

    assert_eq!(
        read_without_failures(dir.path()),
        vec![
            saltmarsh(dir.path(), 0),
            kiln(dir.path(), 1),
            quarry(dir.path(), "b7e2a90d", 2),
            heron(dir.path(), "b7e2a90d", 3),
        ]
    );
}

#[test]
fn groups_no_listed_profile_carries_follow_in_the_order_of_their_store_ids() {
    let dir = browser_dir_holding(PROFILES_INI);
    for (store_id, id) in [
        ("e0c4d2a1", 1),
        ("1b9f0e37", 2),
        ("c6a8d5f2", 3),
        ("07d3b1e9", 4),
        ("9a2e6c40", 5),
    ] {
        group_database(
            dir.path(),
            store_id,
            &[&format!(
                "({id}, 'Profiles/{store_id}.Member', 'Member', 'star', 'a@mozilla.org', '#000001', '#fffffe')"
            )],
        );
    }

    assert_eq!(
        read_without_failures(dir.path())
            .iter()
            .skip(2)
            .map(|profile| profile.store_id.as_deref())
            .collect::<Vec<_>>(),
        vec![
            Some("07d3b1e9"),
            Some("1b9f0e37"),
            Some("9a2e6c40"),
            Some("c6a8d5f2"),
            Some("e0c4d2a1"),
        ]
    );
}

#[test]
fn a_group_carried_by_two_listed_profiles_follows_only_the_first() {
    let dir = browser_dir_holding(&PROFILES_INI.replace(
        "Path=Profiles/r5t6y7u8.Kiln\n",
        "Path=Profiles/r5t6y7u8.Kiln\nStoreID=3fa61c9e\n",
    ));
    group_database(dir.path(), "3fa61c9e", &[QUARRY_ROW]);

    assert_eq!(
        read_without_failures(dir.path()),
        vec![
            saltmarsh(dir.path(), 0),
            quarry(dir.path(), "3fa61c9e", 1),
            FirefoxProfile {
                store_id: Some("3fa61c9e".to_owned()),
                ..kiln(dir.path(), 2)
            },
        ]
    );
}

#[test]
fn a_row_with_an_absolute_path_names_that_directory() {
    let dir = browser_dir_holding(PROFILES_INI);
    let elsewhere = TempDir::new().unwrap();
    let directory = elsewhere.path().join("p8o7i6u5.Lighthouse");
    group_database(
        dir.path(),
        "b7e2a90d",
        &[&format!(
            "(3, '{}', 'Lighthouse Log', 'star', 'a@mozilla.org', '#000001', '#fffffe')",
            directory.to_str().unwrap()
        )],
    );

    assert_eq!(read_without_failures(dir.path())[2].directory, directory);
}

#[test]
fn a_row_naming_no_listed_profile_and_holding_a_blank_name_is_named_by_its_last_path_component() {
    let dir = browser_dir_holding(PROFILES_INI);
    group_database(
        dir.path(),
        "b7e2a90d",
        &[
            "(3, 'Profiles/p8o7i6u5.Lighthouse', ' ', 'star', 'a@mozilla.org', '#000001', '#fffffe')",
        ],
    );

    assert_eq!(
        read_without_failures(dir.path())[2].name,
        "p8o7i6u5.Lighthouse"
    );
}

#[test]
fn files_in_profile_groups_other_than_databases_are_not_read() {
    let dir = browser_dir_holding(PROFILES_INI);
    let groups = profile_groups(dir.path());
    for file in [
        "b7e2a90d.sqlite-wal",
        "b7e2a90d.sqlite-shm",
        "b7e2a90d.sqlite-journal",
        "notes.txt",
    ] {
        fs::write(groups.join(file), "Heron Watch").unwrap();
    }

    assert_eq!(
        read_without_failures(dir.path()),
        vec![saltmarsh(dir.path(), 0), kiln(dir.path(), 1)]
    );
}

#[test]
fn a_file_that_is_not_a_database_is_reported_while_the_other_groups_are_read() {
    let dir = browser_dir_holding(PROFILES_INI);
    let broken = profile_groups(dir.path()).join("0e0e0e0e.sqlite");
    fs::write(&broken, "Heron Watch").unwrap();
    group_database(dir.path(), "3fa61c9e", &[QUARRY_ROW]);

    let read = read_browser_dir(dir.path()).unwrap();

    assert_eq!(
        read.profiles,
        vec![
            saltmarsh(dir.path(), 0),
            quarry(dir.path(), "3fa61c9e", 1),
            kiln(dir.path(), 2),
        ]
    );
    assert!(
        matches!(
            read.unread_groups.as_slice(),
            [ProfileGroupsError::Database(GroupDatabaseError::Unreadable { path, .. })]
                if *path == broken
        ),
        "{:?}",
        read.unread_groups
    );
}

#[test]
fn a_group_database_without_a_profiles_table_is_reported_and_the_listed_profiles_kept() {
    let dir = browser_dir_holding(PROFILES_INI);
    let database = profile_groups(dir.path()).join("3fa61c9e.sqlite");
    Connection::open(&database)
        .unwrap()
        .execute_batch("CREATE TABLE \"SharedPrefs\" (id INTEGER NOT NULL, name TEXT NOT NULL UNIQUE, value BLOB, isBoolean INTEGER, PRIMARY KEY(id));")
        .unwrap();

    let read = read_browser_dir(dir.path()).unwrap();

    assert_eq!(
        read.profiles,
        vec![saltmarsh(dir.path(), 0), kiln(dir.path(), 1)]
    );
    assert!(
        matches!(
            read.unread_groups.as_slice(),
            [ProfileGroupsError::Database(GroupDatabaseError::NoProfileTable { path })]
                if *path == database
        ),
        "{:?}",
        read.unread_groups
    );
}

#[test]
fn a_group_whose_log_cannot_be_copied_is_reported_and_the_listed_profiles_kept() {
    let dir = browser_dir_holding(PROFILES_INI);
    group_database(dir.path(), "3fa61c9e", &[QUARRY_ROW]);
    let log = profile_groups(dir.path()).join("3fa61c9e.sqlite-wal");
    fs::create_dir(&log).unwrap();

    let read = read_browser_dir(dir.path()).unwrap();

    assert_eq!(
        read.profiles,
        vec![saltmarsh(dir.path(), 0), kiln(dir.path(), 1)]
    );
    assert!(
        matches!(
            read.unread_groups.as_slice(),
            [ProfileGroupsError::Database(GroupDatabaseError::Uncopyable { path, .. })]
                if *path == log
        ),
        "{:?}",
        read.unread_groups
    );
}

#[test]
fn a_file_in_place_of_the_profile_groups_folder_is_reported_and_the_listed_profiles_kept() {
    let dir = browser_dir_holding(PROFILES_INI);
    let groups = dir.path().join("Profile Groups");
    fs::write(&groups, "Heron Watch").unwrap();

    let read = read_browser_dir(dir.path()).unwrap();

    assert_eq!(
        read.profiles,
        vec![saltmarsh(dir.path(), 0), kiln(dir.path(), 1)]
    );
    assert!(
        matches!(
            read.unread_groups.as_slice(),
            [ProfileGroupsError::Unlistable { path, .. }] if *path == groups
        ),
        "{:?}",
        read.unread_groups
    );
}

#[test]
fn reading_a_directory_leaves_every_file_under_it_unchanged() {
    let dir = browser_dir_holding(PROFILES_INI);
    group_database(dir.path(), "3fa61c9e", &[HERON_ROW, QUARRY_ROW]);
    let before = contents(dir.path());

    read_browser_dir(dir.path()).unwrap();

    assert_eq!(contents(dir.path()), before);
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
