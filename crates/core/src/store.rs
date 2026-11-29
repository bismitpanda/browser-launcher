mod layout_tables;
mod migration;
mod settings_tables;
#[cfg(test)]
mod tests;

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use std::{fmt, fs, io, mem, slice, thread};

use redb::{
    Builder, ConcurrencyMode, Database, DatabaseError, Key, ReadOnlyDatabase, ReadTransaction,
    ReadableDatabase, ReadableTable, StorageError, TableDefinition, TableError, TableHandle,
    TransactionError, Value, WriteTransaction,
};
use semver::{Comparator, Op, Version, VersionReq};
use tempfile::TempDir;

use crate::catalog::{Profile, ProfileId};
use crate::launch::Host;
use crate::layout::{
    DeletedFolder, Edit, FolderId, Layout, LayoutError, Move, Naming, RemovedRule, Stored,
    reconcile, without_browsers_names,
};
use crate::locate::Directories;
use crate::order::Order;
use crate::settings::{
    BrowserId, CheckedBrowser, CheckedChange, RemovedBrowser, Settings, SettingsEdit, SettingsError,
};
use crate::store::layout_tables::Unknown;
use crate::store::migration::{Line, MIGRATIONS, Migration, steps};
use crate::store::settings_tables::UnknownSetting;

const DATABASE_FILE: &str = "launcher.redb";

const SCRATCH_PREFIX: &str = ".checking";

const VERSION: TableDefinition<(), &str> = TableDefinition::new("version");

// NOTE: redb keeps both commit slots in the file's first 320 bytes, which every commit rewrites.
const HEADER_BYTES: u64 = 320;

const COPY_ATTEMPTS: usize = 5;

const BETWEEN_COPIES: Duration = Duration::from_millis(20);

type Copying<'a> = &'a mut dyn FnMut(&Path, &Path) -> io::Result<u64>;

type Meanwhile<'a> = &'a mut dyn FnMut();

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
    #[error("{} is held open by another running launcher that does not share it", path.display())]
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
    #[error(
        "{} holds an order of the list, numbered {code}, that this version does not know",
        path.display()
    )]
    UnknownSortBy { path: PathBuf, code: u8 },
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
    Stopped(Arc<StoreError>),
}

#[derive(Debug)]
struct Opened {
    database: Handle,
    dir: PathBuf,
    path: PathBuf,
    running: Version,
}

enum Handle {
    Writable(Database),
    Reading(ReadOnlyDatabase),
}

impl fmt::Debug for Handle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Writable(database) => formatter.debug_tuple("Writable").field(database).finish(),
            Self::Reading(_) => formatter.write_str("Reading"),
        }
    }
}

impl Handle {
    fn begin_read(&self) -> Result<ReadTransaction, TransactionError> {
        match self {
            Self::Writable(database) => database.begin_read(),
            Self::Reading(database) => database.begin_read(),
        }
    }

    fn begin_write(&self) -> Result<WriteTransaction, TransactionError> {
        match self {
            Self::Writable(database) => database.begin_write(),
            Self::Reading(_) => Err(TransactionError::Storage(StorageError::Unsupported)),
        }
    }

    fn load(&self, path: &Path, running: &Version) -> Result<Kept, StoreError> {
        match self {
            Self::Writable(database) => load(database, path, running),
            Self::Reading(database) => load(database, path, running),
        }
    }
}

impl State {
    fn writable(&mut self) -> Result<&Opened, EditError> {
        if let Self::Open(opened) = self
            && let Handle::Reading(_) = opened.database
        {
            match written_at(&opened.dir, &opened.path, &opened.running) {
                Ok(database) => opened.database = Handle::Writable(database),
                Err(failure) => {
                    let failure = Arc::new(failure);
                    *self = Self::Stopped(Arc::clone(&failure));
                    return Err(EditError::Unavailable(failure));
                }
            }
        }
        match self {
            Self::Open(opened) => Ok(opened),
            Self::Failed(failure) | Self::Stopped(failure) => {
                Err(EditError::Unavailable(Arc::clone(failure)))
            }
        }
    }
}

