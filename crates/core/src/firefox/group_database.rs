use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use rusqlite::{Connection, OpenFlags, Row};

const COPY_FILE: &str = "group.sqlite";
const LOG_SUFFIX: &str = "-wal";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRow {
    pub path: String,
    pub name: Option<String>,
    pub avatar: Option<String>,
    pub theme_foreground: Option<String>,
    pub theme_background: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum GroupDatabaseError {
    #[error("No temporary folder can be made to read the profile group file {}", database.display())]
    NoTemporaryFolder {
        database: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("The file {} cannot be copied", path.display())]
    Uncopyable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("The profile group file {} cannot be read", path.display())]
    Unreadable {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("The profile group file {} holds no profile list", path.display())]
    NoProfileTable { path: PathBuf },
}

struct Columns {
    path: Option<usize>,
    name: Option<usize>,
    avatar: Option<usize>,
    theme_foreground: Option<usize>,
    theme_background: Option<usize>,
}

pub fn read_group_database(database: &Path) -> Result<Vec<GroupRow>, GroupDatabaseError> {
    read_group_database_in(database, &env::temp_dir())
}

fn read_group_database_in(
    database: &Path,
    scratch_parent: &Path,
) -> Result<Vec<GroupRow>, GroupDatabaseError> {
    let scratch = tempfile::tempdir_in(scratch_parent).map_err(|source| {
        GroupDatabaseError::NoTemporaryFolder {
            database: database.to_path_buf(),
            source,
        }
    })?;
    let copy = scratch.path().join(COPY_FILE);
    fs::copy(database, &copy).map_err(|source| GroupDatabaseError::Uncopyable {
        path: database.to_path_buf(),
        source,
    })?;
    let log = with_log_suffix(database);
    match fs::copy(&log, with_log_suffix(&copy)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(GroupDatabaseError::Uncopyable {
                path: log,
                source: error,
            });
        }
        _ => {}
    }
    read_copy(&copy, database)
}

fn read_copy(copy: &Path, database: &Path) -> Result<Vec<GroupRow>, GroupDatabaseError> {
    let unreadable = |source| GroupDatabaseError::Unreadable {
        path: database.to_path_buf(),
        source,
    };
    let connection =
        Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(unreadable)?;
    let has_table: bool = connection
        .query_row(
            "SELECT count(*) > 0 FROM pragma_table_info('Profiles')",
            [],
            |row| row.get(0),
        )
        .map_err(unreadable)?;
    if !has_table {
        return Err(GroupDatabaseError::NoProfileTable {
            path: database.to_path_buf(),
        });
    }

    let mut statement = connection
        .prepare(r#"SELECT * FROM "Profiles" ORDER BY id"#)
        .map_err(unreadable)?;
    let columns = Columns {
        path: statement.column_index("path").ok(),
        name: statement.column_index("name").ok(),
        avatar: statement.column_index("avatar").ok(),
        theme_foreground: statement.column_index("themeFg").ok(),
        theme_background: statement.column_index("themeBg").ok(),
    };
    let mut rows = statement.query([]).map_err(unreadable)?;
    let mut read = Vec::new();
    while let Some(row) = rows.next().map_err(unreadable)? {
        if let Some(group_row) = group_row(row, &columns).map_err(unreadable)? {
            read.push(group_row);
        }
    }
    Ok(read)
}

fn group_row(row: &Row<'_>, columns: &Columns) -> rusqlite::Result<Option<GroupRow>> {
    let Some(path) = text(row, columns.path)?.filter(|path| !path.is_empty()) else {
        return Ok(None);
    };
    Ok(Some(GroupRow {
        path,
        name: text(row, columns.name)?.filter(|name| !name.trim().is_empty()),
        avatar: text(row, columns.avatar)?,
        theme_foreground: text(row, columns.theme_foreground)?,
        theme_background: text(row, columns.theme_background)?,
    }))
}

fn text(row: &Row<'_>, column: Option<usize>) -> rusqlite::Result<Option<String>> {
    let Some(column) = column else {
        return Ok(None);
    };
    Ok(row.get_ref(column)?.as_str().ok().map(str::to_owned))
}

fn with_log_suffix(database: &Path) -> PathBuf {
    let mut path = OsString::from(database);
    path.push(LOG_SUFFIX);
    PathBuf::from(path)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use rusqlite::Connection;
    use tempfile::TempDir;

    use super::{GroupDatabaseError, read_group_database_in};

    fn database_in(dir: &Path) -> PathBuf {
        let path = dir.join("9d03be51.sqlite");
        Connection::open(&path)
            .unwrap()
            .execute_batch(
                r#"CREATE TABLE "Profiles" (id INTEGER PRIMARY KEY, path TEXT, name TEXT);
                   INSERT INTO "Profiles" VALUES (2, 'Profiles/k2j4h6g8.Lantern', 'Lantern Studio');"#,
            )
            .unwrap();
        path
    }

    #[test]
    fn the_temporary_copy_is_gone_once_the_rows_are_read() {
        let browser = TempDir::new().unwrap();
        let scratch_parent = TempDir::new().unwrap();
        let database = database_in(browser.path());

        let rows = read_group_database_in(&database, scratch_parent.path()).unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(fs::read_dir(scratch_parent.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_temporary_folder_that_cannot_be_made_is_reported_with_the_database_it_was_for() {
        let browser = TempDir::new().unwrap();
        let database = database_in(browser.path());
        let missing_parent = browser.path().join("Vanished Scratch");

        let result = read_group_database_in(&database, &missing_parent);

        assert!(
            matches!(
                &result,
                Err(GroupDatabaseError::NoTemporaryFolder { database: path, .. })
                    if *path == database
            ),
            "{result:?}"
        );
    }
}
