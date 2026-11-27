mod layout_tables;
mod migration;
mod settings_tables;
#[cfg(test)]
mod tests;

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use std::{fs, io};

use redb::{
    Builder, Database, DatabaseError, Key, ReadOnlyTable, ReadTransaction, ReadableDatabase,
    ReadableTable, StorageError, TableDefinition, TableError, Value, WriteTransaction,
};
use semver::{Comparator, Op, Version, VersionReq};
use tempfile::TempDir;

use crate::catalog::{Profile, ProfileId};
use crate::launch::Host;
use crate::layout::{
    DeletedFolder, Edit, FolderId, Layout, LayoutError, Naming, RemovedRule, reconcile,
    without_browsers_names,
};
use crate::locate::Directories;
use crate::order::Order;
use crate::settings::{
    BrowserId, CheckedBrowser, RemovedBrowser, Settings, SettingsEdit, SettingsError,
};
use crate::store::layout_tables::Unknown;
use crate::store::migration::{Line, MIGRATIONS, Migration, steps};
use crate::store::settings_tables::UnknownSetting;

const DATABASE_FILE: &str = "launcher.redb";

const SCRATCH_PREFIX: &str = ".checking";

const VERSION: TableDefinition<(), &str> = TableDefinition::new("version");

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("The folder the launcher keeps its files in cannot be found")]
    LauncherDirUnresolved {
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
    #[error("The folder {} cannot be created for the launcher’s files", path.display())]
    LauncherDirUncreatable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} cannot hold the copy of the database checked before it is opened", path.display())]
    Uncheckable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is not a database of the launcher", path.display())]
    NotADatabase { path: PathBuf },
    #[error(
        "{} was written by version {written} of the launcher, newer than this version, {running}. Start version {written} or a later one to use it",
        path.display()
    )]
    NewerVersion {
        path: PathBuf,
        written: Version,
        running: Version,
    },
    #[error(
        "{} was written by version {written} of the launcher, older than this version, {running}, which cannot bring it up to date. Start version {written} to use it",
        path.display()
    )]
    NoMigration {
        path: PathBuf,
        written: Version,
        running: Version,
    },
    #[error(
        "{} was written by version {written} of the launcher and could not be brought up to date for this version, {running}, so it is left as it was. Start version {written} to use it",
        path.display()
    )]
    MigrationFailed {
        path: PathBuf,
        written: Version,
        running: Version,
        #[source]
        source: Box<redb::Error>,
    },
    #[error(
        "{} could not be replaced by its copy brought up to date for this version, so it is left as it was",
        path.display()
    )]
    Unswappable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(
        "{} is marked as written by a launcher version “{stamp}”, which is not a version number",
        path.display()
    )]
    UnknownVersion {
        path: PathBuf,
        stamp: String,
        #[source]
        source: semver::Error,
    },
    #[error("This launcher’s own version, “{version}”, is not a version number")]
    LauncherVersion {
        version: String,
        #[source]
        source: semver::Error,
    },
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
        "{} holds a folder icon, numbered {code}, that this version does not know",
        path.display()
    )]
    UnknownFolderIcon { path: PathBuf, code: u8 },
    #[error(
        "{} holds a time {seconds} seconds after 1970, which this system cannot hold",
        path.display()
    )]
    TimeOutOfRange { path: PathBuf, seconds: u64 },
    #[error(
        "{} holds a theme, numbered {code}, that this version does not know",
        path.display()
    )]
    UnknownTheme { path: PathBuf, code: u8 },
    #[error(
        "{} holds a mark for managed profiles, numbered {code}, that this version does not know",
        path.display()
    )]
    UnknownWorkMark { path: PathBuf, code: u8 },
    #[error(
        "{} holds a spacing of the grid, numbered {code}, that this version does not know",
        path.display()
    )]
    UnknownSpacing { path: PathBuf, code: u8 },
}

#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("The launcher’s database is unavailable")]
    Unavailable(#[source] Arc<StoreError>),
    #[error(transparent)]
    Layout(#[from] LayoutError),
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(
        "The profile {} of the browser data in {} has a folder path or a key that is not valid Unicode, so it cannot be kept",
        profile.selector.display(),
        profile.data_dir.display()
    )]
    ProfileNotUnicode { profile: ProfileId },
    #[error(
        "The path {} of a browser added by hand is not valid Unicode, so it cannot be kept",
        path.display()
    )]
    PathNotUnicode { path: PathBuf },
    #[error("The system clock is set before 1970, so this use cannot be kept")]
    BeforeEpoch { at: SystemTime },
    #[error("The change cannot be saved to {}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: redb::Error,
    },
}

