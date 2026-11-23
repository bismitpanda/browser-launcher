mod layout_tables;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{env, fs, io};

use redb::{
    Builder, Database, DatabaseError, Key, ReadOnlyTable, ReadTransaction, ReadableDatabase,
    ReadableTable, StorageError, TableDefinition, TableError, Value, WriteTransaction,
};

use crate::catalog::ProfileId;
use crate::layout::{Edit, Layout, LayoutError, reconcile};
use crate::locate::Directories;
use crate::store::layout_tables::UnknownOrder;

const DATABASE_FILE: &str = "launcher.redb";

const SCHEMA_VERSION: u64 = 1;

const SCHEMA: TableDefinition<(), u64> = TableDefinition::new("schema");

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("The folder the launcher keeps its files in cannot be found")]
    LauncherDirUnresolved {
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
    #[error("The folder {} cannot be created for the launcher's files", path.display())]
    LauncherDirUncreatable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is not a database of the launcher", path.display())]
    NotADatabase { path: PathBuf },
    #[error(
        "{} was written by a newer version of the launcher, with schema version {version}",
        path.display()
    )]
    NewerSchema { path: PathBuf, version: u64 },
    #[error("{} is held open by another running launcher", path.display())]
    InUse { path: PathBuf },
    #[error("The file system refuses access to {}", path.display())]
    FileSystem {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is a database of the launcher that cannot be read", path.display())]
    Unreadable {
        path: PathBuf,
        #[source]
        source: redb::Error,
    },
    #[error(
        "{} holds an ordering of profiles, numbered {code}, that this version does not know",
        path.display()
    )]
    UnknownOrder { path: PathBuf, code: u8 },
}

#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("The launcher's database is unavailable")]
    Unavailable(#[source] Arc<StoreError>),
    #[error(transparent)]
    Refused(#[from] LayoutError),
    #[error(
        "The profile {} of the browser data in {} has a folder path or a key that is not valid Unicode, so it cannot be kept",
        profile.selector.display(),
        profile.data_dir.display()
    )]
    NotUnicode { profile: ProfileId },
    #[error("The change cannot be saved to {}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: redb::Error,
    },
}

#[derive(Debug)]
enum State {
    Open { database: Database, path: PathBuf },
    Failed(Arc<StoreError>),
}

#[derive(Debug)]
pub struct Store {
    state: State,
    layout: Layout,
}

impl Store {
    pub fn open(directories: &impl Directories) -> Self {
        match open_database(directories) {
            Ok((database, path, layout)) => Self {
                state: State::Open { database, path },
                layout,
            },
            Err(failure) => Self {
                state: State::Failed(Arc::new(failure)),
                layout: Layout::default(),
            },
        }
    }

    #[must_use]
    pub const fn layout(&self) -> &Layout {
        &self.layout
    }

    #[must_use]
    pub const fn failure(&self) -> Option<&Arc<StoreError>> {
        match &self.state {
            State::Open { .. } => None,
            State::Failed(failure) => Some(failure),
        }
    }

    pub fn reconcile(&mut self, catalog: &BTreeSet<ProfileId>) {
        self.layout = reconcile(&self.layout, catalog);
    }

    pub fn edit(
        &mut self,
        edit: &Edit,
        catalog: &BTreeSet<ProfileId>,
    ) -> Result<&Layout, EditError> {
        let (database, path) = match &self.state {
            State::Open { database, path } => (database, path),
            State::Failed(failure) => return Err(EditError::Unavailable(Arc::clone(failure))),
        };
        if let Some(profile) = edit.profile() {
            layout_tables::key(profile).ok_or_else(|| not_unicode(profile))?;
        }
        let reconciled = reconcile(&self.layout, catalog);
        let edited = reconciled.apply(edit, catalog)?;
        if edited != reconciled {
            let encoded = layout_tables::encode(&edited).map_err(not_unicode)?;
            transact(database, |transaction| {
                layout_tables::write(transaction, &encoded)
            })
            .map_err(|source| EditError::Write {
                path: path.clone(),
                source,
            })?;
        }
        self.layout = edited;
        Ok(&self.layout)
    }
}