#[derive(Debug)]
pub struct Store {
    state: State,
    layout: Layout,
    settings: Settings,
    launcher_dir: Option<PathBuf>,
    shown: Vec<Profile>,
    known: BTreeSet<ProfileId>,
    unseen: BTreeSet<ProfileId>,
}

impl Store {
    pub fn open(directories: &impl Directories) -> Self {
        Self::open_as(directories, env!("CARGO_PKG_VERSION"), MIGRATIONS)
    }

    pub fn open_reading(directories: &impl Directories) -> Self {
        Self::open_with(
            directories,
            env!("CARGO_PKG_VERSION"),
            MIGRATIONS,
            &mut |from, to| fs::copy(from, to),
            Access::Reading,
        )
    }

    fn open_as(directories: &impl Directories, running: &str, migrations: &[Migration]) -> Self {
        Self::open_with(
            directories,
            running,
            migrations,
            &mut |from, to| fs::copy(from, to),
            Access::Writing,
        )
    }

    fn open_with(
        directories: &impl Directories,
        running: &str,
        migrations: &[Migration],
        copying: Copying<'_>,
        access: Access,
    ) -> Self {
        let (launcher_dir, opened) = match directories.launcher_dir() {
            Ok(launcher_dir) => {
                let opened = open_database(&launcher_dir, running, migrations, copying, access);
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
                known: named_in(&layout),
                layout,
                settings,
                launcher_dir,
                shown: Vec::new(),
                unseen: BTreeSet::new(),
            },
            Err(failure) => Self {
                state: State::Failed(Arc::new(failure)),
                layout: Layout::default(),
                settings: Settings::default(),
                launcher_dir,
                shown: Vec::new(),
                known: BTreeSet::new(),
                unseen: BTreeSet::new(),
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
            State::Failed(failure) | State::Stopped(failure) => Some(failure),
        }
    }

    #[must_use]
    pub const fn stopped(&self) -> bool {
        matches!(self.state, State::Stopped(_))
    }

    pub fn read_again(&mut self) {
        let State::Open(opened) = &self.state else {
            return;
        };
        match opened.database.load(&opened.path, &opened.running) {
            Ok(Kept { layout, settings }) => {
                self.learn(named_in(&layout));
                self.layout = layout;
                self.settings = settings;
            }
            Err(failure) => self.state = State::Stopped(Arc::new(failure)),
        }
    }

    pub fn take_unseen(&mut self) -> BTreeSet<ProfileId> {
        mem::take(&mut self.unseen)
    }

    fn learn(&mut self, named: BTreeSet<ProfileId>) {
        self.unseen.extend(named.difference(&self.known).cloned());
        self.known.extend(named);
    }

    pub fn reconcile(&mut self, catalog: &BTreeSet<ProfileId>, read_whole: &BTreeSet<PathBuf>) {
        self.layout = reconcile(&self.layout, catalog, read_whole);
    }

    pub fn forget_browsers_names(&mut self, profiles: &[Profile]) {
        self.layout = without_browsers_names(&self.layout, profiles);
        profiles.clone_into(&mut self.shown);
    }

    pub fn edit_layout(
        &mut self,
        edit: &Edit,
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
    ) -> Result<&Layout, EditError> {
        self.edit_layout_with(slice::from_ref(edit), catalog, read_whole, &mut || ())
    }

    pub fn edit_layout_all(
        &mut self,
        edits: &[Edit],
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
    ) -> Result<&Layout, EditError> {
        self.edit_layout_with(edits, catalog, read_whole, &mut || ())
    }

    fn edit_layout_with(
        &mut self,
        edits: &[Edit],
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
        meanwhile: Meanwhile<'_>,
    ) -> Result<&Layout, EditError> {
        self.change_layout(catalog, read_whole, meanwhile, |layout| {
            let mut edited = layout.clone();
            for edit in edits {
                if let Some(profile) = edit.profile() {
                    layout_tables::key(profile).ok_or_else(|| EditError::ProfileNotUnicode {
                        profile: profile.clone(),
                    })?;
                }
                edited = edited.apply(edit, catalog)?;
            }
            Ok((edited, ()))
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
        self.change_layout(catalog, read_whole, &mut || (), |layout| {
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
        self.change_layout(catalog, read_whole, &mut || (), |layout| {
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
        self.change_layout(catalog, read_whole, &mut || (), |layout| {
            Ok(layout.naming(profile, typed, catalog, remembered)?)
        })
    }

    pub fn forget_rule(
        &mut self,
        host: &Host,
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
    ) -> Result<(), EditError> {
        self.change_layout_where(
            catalog,
            read_whole,
            &mut || (),
            |layout| {
                let mut forgotten = layout.clone();
                forgotten.rules.retain(|rule| rule.host != *host);
                Ok((forgotten, ()))
            },
            |held| held.rule_for(host).is_some(),
        )
    }

    fn change_layout<T>(
        &mut self,
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
        meanwhile: Meanwhile<'_>,
        step: impl Fn(&Layout) -> Result<(Layout, T), EditError>,
    ) -> Result<T, EditError> {
        self.change_layout_where(catalog, read_whole, meanwhile, step, |_| false)
    }

    fn change_layout_where<T>(
        &mut self,
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
        meanwhile: Meanwhile<'_>,
        step: impl Fn(&Layout) -> Result<(Layout, T), EditError>,
        held_changes: impl Fn(&Layout) -> bool,
    ) -> Result<T, EditError> {
        let (shown, known) = (&self.shown, &self.known);
        let (edited, (made, held)) = edit_in(
            &mut self.state,
            |held: &Layout| {
                let named = named_in(held);
                let kept: BTreeSet<ProfileId> = catalog
                    .iter()
                    .chain(named.difference(known))
                    .cloned()
                    .collect();
                let reconciled = without_browsers_names(&reconcile(held, &kept, read_whole), shown);
                let (edited, made) = step(&reconciled)?;
                Ok(Edited {
                    changed: edited != reconciled || held_changes(held),
                    value: edited,
                    made: (made, named),
                })
            },
            meanwhile,
        )?;
        self.learn(held);
        self.known.extend(named_in(&edited));
        self.layout = edited;
        Ok(made)
    }

    pub fn edit_settings(&mut self, edit: &SettingsEdit) -> Result<&Settings, EditError> {
        self.edit_settings_with(slice::from_ref(edit), &mut || ())
    }

    pub fn edit_settings_all(&mut self, edits: &[SettingsEdit]) -> Result<&Settings, EditError> {
        self.edit_settings_with(edits, &mut || ())
    }

    fn edit_settings_with(
        &mut self,
        edits: &[SettingsEdit],
        meanwhile: Meanwhile<'_>,
    ) -> Result<&Settings, EditError> {
        self.change_settings(meanwhile, |settings| {
            let edited = edits
                .iter()
                .try_fold(settings.clone(), |edited, edit| edited.apply(edit))?;
            Ok((edited, ()))
        })?;
        Ok(&self.settings)
    }

    pub fn add_checked(&mut self, browser: &CheckedBrowser) -> Result<&Settings, EditError> {
        self.change_settings(&mut || (), |settings| {
            Ok((settings.with_checked(browser.clone()), ()))
        })?;
        Ok(&self.settings)
    }

    pub fn remove_browser(
        &mut self,
        browser: BrowserId,
        remembered: &Order<PathBuf>,
    ) -> Result<RemovedBrowser, EditError> {
        self.change_settings(&mut || (), |settings| {
            Ok(settings.removing(browser, remembered)?)
        })
    }

    pub fn change_browser(&mut self, change: &CheckedChange) -> Result<&Settings, EditError> {
        self.change_settings(&mut || (), |settings| {
            Ok((settings.with_change(change)?, ()))
        })?;
        Ok(&self.settings)
    }

    pub fn move_browser(
        &mut self,
        change: &CheckedChange,
        moving: &Move,
        stored: Stored,
        catalog: &BTreeSet<ProfileId>,
        read_whole: &BTreeSet<PathBuf>,
    ) -> Result<(), EditError> {
        let (shown, known) = (&self.shown, &self.known);
        let ((layout, settings), held) = edit_in(
            &mut self.state,
            |(held_layout, held_settings): &(Layout, Settings)| {
                let named = named_in(held_layout);
                let kept: BTreeSet<ProfileId> = catalog
                    .iter()
                    .chain(named.difference(known))
                    .cloned()
                    .collect();
                let reconciled =
                    without_browsers_names(&reconcile(held_layout, &kept, read_whole), shown);
                let layout = moving.applied(&reconciled, stored);
                let settings = held_settings.with_change(change)?;
                Ok(Edited {
                    changed: layout != reconciled || settings != *held_settings,
                    value: (layout, settings),
                    made: named,
                })
            },
            &mut || (),
        )?;
        self.learn(held);
        self.known.extend(named_in(&layout));
        self.layout = layout;
        self.settings = settings;
        Ok(())
    }

    fn change_settings<T>(
        &mut self,
        meanwhile: Meanwhile<'_>,
        step: impl Fn(&Settings) -> Result<(Settings, T), EditError>,
    ) -> Result<T, EditError> {
        let (edited, made) = edit_in(
            &mut self.state,
            |held: &Settings| {
                let (edited, made) = step(held)?;
                Ok(Edited {
                    changed: edited != *held,
                    value: edited,
                    made,
                })
            },
            meanwhile,
        )?;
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

enum Unread {
    Library(redb::Error),
    Refused(StoreError),
}

impl From<redb::Error> for Unread {
    fn from(error: redb::Error) -> Self {
        Self::Library(error)
    }
}

impl Unread {
    fn at(self, path: &Path) -> StoreError {
        match self {
            Self::Library(source) => StoreError::Unreadable {
                path: path.to_path_buf(),
                source,
            },
            Self::Refused(failure) => failure,
        }
    }
}

enum Halt {
    Refused(EditError),
    Library(redb::Error),
    Unusable(StoreError),
}

impl From<EditError> for Halt {
    fn from(refusal: EditError) -> Self {
        Self::Refused(refusal)
    }
}

impl From<redb::Error> for Halt {
    fn from(error: redb::Error) -> Self {
        Self::Library(error)
    }
}

impl From<Unread> for Halt {
    fn from(unread: Unread) -> Self {
        match unread {
            Unread::Library(error) => Self::Library(error),
            Unread::Refused(failure) => Self::Unusable(failure),
        }
    }
}

struct Edited<P, T> {
    value: P,
    made: T,
    changed: bool,
}

trait Part: Sized {
    fn read(tables: &impl Tables, path: &Path) -> Result<Self, Unread>;

    fn write(&self, transaction: &WriteTransaction) -> Result<(), Halt>;
}

impl Part for Layout {
    fn read(tables: &impl Tables, path: &Path) -> Result<Self, Unread> {
        layout_in(tables, path)
    }

    fn write(&self, transaction: &WriteTransaction) -> Result<(), Halt> {
        let encoded = layout_tables::encode(self)?;
        Ok(layout_tables::write(transaction, &encoded)?)
    }
}

impl Part for Settings {
    fn read(tables: &impl Tables, path: &Path) -> Result<Self, Unread> {
        settings_in(tables, path)
    }

    fn write(&self, transaction: &WriteTransaction) -> Result<(), Halt> {
        let encoded = settings_tables::encode(self).map_err(|path| EditError::PathNotUnicode {
            path: path.to_path_buf(),
        })?;
        Ok(settings_tables::write(transaction, &encoded)?)
    }
}

impl Part for (Layout, Settings) {
    fn read(tables: &impl Tables, path: &Path) -> Result<Self, Unread> {
        Ok((layout_in(tables, path)?, settings_in(tables, path)?))
    }

    fn write(&self, transaction: &WriteTransaction) -> Result<(), Halt> {
        self.0.write(transaction)?;
        self.1.write(transaction)
    }
}

fn edit_in<P: Part, T>(
    state: &mut State,
    step: impl Fn(&P) -> Result<Edited<P, T>, EditError>,
    meanwhile: Meanwhile<'_>,
) -> Result<(P, T), EditError> {
    let opened = state.writable()?;
    let failed = |source: redb::Error| EditError::Write {
        path: opened.path.clone(),
        source,
    };
    let held = opened
        .database
        .begin_read()
        .map_err(|error| Unread::Library(error.into()))
        .and_then(|transaction| {
            judged_in(&transaction, &opened.path, &opened.running)?;
            P::read(&transaction, &opened.path)
        });
    let halted = match held.map_err(Halt::from).and_then(|held| Ok(step(&held)?)) {
        Ok(Edited {
            value,
            made,
            changed: false,
        }) => return Ok((value, made)),
        Ok(_) => {
            meanwhile();
            let transaction = opened
                .database
                .begin_write()
                .map_err(|error| failed(error.into()))?;
            match written(&transaction, opened, &step) {
                Ok(Edited {
                    value,
                    made,
                    changed,
                }) => {
                    let ended = if changed {
                        stamp_with(&transaction, &opened.running)
                            .and_then(|()| Ok(transaction.commit()?))
                    } else {
                        transaction.abort().map_err(redb::Error::from)
                    };
                    return ended.map(|()| (value, made)).map_err(failed);
                }
                Err(halted) => halted,
            }
        }
        Err(halted) => halted,
    };
    let failure = match halted {
        Halt::Refused(refusal) => return Err(refusal),
        Halt::Library(error) => return Err(failed(error)),
        Halt::Unusable(failure) => Arc::new(failure),
    };
    *state = State::Stopped(Arc::clone(&failure));
    Err(EditError::Unavailable(failure))
}

fn written<P: Part, T>(
    transaction: &WriteTransaction,
    opened: &Opened,
    step: impl Fn(&P) -> Result<Edited<P, T>, EditError>,
) -> Result<Edited<P, T>, Halt> {
    judged_in(transaction, &opened.path, &opened.running)?;
    let held = P::read(transaction, &opened.path)?;
    let edited = step(&held)?;
    if edited.changed {
        edited.value.write(transaction)?;
    }
    Ok(edited)
}

fn named_in(layout: &Layout) -> BTreeSet<ProfileId> {
    layout
        .pinned
        .iter()
        .chain(layout.filed.keys())
        .chain(layout.uses.keys())
        .chain(layout.rules.iter().map(|rule| &rule.profile))
        .chain(layout.last_opened.iter().map(|site| &site.profile))
        .chain(layout.names.iter().map(|named| &named.profile))
        .cloned()
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    Writing,
    Reading,
}

fn open_database(
    launcher_dir: &Path,
    running: &str,
    migrations: &[Migration],
    copying: Copying<'_>,
    access: Access,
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
    let migrating = accepted(launcher_dir, &path, &running, migrations, copying)?;
    let reading = if access == Access::Reading && !migrating && path.exists() {
        read_only(&path)?
    } else {
        None
    };
    let database = match reading {
        Some(database) => Handle::Reading(database),
        None => Handle::Writable(writable(&path, &running, migrations, migrating)?),
    };
    let kept = database.load(&path, &running)?;
    Ok((
        Opened {
            database,
            dir: launcher_dir.to_path_buf(),
            path,
            running,
        },
        kept,
    ))
}

fn accepted(
    launcher_dir: &Path,
    path: &Path,
    running: &Version,
    migrations: &[Migration],
    copying: Copying<'_>,
) -> Result<bool, StoreError> {
    let scratch = scratch_in(launcher_dir)?;
    // NOTE: An open writes to the file and can panic on damaged pages, so a checked copy goes first.
    checked_copy(
        path,
        &scratch.path().join(DATABASE_FILE),
        running,
        migrations,
        copying,
    )
}

fn read_only(path: &Path) -> Result<Option<ReadOnlyDatabase>, StoreError> {
    match Builder::new()
        .set_concurrency_mode(ConcurrencyMode::MultiWriter)
        .open_read_only(path)
    {
        Ok(database) => Ok(Some(database)),
        Err(DatabaseError::RepairAborted) => Ok(None),
        Err(error) => Err(open_failure(path, error)),
    }
}

fn writable(
    path: &Path,
    running: &Version,
    migrations: &[Migration],
    migrating: bool,
) -> Result<Database, StoreError> {
    let database = Builder::new()
        .set_concurrency_mode(ConcurrencyMode::MultiWriter)
        .create(path)
        .map_err(|error| open_failure(path, error))?;
    if migrating {
        migrate(&database, path, running, migrations)?;
    }
    Ok(database)
}

fn written_at(launcher_dir: &Path, path: &Path, running: &Version) -> Result<Database, StoreError> {
    let migrating = accepted(launcher_dir, path, running, MIGRATIONS, &mut |from, to| {
        fs::copy(from, to)
    })?;
    writable(path, running, MIGRATIONS, migrating)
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

fn checked_copy(
    path: &Path,
    copy: &Path,
    running: &Version,
    migrations: &[Migration],
    copying: Copying<'_>,
) -> Result<bool, StoreError> {
    let mut attempt = 1;
    loop {
        let before = header(path);
        let checked = match copying(path, copy) {
            Ok(_) => check(copy, path, running, migrations),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => Err(uncopyable(path, error)),
        };
        if checked.is_ok() || attempt == COPY_ATTEMPTS || header(path) == before {
            return checked;
        }
        attempt += 1;
        thread::sleep(BETWEEN_COPIES);
    }
}

fn header(path: &Path) -> Result<Vec<u8>, io::ErrorKind> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(HEADER_BYTES).read_to_end(&mut bytes))
        .map_err(|error| error.kind())?;
    Ok(bytes)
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
    let migrated = migrate(&database, path, running, migrations)?;
    load(&database, path, running)?;
    Ok(migrated)
}

fn migrate(
    database: &Database,
    path: &Path,
    running: &Version,
    migrations: &[Migration],
) -> Result<bool, StoreError> {
    let unreadable = |source: redb::Error| StoreError::Unreadable {
        path: path.to_path_buf(),
        source,
    };
    let transaction = database
        .begin_write()
        .map_err(|error| unreadable(error.into()))?;
    let stamp = stamp(&transaction).map_err(unreadable)?;
    let Some(upgrade) = upgrade(stamp.as_deref(), path, running, migrations)? else {
        transaction
            .abort()
            .map_err(|error| unreadable(error.into()))?;
        return Ok(false);
    };
    let failed = |source: redb::Error| StoreError::MigrationFailed {
        path: path.to_path_buf(),
        written: upgrade.written.clone(),
        running: running.clone(),
        source: Box::new(source),
    };
    for step in &upgrade.steps {
        step.run(&transaction).map_err(failed)?;
    }
    stamp_with(&transaction, running).map_err(failed)?;
    layout_in(&transaction, path).map_err(|unread| unread.at(path))?;
    settings_in(&transaction, path).map_err(|unread| unread.at(path))?;
    transaction.commit().map_err(|error| failed(error.into()))?;
    Ok(true)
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
    match Builder::new()
        .set_concurrency_mode(ConcurrencyMode::MultiWriter)
        .open_read_only(path)
    {
        Err(DatabaseError::DatabaseAlreadyOpen | DatabaseError::LockProtocolMismatch) => {
            StoreError::InUse {
                path: path.to_path_buf(),
            }
        }
        _ => StoreError::FileSystem {
            path: path.to_path_buf(),
            source: error,
        },
    }
}

fn open_failure(path: &Path, error: DatabaseError) -> StoreError {
    let path = path.to_path_buf();
    match error {
        DatabaseError::DatabaseAlreadyOpen | DatabaseError::LockProtocolMismatch => {
            StoreError::InUse { path }
        }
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

fn load(
    database: &impl ReadableDatabase,
    path: &Path,
    running: &Version,
) -> Result<Kept, StoreError> {
    let read = || -> Result<Kept, Unread> {
        let transaction = database.begin_read().map_err(redb::Error::from)?;
        judged_in(&transaction, path, running)?;
        Ok(Kept {
            layout: layout_in(&transaction, path)?,
            settings: settings_in(&transaction, path)?,
        })
    };
    read().map_err(|unread| unread.at(path))
}

fn judged_in(tables: &impl Tables, path: &Path, running: &Version) -> Result<(), Unread> {
    let stamp = stamp(tables)?;
    upgrade(stamp.as_deref(), path, running, &[]).map_err(Unread::Refused)?;
    Ok(())
}

fn layout_in(tables: &impl Tables, path: &Path) -> Result<Layout, Unread> {
    layout_tables::read(tables)?.map_err(|unknown| {
        Unread::Refused(match unknown {
            Unknown::FolderIcon(code) => StoreError::UnknownFolderIcon {
                path: path.to_path_buf(),
                code,
            },
            Unknown::Time(seconds) => StoreError::TimeOutOfRange {
                path: path.to_path_buf(),
                seconds,
            },
        })
    })
}

fn settings_in(tables: &impl Tables, path: &Path) -> Result<Settings, Unread> {
    settings_tables::read(tables)?.map_err(|unknown| {
        Unread::Refused(match unknown {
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
            UnknownSetting::SortBy(code) => StoreError::UnknownSortBy {
                path: path.to_path_buf(),
                code,
            },
        })
    })
}

fn stamp(tables: &impl Tables) -> Result<Option<String>, redb::Error> {
    let Some(table) = tables.existing(VERSION)? else {
        return Ok(None);
    };
    Ok(table.get(())?.map(|stamp| stamp.value().to_owned()))
}

fn stamp_with(transaction: &WriteTransaction, running: &Version) -> Result<(), redb::Error> {
    transaction
        .open_table(VERSION)?
        .insert((), running.to_string().as_str())?;
    Ok(())
}

trait Tables {
    fn existing<K: Key + 'static, V: Value + 'static>(
        &self,
        definition: TableDefinition<K, V>,
    ) -> Result<Option<impl ReadableTable<K, V>>, redb::Error>;
}

impl Tables for ReadTransaction {
    fn existing<K: Key + 'static, V: Value + 'static>(
        &self,
        definition: TableDefinition<K, V>,
    ) -> Result<Option<impl ReadableTable<K, V>>, redb::Error> {
        match self.open_table(definition) {
            Ok(table) => Ok(Some(table)),
            Err(TableError::TableDoesNotExist(_)) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

impl Tables for WriteTransaction {
    fn existing<K: Key + 'static, V: Value + 'static>(
        &self,
        definition: TableDefinition<K, V>,
    ) -> Result<Option<impl ReadableTable<K, V>>, redb::Error> {
        if self
            .list_tables()?
            .any(|table| table.name() == definition.name())
        {
            Ok(Some(self.open_table(definition)?))
        } else {
            Ok(None)
        }
    }
}