#[derive(Debug)]
enum State {
    Open(Opened),
    Failed(Arc<StoreError>),
}

#[derive(Debug)]
struct Opened {
    database: Database,
    path: PathBuf,
    running: Version,
}

impl State {
    fn open(&self) -> Result<&Opened, EditError> {
        match self {
            Self::Open(opened) => Ok(opened),
            Self::Failed(failure) => Err(EditError::Unavailable(Arc::clone(failure))),
        }
    }
}

#[derive(Debug)]
pub struct Store {
    state: State,
    layout: Layout,
    settings: Settings,
    launcher_dir: Option<PathBuf>,
}

impl Store {
    pub fn open(directories: &impl Directories) -> Self {
        Self::open_as(directories, env!("CARGO_PKG_VERSION"), MIGRATIONS)
    }

    fn open_as(directories: &impl Directories, running: &str, migrations: &[Migration]) -> Self {
        let (launcher_dir, opened) = match directories.launcher_dir() {
            Ok(launcher_dir) => {
                let opened = open_database(&launcher_dir, running, migrations);
                (Some(launcher_dir), opened)
            }
            Err(source) => (
                None,
                Err(StoreError::LauncherDirUnresolved {
                    source: Box::new(source),
                }),
            ),
        };
        match opened {
            Ok((opened, Kept { layout, settings })) => Self {
                state: State::Open(opened),
                layout,
                settings,
                launcher_dir,
            },
            Err(failure) => Self {
                state: State::Failed(Arc::new(failure)),
                layout: Layout::default(),
                settings: Settings::default(),
                launcher_dir,
            },
        }
    }

    #[must_use]
    pub fn launcher_dir(&self) -> Option<&Path> {
        self.launcher_dir.as_deref()
    }

    #[must_use]
    pub const fn layout(&self) -> &Layout {
        &self.layout
    }

    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    #[must_use]
    pub const fn failure(&self) -> Option<&Arc<StoreError>> {
        match &self.state {
            State::Open(_) => None,
            State::Failed(failure) => Some(failure),
        }
    }

    pub fn reconcile(&mut self, catalog: &BTreeSet<ProfileId>, read_whole: &BTreeSet<PathBuf>) {
        self.layout = reconcile(&self.layout, catalog, read_whole);
    }

    pub fn forget_browsers_names(&mut self, profiles: &[Profile]) {
        self.layout = without_browsers_names(&self.layout, profiles);
    }

    pub fn edit_layout(
        &mut self,
        edit: &Edit,
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
    ) -> Result<&Layout, EditError> {
        self.change_layout(catalog, read_whole, |layout| {
            if let Some(profile) = edit.profile() {
                layout_tables::key(profile).ok_or_else(|| EditError::ProfileNotUnicode {
                    profile: profile.clone(),
                })?;
            }
            Ok((layout.apply(edit, catalog)?, ()))
        })?;
        Ok(&self.layout)
    }

    pub fn delete_folder(
        &mut self,
        folder: FolderId,
        remembered: &Order<String>,
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
    ) -> Result<DeletedFolder, EditError> {
        self.change_layout(catalog, read_whole, |layout| {
            Ok(layout.deleting_after(folder, remembered)?)
        })
    }

    pub fn remove_rule(
        &mut self,
        host: &Host,
        remembered: &Order<Host>,
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
    ) -> Result<RemovedRule, EditError> {
        self.change_layout(catalog, read_whole, |layout| {
            Ok(layout.removing_rule_after(host, remembered)?)
        })
    }

    pub fn name_profile(
        &mut self,
        profile: &Profile,
        typed: &str,
        remembered: &Order<ProfileId>,
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
    ) -> Result<Naming, EditError> {
        self.change_layout(catalog, read_whole, |layout| {
            Ok(layout.naming(profile, typed, catalog, remembered)?)
        })
    }

