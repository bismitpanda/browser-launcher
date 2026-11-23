use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::firefox::{GroupDatabaseError, GroupRow, read_group_database};
use rusqlite::Connection;
use tempfile::TempDir;

const DATABASE_FILE: &str = "4c7e19ab.sqlite";
const LOG_FILE: &str = "4c7e19ab.sqlite-wal";

const PROFILES_TABLE: &str = r#"CREATE TABLE "Profiles" (id INTEGER NOT NULL, path TEXT NOT NULL UNIQUE, name TEXT NOT NULL, avatar TEXT NOT NULL, themeId TEXT NOT NULL, themeFg TEXT NOT NULL, themeBg TEXT NOT NULL, PRIMARY KEY(id));"#;
const SHARED_PREFS_TABLE: &str = r#"CREATE TABLE "SharedPrefs" (id INTEGER NOT NULL, name TEXT NOT NULL UNIQUE, value BLOB, isBoolean INTEGER, PRIMARY KEY(id));
INSERT INTO "SharedPrefs" VALUES (4, 'toolkit.profiles.storeID', '4c7e19ab', 0);"#;
const UNTYPED_PROFILES_TABLE: &str = r#"CREATE TABLE "Profiles" (id INTEGER PRIMARY KEY, path, name, avatar, themeId, themeFg, themeBg);"#;

const TIDEPOOL: &str = r#"INSERT INTO "Profiles" VALUES (7, 'Profiles/m4k8p2q1.Tidepool', 'Tidepool Ledger', 'briefcase', 'expenses-midnight@mozilla.org', 'rgb(251,251,254)', '#1c1b22');"#;
const ORCHARD: &str = r#"INSERT INTO "Profiles" VALUES (3, 'Profiles/z9c2v6b0.Orchard', 'Orchard Notes', 'flower', 'lush-soft@mozilla.org', '#15141a', 'rgb(240,240,244)');"#;

fn tidepool() -> GroupRow {
    GroupRow {
        path: "Profiles/m4k8p2q1.Tidepool".to_owned(),
        name: Some("Tidepool Ledger".to_owned()),
        avatar: Some("briefcase".to_owned()),
        theme_foreground: Some("rgb(251,251,254)".to_owned()),
        theme_background: Some("#1c1b22".to_owned()),
    }
}

fn orchard() -> GroupRow {
    GroupRow {
        path: "Profiles/z9c2v6b0.Orchard".to_owned(),
        name: Some("Orchard Notes".to_owned()),
        avatar: Some("flower".to_owned()),
        theme_foreground: Some("#15141a".to_owned()),
        theme_background: Some("rgb(240,240,244)".to_owned()),
    }
}

fn database_holding(dir: &Path, statements: &str) -> PathBuf {
    let path = dir.join(DATABASE_FILE);
    Connection::open(&path)
        .unwrap()
        .execute_batch(statements)
        .unwrap();
    path
}

fn database_with_tidepool_only_in_its_log(dir: &Path) -> PathBuf {
    let staging = TempDir::new().unwrap();
    let connection = Connection::open(staging.path().join(DATABASE_FILE)).unwrap();
    connection
        .execute_batch(&format!(
            "PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0;
             {PROFILES_TABLE} {ORCHARD} PRAGMA wal_checkpoint(TRUNCATE); {TIDEPOOL}"
        ))
        .unwrap();
    for file in [DATABASE_FILE, LOG_FILE] {
        fs::copy(staging.path().join(file), dir.join(file)).unwrap();
    }
    drop(connection);
    dir.join(DATABASE_FILE)
}

fn contents(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut entries: Vec<(PathBuf, Vec<u8>)> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let bytes = fs::read(&path).unwrap();
            (path, bytes)
        })
        .collect();
    entries.sort();
    entries
}

#[test]
fn every_row_of_the_profiles_table_is_read_in_id_order_with_its_fields_as_written() {
    let dir = TempDir::new().unwrap();
    let database = database_holding(
        dir.path(),
        &format!("{SHARED_PREFS_TABLE} {PROFILES_TABLE} {TIDEPOOL} {ORCHARD}"),
    );

    assert_eq!(
        read_group_database(&database).unwrap(),
        vec![orchard(), tidepool()]
    );
}

#[test]
fn rows_written_only_to_the_write_ahead_log_are_read() {
    let dir = TempDir::new().unwrap();
    let database = database_with_tidepool_only_in_its_log(dir.path());
    let without_log = TempDir::new().unwrap();
    fs::copy(&database, without_log.path().join(DATABASE_FILE)).unwrap();

    assert_eq!(
        read_group_database(&without_log.path().join(DATABASE_FILE)).unwrap(),
        vec![orchard()]
    );
    assert_eq!(
        read_group_database(&database).unwrap(),
        vec![orchard(), tidepool()]
    );
}

#[test]
fn reading_a_database_leaves_its_folder_holding_the_same_files_with_the_same_bytes() {
    let dir = TempDir::new().unwrap();
    let database = database_with_tidepool_only_in_its_log(dir.path());
    let before = contents(dir.path());
    assert_eq!(
        before.iter().map(|(path, _)| path).collect::<Vec<_>>(),
        vec![&dir.path().join(DATABASE_FILE), &dir.path().join(LOG_FILE)]
    );

    read_group_database(&database).unwrap();

    assert_eq!(contents(dir.path()), before);
}