fn not_unicode(profile: &ProfileId) -> EditError {
    EditError::NotUnicode {
        profile: profile.clone(),
    }
}

fn open_database(
    directories: &impl Directories,
) -> Result<(Database, PathBuf, Layout), StoreError> {
    let launcher_dir =
        directories
            .launcher_dir()
            .map_err(|source| StoreError::LauncherDirUnresolved {
                source: Box::new(source),
            })?;
    fs::create_dir_all(&launcher_dir).map_err(|source| StoreError::LauncherDirUncreatable {
        path: launcher_dir.clone(),
        source,
    })?;
    let path = launcher_dir.join(DATABASE_FILE);
    let scratch = tempfile::tempdir().map_err(|source| StoreError::FileSystem {
        path: env::temp_dir(),
        source,
    })?;
    let copy = scratch.path().join(DATABASE_FILE);
    // NOTE: An open writes to the file and can panic on damaged pages, so a checked copy goes first.
    match fs::copy(&path, &copy) {
        Ok(_) => drop(check(&copy, &path)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(uncopyable(&path, error)),
    }
    let database = Database::create(&path).map_err(|error| open_failure(&path, error))?;
    let layout = load(&database, &path)?;
    Ok((database, path, layout))
}

fn check(copy: &Path, path: &Path) -> Result<Layout, StoreError> {
    let database = Builder::new()
        .set_check_integrity_on_open(true)
        .open(copy)
        .map_err(|error| open_failure(path, error))?;
    load(&database, path)
}

fn uncopyable(path: &Path, error: io::Error) -> StoreError {
    match Builder::new().open_read_only(path) {
        Err(DatabaseError::DatabaseAlreadyOpen) => StoreError::InUse {
            path: path.to_path_buf(),
        },
        _ => StoreError::FileSystem {
            path: path.to_path_buf(),
            source: error,
        },
    }
}

fn open_failure(path: &Path, error: DatabaseError) -> StoreError {
    let path = path.to_path_buf();
    match error {
        DatabaseError::DatabaseAlreadyOpen => StoreError::InUse { path },
        DatabaseError::Storage(StorageError::Io(source))
            if source.kind() == io::ErrorKind::InvalidData =>
        {
            StoreError::NotADatabase { path }
        }
        DatabaseError::Storage(StorageError::Io(source)) => StoreError::FileSystem { path, source },
        error => StoreError::Unreadable {
            path,
            source: error.into(),
        },
    }
}

fn load(database: &Database, path: &Path) -> Result<Layout, StoreError> {
    let unreadable = |source| StoreError::Unreadable {
        path: path.to_path_buf(),
        source,
    };
    let transaction = database
        .begin_read()
        .map_err(|error| unreadable(error.into()))?;
    if let Some(version) = schema_version(&transaction).map_err(unreadable)?
        && version > SCHEMA_VERSION
    {
        return Err(StoreError::NewerSchema {
            path: path.to_path_buf(),
            version,
        });
    }
    layout_tables::read(&transaction)
        .map_err(unreadable)?
        .map_err(|UnknownOrder(code)| StoreError::UnknownOrder {
            path: path.to_path_buf(),
            code,
        })
}

fn schema_version(transaction: &ReadTransaction) -> Result<Option<u64>, redb::Error> {
    let Some(table) = existing(transaction, SCHEMA)? else {
        return Ok(None);
    };
    Ok(table.get(())?.map(|version| version.value()))
}

fn existing<K: Key + 'static, V: Value + 'static>(
    transaction: &ReadTransaction,
    definition: TableDefinition<K, V>,
) -> Result<Option<ReadOnlyTable<K, V>>, redb::Error> {
    match transaction.open_table(definition) {
        Ok(table) => Ok(Some(table)),
        Err(TableError::TableDoesNotExist(_)) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn transact(
    database: &Database,
    write: impl FnOnce(&WriteTransaction) -> Result<(), redb::Error>,
) -> Result<(), redb::Error> {
    let transaction = database.begin_write()?;
    transaction.open_table(SCHEMA)?.insert((), SCHEMA_VERSION)?;
    write(&transaction)?;
    transaction.commit()?;
    Ok(())
}