    fn change_layout<T>(
        &mut self,
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
        step: impl FnOnce(&Layout) -> Result<(Layout, T), EditError>,
    ) -> Result<T, EditError> {
        let opened = self.state.open()?;
        let reconciled = reconcile(&self.layout, catalog, read_whole);
        let (edited, made) = step(&reconciled)?;
        if edited != reconciled {
            let encoded = layout_tables::encode(&edited)?;
            save_edit(opened, |transaction| {
                layout_tables::write(transaction, &encoded)
            })?;
        }
        self.layout = edited;
        Ok(made)
    }

    pub fn edit_settings(&mut self, edit: &SettingsEdit) -> Result<&Settings, EditError> {
        self.change_settings(|settings| Ok((settings.apply(edit)?, ())))?;
        Ok(&self.settings)
    }

    pub fn add_checked(&mut self, browser: CheckedBrowser) -> Result<&Settings, EditError> {
        self.change_settings(|settings| Ok((settings.with_checked(browser), ())))?;
        Ok(&self.settings)
    }

    pub fn remove_browser(
        &mut self,
        browser: BrowserId,
        remembered: &Order<PathBuf>,
    ) -> Result<RemovedBrowser, EditError> {
        self.change_settings(|settings| Ok(settings.removing(browser, remembered)?))
    }

    fn change_settings<T>(
        &mut self,
        step: impl FnOnce(&Settings) -> Result<(Settings, T), EditError>,
    ) -> Result<T, EditError> {
        let opened = self.state.open()?;
        let (edited, made) = step(&self.settings)?;
        if edited != self.settings {
            let encoded =
                settings_tables::encode(&edited).map_err(|path| EditError::PathNotUnicode {
                    path: path.to_path_buf(),
                })?;
            save_edit(opened, |transaction| {
                settings_tables::write(transaction, &encoded)
            })?;
        }
        self.settings = edited;
        Ok(made)
    }
}

struct Kept {
    layout: Layout,
    settings: Settings,
}

struct Upgrade<'a> {
    written: Version,
    steps: Vec<&'a Migration>,
}

impl Upgrade<'_> {
    fn apply(&self, database: &Database, path: &Path, running: &Version) -> Result<(), StoreError> {
        let migrate = || -> Result<(), redb::Error> {
            let transaction = database.begin_write()?;
            for step in &self.steps {
                step.run(&transaction)?;
            }
            transaction
                .open_table(VERSION)?
                .insert((), running.to_string().as_str())?;
            transaction.commit()?;
            Ok(())
        };
        migrate().map_err(|source| StoreError::MigrationFailed {
            path: path.to_path_buf(),
            written: self.written.clone(),
            running: running.clone(),
            source: Box::new(source),
        })
    }
}

fn open_database(
    launcher_dir: &Path,
    running: &str,
    migrations: &[Migration],
) -> Result<(Opened, Kept), StoreError> {
    let running = Version::parse(running).map_err(|source| StoreError::LauncherVersion {
        version: running.to_owned(),
        source,
    })?;
    fs::create_dir_all(launcher_dir).map_err(|source| StoreError::LauncherDirUncreatable {
        path: launcher_dir.to_path_buf(),
        source,
    })?;
    let path = launcher_dir.join(DATABASE_FILE);
    let scratch = scratch_in(launcher_dir)?;
    let copy = scratch.path().join(DATABASE_FILE);
    // NOTE: An open writes to the file and can panic on damaged pages, so a checked copy goes first.
    let migrated = match fs::copy(&path, &copy) {
        Ok(_) => check(&copy, &path, &running, migrations)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(uncopyable(&path, error)),
    };
    if migrated {
        fs::rename(&copy, &path).map_err(|source| StoreError::Unswappable {
            path: path.clone(),
            source,
        })?;
    }
    let database = Database::create(&path).map_err(|error| open_failure(&path, error))?;
    let kept = load(&database, &path)?;
    Ok((
        Opened {
            database,
            path,
            running,
        },
        kept,
    ))
}

fn scratch_in(launcher_dir: &Path) -> Result<TempDir, StoreError> {
    tempfile::Builder::new()
        .prefix(SCRATCH_PREFIX)
        .tempdir_in(launcher_dir)
        .map_err(|source| StoreError::Uncheckable {
            path: launcher_dir.to_path_buf(),
            source,
        })
}