#[test]
fn an_empty_profiles_table_reads_as_no_rows() {
    let dir = TempDir::new().unwrap();
    let database = database_holding(dir.path(), PROFILES_TABLE);

    assert_eq!(read_group_database(&database).unwrap(), Vec::new());
}

#[test]
fn a_profiles_table_without_avatar_or_theme_columns_reads_those_fields_as_absent() {
    let dir = TempDir::new().unwrap();
    let database = database_holding(
        dir.path(),
        r#"CREATE TABLE "Profiles" (id INTEGER PRIMARY KEY, path TEXT, name TEXT);
           INSERT INTO "Profiles" VALUES (3, 'Profiles/z9c2v6b0.Orchard', 'Orchard Notes');"#,
    );

    assert_eq!(
        read_group_database(&database).unwrap(),
        vec![GroupRow {
            path: "Profiles/z9c2v6b0.Orchard".to_owned(),
            name: Some("Orchard Notes".to_owned()),
            avatar: None,
            theme_foreground: None,
            theme_background: None,
        }]
    );
}

#[test]
fn values_that_are_not_text_read_as_absent_fields_of_a_kept_row() {
    let dir = TempDir::new().unwrap();
    let database = database_holding(
        dir.path(),
        &format!(
            r#"{UNTYPED_PROFILES_TABLE}
               INSERT INTO "Profiles" VALUES
                 (3, 'Profiles/z9c2v6b0.Orchard', NULL, X'0a0b', 'lush-soft@mozilla.org',
                  CAST(X'ff00' AS TEXT), 4.5);"#
        ),
    );

    assert_eq!(
        read_group_database(&database).unwrap(),
        vec![GroupRow {
            path: "Profiles/z9c2v6b0.Orchard".to_owned(),
            name: None,
            avatar: None,
            theme_foreground: None,
            theme_background: None,
        }]
    );
}

#[test]
fn a_blank_name_reads_as_absent() {
    let dir = TempDir::new().unwrap();
    let database = database_holding(
        dir.path(),
        &format!(
            r#"{PROFILES_TABLE}
               INSERT INTO "Profiles" VALUES (3, 'Profiles/z9c2v6b0.Orchard', '  ', 'flower',
                 'lush-soft@mozilla.org', '#15141a', 'rgb(240,240,244)');"#
        ),
    );

    assert_eq!(
        read_group_database(&database).unwrap(),
        vec![GroupRow {
            name: None,
            ..orchard()
        }]
    );
}

#[test]
fn a_row_whose_path_is_missing_empty_or_not_text_is_left_out() {
    let dir = TempDir::new().unwrap();
    let database = database_holding(
        dir.path(),
        &format!(
            r#"{UNTYPED_PROFILES_TABLE}
               INSERT INTO "Profiles" VALUES
                 (1, NULL, 'Heron Watch', 'star', 'a', 'b', 'c'),
                 (2, '', 'Quarry Accounts', 'star', 'a', 'b', 'c'),
                 (3, 'Profiles/z9c2v6b0.Orchard', 'Orchard Notes', 'flower',
                  'lush-soft@mozilla.org', '#15141a', 'rgb(240,240,244)'),
                 (4, X'2f73', 'Kiln Rota', 'star', 'a', 'b', 'c'),
                 (5, 61, 'Ferry Timetables', 'star', 'a', 'b', 'c');"#
        ),
    );

    assert_eq!(read_group_database(&database).unwrap(), vec![orchard()]);
}

#[test]
fn a_database_without_a_profiles_table_is_reported_as_holding_no_profile_list() {
    let dir = TempDir::new().unwrap();
    let database = database_holding(dir.path(), SHARED_PREFS_TABLE);

    let result = read_group_database(&database);

    assert!(
        matches!(&result, Err(GroupDatabaseError::NoProfileTable { path }) if *path == database),
        "{result:?}"
    );
}

#[test]
fn a_file_that_is_not_a_database_is_reported_as_unreadable() {
    let dir = TempDir::new().unwrap();
    let database = dir.path().join(DATABASE_FILE);
    fs::write(
        &database,
        "Orchard Notes, Tidepool Ledger, and nothing else",
    )
    .unwrap();

    let result = read_group_database(&database);

    assert!(
        matches!(&result, Err(GroupDatabaseError::Unreadable { path, .. }) if *path == database),
        "{result:?}"
    );
}

#[test]
fn a_database_that_does_not_exist_is_reported_as_uncopyable() {
    let dir = TempDir::new().unwrap();
    let database = dir.path().join(DATABASE_FILE);

    let result = read_group_database(&database);

    assert!(
        matches!(&result, Err(GroupDatabaseError::Uncopyable { path, .. }) if *path == database),
        "{result:?}"
    );
    assert!(!database.exists());
}

#[test]
fn a_write_ahead_log_that_cannot_be_copied_is_reported_by_its_own_path() {
    let dir = TempDir::new().unwrap();
    let database = database_holding(dir.path(), &format!("{PROFILES_TABLE} {ORCHARD}"));
    let log = dir.path().join(LOG_FILE);
    fs::create_dir(&log).unwrap();

    let result = read_group_database(&database);

    assert!(
        matches!(&result, Err(GroupDatabaseError::Uncopyable { path, .. }) if *path == log),
        "{result:?}"
    );
}