fn check(
    copy: &Path,
    path: &Path,
    running: &Version,
    migrations: &[Migration],
) -> Result<bool, StoreError> {
    let database = Builder::new()
        .set_check_integrity_on_open(true)
        .open(copy)
        .map_err(|error| open_failure(path, error))?;
    let stamp = database
        .begin_read()
        .map_err(redb::Error::from)
        .and_then(|transaction| stamp(&transaction))
        .map_err(|source| StoreError::Unreadable {
            path: path.to_path_buf(),
            source,
        })?;
    let upgrade = upgrade(stamp.as_deref(), path, running, migrations)?;
    if let Some(upgrade) = &upgrade {
        upgrade.apply(&database, path, running)?;
    }
    load(&database, path)?;
    Ok(upgrade.is_some())
}

fn upgrade<'a>(
    stamp: Option<&str>,
    path: &Path,
    running: &Version,
    migrations: &'a [Migration],
) -> Result<Option<Upgrade<'a>>, StoreError> {
    let Some(stamp) = stamp else {
        return Ok(None);
    };
    let written = Version::parse(stamp).map_err(|source| StoreError::UnknownVersion {
        path: path.to_path_buf(),
        stamp: stamp.to_owned(),
        source,
    })?;
    if compatible(&written, running) {
        return Ok(None);
    }
    let path = path.to_path_buf();
    let running = running.clone();
    if written.cmp_precedence(&running) != Ordering::Less {
        return Err(StoreError::NewerVersion {
            path,
            written,
            running,
        });
    }
    match steps(migrations, Line::of(&written), Line::of(&running)) {
        Some(steps) => Ok(Some(Upgrade { written, steps })),
        None => Err(StoreError::NoMigration {
            path,
            written,
            running,
        }),
    }
}

fn compatible(written: &Version, running: &Version) -> bool {
    VersionReq {
        comparators: vec![Comparator {
            op: Op::Caret,
            major: written.major,
            minor: Some(written.minor),
            patch: Some(written.patch),
            pre: written.pre.clone(),
        }],
    }
    .matches(running)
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

fn load(database: &Database, path: &Path) -> Result<Kept, StoreError> {
    let unreadable = |source| StoreError::Unreadable {
        path: path.to_path_buf(),
        source,
    };
    let transaction = database
        .begin_read()
        .map_err(|error| unreadable(error.into()))?;
    let layout = layout_tables::read(&transaction)
        .map_err(unreadable)?
        .map_err(|unknown| match unknown {
            Unknown::FolderIcon(code) => StoreError::UnknownFolderIcon {
                path: path.to_path_buf(),
                code,
            },
            Unknown::Time(seconds) => StoreError::TimeOutOfRange {
                path: path.to_path_buf(),
                seconds,
            },
        })?;
    let settings = settings_tables::read(&transaction)
        .map_err(unreadable)?
        .map_err(|unknown| match unknown {
            UnknownSetting::Theme(code) => StoreError::UnknownTheme {
                path: path.to_path_buf(),
                code,
            },
            UnknownSetting::WorkMark(code) => StoreError::UnknownWorkMark {
                path: path.to_path_buf(),
                code,
            },
            UnknownSetting::Spacing(code) => StoreError::UnknownSpacing {
                path: path.to_path_buf(),
                code,
            },
        })?;
    Ok(Kept { layout, settings })
}

fn stamp(transaction: &ReadTransaction) -> Result<Option<String>, redb::Error> {
    let Some(table) = existing(transaction, VERSION)? else {
        return Ok(None);
    };
    Ok(table.get(())?.map(|stamp| stamp.value().to_owned()))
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

fn save(
    opened: &Opened,
    write: impl FnOnce(&WriteTransaction) -> Result<(), redb::Error>,
) -> Result<(), redb::Error> {
    let transaction = opened.database.begin_write()?;
    transaction
        .open_table(VERSION)?
        .insert((), opened.running.to_string().as_str())?;
    write(&transaction)?;
    transaction.commit()?;
    Ok(())
}

fn save_edit(
    opened: &Opened,
    write: impl FnOnce(&WriteTransaction) -> Result<(), redb::Error>,
) -> Result<(), EditError> {
    save(opened, write).map_err(|source| EditError::Write {
        path: opened.path.clone(),
        source,
    })
}
