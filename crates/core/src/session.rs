mod adding;
mod arrival;
mod reading;
mod selection;
#[cfg(test)]
mod tests;
mod view;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use std::{iter, mem, slice};

pub use self::adding::{Adding, BrowserChange, Changing, Check, Checked};
pub use self::arrival::{Asking, Delivered, Opening};
use self::reading::{Answer, Got, Listed, Shelf, Wanted, unlisted_folder};
pub use self::reading::{Answered, Finding, Read, Ticket, Waiting};
pub use self::selection::{
    Arriving, NUMBERED, Step, arriving, default_selection, kept, moved, numbered,
};
pub use self::view::{Filter, View, view};
use crate::catalog::{CatalogError, FoundFolder, Profile, ProfileId, Source, sources};
use crate::directory::folder_identity;
use crate::icon::Icon;
use crate::installed::{Found, Installation, InstalledBrowsers, Listing, found};
use crate::launch::{Host, LaunchRequest, Link, StartError, Starter, launch};
use crate::layout::{
    DeletedFolder, Edit, FolderId, Layout, LayoutError, Naming, RemovedRule, Site,
};
use crate::limits::{PathError, path_fits};
use crate::locate::Directories;
use crate::order::Order;
use crate::settings::{
    AddedBrowser, BrowserId, RemovedBrowser, Settings, SettingsEdit, UnreadableBrowser,
};
use crate::store::{EditError, Store, StoreError};
use crate::table::{Family, browser};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Browser {
    pub name: String,
    pub family: Option<Family>,
    pub icon: Option<Icon>,
}

#[derive(Debug, thiserror::Error)]
pub enum RefreshFailure {
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error(transparent)]
    AddedBrowser(#[from] UnreadableBrowser),
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(transparent)]
    Edit(#[from] EditError),
    #[error(
        "No profile {} of the browser data in {} is in the catalog, so it cannot be started",
        profile.selector.display(),
        profile.data_dir.display()
    )]
    NoSuchProfile { profile: ProfileId },
    #[error(transparent)]
    Start(#[from] StartError),
    #[error(transparent)]
    Path(#[from] PathError),
    #[error("The data folder {} is already read for {name}", data_dir.display())]
    DataDirFound { name: String, data_dir: PathBuf },
}

#[derive(Debug)]
#[must_use]
pub struct Launched {
    pub unrecorded: Option<EditError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Changed,
    Unchanged,
}

pub struct Session<D, I, S> {
    directories: Arc<D>,
    installed: Arc<I>,
    starter: S,
    store: Store,
    installations: Vec<Installation>,
    found: Vec<Wanted>,
    listing: Option<Ticket>,
    listed_before: bool,
    shelves: Vec<Shelf>,
    queued: Vec<Read>,
    tickets: u64,
    profiles: Vec<Profile>,
    positions: HashMap<ProfileId, usize>,
    browsers: Vec<Browser>,
    described: Vec<Vec<String>>,
    read_whole: BTreeSet<PathBuf>,
    unsettled: BTreeMap<PathBuf, Ticket>,
    dropped_rules: Vec<Site>,
    removed: Removed,
}

#[derive(Default)]
struct Removed {
    folders: Order<String>,
    rules: Order<Host>,
    browsers: Order<PathBuf>,
    names: Order<ProfileId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Every,
    Idle,
    New,
}

impl<D: Directories, I: InstalledBrowsers, S: Starter> Session<D, I, S> {
    pub fn open(directories: D, installed: I, starter: S) -> Self {
        let store = Store::open(&directories);
        Self::over(store, directories, installed, starter)
    }

    pub fn open_reading(directories: D, installed: I, starter: S) -> Self {
        let store = Store::open_reading(&directories);
        Self::over(store, directories, installed, starter)
    }

    fn over(store: Store, directories: D, installed: I, starter: S) -> Self {
        Self {
            directories: Arc::new(directories),
            installed: Arc::new(installed),
            starter,
            store,
            installations: Vec::new(),
            found: Vec::new(),
            listing: None,
            listed_before: false,
            shelves: Vec::new(),
            queued: Vec::new(),
            tickets: 0,
            profiles: Vec::new(),
            positions: HashMap::new(),
            browsers: Vec::new(),
            described: Vec::new(),
            read_whole: BTreeSet::new(),
            unsettled: BTreeMap::new(),
            dropped_rules: Vec::new(),
            removed: Removed::default(),
        }
    }

    #[must_use]
    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    #[must_use]
    pub fn position(&self, profile: &ProfileId) -> Option<usize> {
        self.positions.get(profile).copied()
    }

    #[must_use]
    pub fn browsers(&self) -> &[Browser] {
        &self.browsers
    }

    #[must_use]
    pub fn sources(&self) -> Vec<&Source> {
        self.shelves
            .iter()
            .filter_map(|held| held.answer.as_ref())
            .flat_map(|got| got.folders.iter().filter(|folder| folder.counted))
            .map(|folder| &folder.source)
            .collect()
    }

    #[must_use]
    pub fn found_folders(&self) -> Vec<FoundFolder> {
        let mut seen = HashSet::new();
        found(self.installed.registrations())
            .into_iter()
            .flat_map(|found| -> Vec<FoundFolder> {
                match found {
                    Found::Known(installation) => sources([installation], &*self.directories)
                        .into_iter()
                        .map(FoundFolder::from)
                        .collect(),
                    Found::Unlisted(registration) => {
                        unlisted_folder(&registration).into_iter().collect()
                    }
                }
            })
            .filter(|folder| seen.insert(folder_identity(&folder.data_dir)))
            .collect()
    }

    #[must_use]
    pub fn directories(&self) -> &D {
        &self.directories
    }

    #[must_use]
    pub fn failures(&self) -> Vec<&RefreshFailure> {
        self.shelves
            .iter()
            .filter_map(|held| held.answer.as_ref())
            .flat_map(|got| {
                got.folders
                    .iter()
                    .filter(|folder| folder.counted)
                    .flat_map(|folder| &folder.failures)
                    .chain(&got.failures)
            })
            .collect()
    }

    #[must_use]
    pub const fn layout(&self) -> &Layout {
        self.store.layout()
    }

    #[must_use]
    pub const fn settings(&self) -> &Settings {
        self.store.settings()
    }

    #[must_use]
    pub const fn store_failure(&self) -> Option<&Arc<StoreError>> {
        self.store.failure()
    }

    #[must_use]
    pub const fn store_stopped(&self) -> bool {
        self.store.stopped()
    }

    #[must_use]
    pub fn launcher_dir(&self) -> Option<&Path> {
        self.store.launcher_dir()
    }

    #[must_use]
    pub fn arriving(&self, link: &Link) -> Arriving {
        if self.awaits(link) {
            return Arriving::Unusable;
        }
        arriving(link, self.layout(), &self.profiles, &self.dropped_rules)
    }

    pub fn reads(&mut self) -> Vec<Read> {
        mem::take(&mut self.queued)
    }

    #[must_use]
    pub fn still_reading(&self) -> Vec<Waiting<'_>> {
        self.shelves
            .iter()
            .filter_map(|held| {
                Some(Waiting {
                    browser: held.wanted.browser(),
                    ticket: held.asked?,
                    answered_before: held.answer.is_some(),
                })
            })
            .collect()
    }

    #[must_use]
    pub fn finding(&self) -> Option<Finding> {
        self.listing.map(|ticket| Finding {
            ticket,
            found_before: self.listed_before,
        })
    }

    #[must_use]
    pub fn nothing_answered(&self) -> bool {
        self.shelves
            .iter()
            .all(|held| held.answer.as_ref().is_none_or(Got::is_empty))
    }

    #[must_use]
    pub fn awaits(&self, link: &Link) -> bool {
        self.layout().rule_for(&link.host()).is_some_and(|ruled| {
            let unread = !self.positions.contains_key(ruled);
            self.listing.is_some()
                || self.shelves.iter().any(|held| {
                    held.asked.is_some()
                        && (held.holds(&ruled.data_dir) || (unread && held.answer.is_none()))
                })
        })
    }

    pub fn abandon_reads(&mut self) {
        self.queued.clear();
        self.listing = None;
        for held in &mut self.shelves {
            held.asked = None;
        }
    }

    fn found_now(&mut self, listed: Listed) {
        self.installations = listed.installations;
        self.found = listed.found;
        self.listed_before = true;
    }

    const fn ticket(&mut self) -> Ticket {
        self.tickets += 1;
        Ticket(self.tickets)
    }

    fn gather(&mut self) -> Shown {
        let mut seen: HashSet<PathBuf> = HashSet::new();
        let mut profiles = Vec::new();
        let mut read_whole = BTreeSet::new();
        let (mut readable, mut unlisted) = (Vec::new(), Vec::new());
        for held in &mut self.shelves {
            let Some(got) = &mut held.answer else {
                continue;
            };
            if let Some(source) = &got.source {
                match held.wanted {
                    Wanted::Unlisted(_) => unlisted.push(source.clone()),
                    Wanted::Installed(_) | Wanted::Added(_) => readable.push(source.clone()),
                }
            }
            for folder in &mut got.folders {
                folder.counted = seen.insert(folder.identity.clone());
                if !folder.counted {
                    continue;
                }
                profiles.extend(folder.profiles.iter().cloned());
                if folder.whole && !self.unsettled.contains_key(&folder.data_dir) {
                    read_whole.insert(folder.data_dir.clone());
                }
            }
        }
        let browsers = browsers(
            &self.installations,
            &unlisted,
            &self.store.settings().added,
            &readable,
        );
        let described = described(self.failures());
        self.store.forget_browsers_names(&profiles);
        named(&mut profiles, self.store.layout());
        let shown = if profiles == self.profiles
            && browsers == self.browsers
            && described == self.described
        {
            Shown::Unchanged
        } else {
            Shown::Changed
        };
        self.positions = profiles
            .iter()
            .enumerate()
            .map(|(at, profile)| (profile.id.clone(), at))
            .collect();
        self.profiles = profiles;
        self.browsers = browsers;
        self.described = described;
        self.read_whole = read_whole;
        self.reconcile_store();
        shown
    }

    fn reconcile_store(&mut self) {
        let ruled = self.store.layout().rules.clone();
        self.store.reconcile(&self.catalog(), &self.read_whole);
        let kept = &self.store.layout().rules;
        let dropped: Vec<Site> = ruled
            .into_iter()
            .filter(|rule| !kept.contains(rule) && !self.dropped_rules.contains(rule))
            .collect();
        self.dropped_rules.extend(dropped);
    }

    pub fn edit_layout(&mut self, edit: &Edit) -> Result<(), SessionError> {
        self.edit_layout_all(slice::from_ref(edit))
    }

    pub fn edit_layout_all(&mut self, edits: &[Edit]) -> Result<(), SessionError> {
        let catalog = self.catalog();
        let edited = self
            .store
            .edit_layout_all(edits, &catalog, &self.read_whole)
            .map(drop);
        self.unsettle_unseen();
        edited?;
        self.show_names();
        Ok(())
    }

    fn unsettle_unseen(&mut self) {
        let after = Ticket(self.tickets + 1);
        let unread: Vec<PathBuf> = self
            .store
            .take_unseen()
            .into_iter()
            .filter(|profile| !self.positions.contains_key(profile))
            .map(|profile| profile.data_dir)
            .collect();
        for data_dir in unread {
            self.read_whole.remove(&data_dir);
            self.unsettled.insert(data_dir, after);
        }
    }

    fn unsettled_idle(&self) -> bool {
        self.unsettled.keys().any(|data_dir| {
            self.shelves
                .iter()
                .any(|held| held.asked.is_none() && held.holds(data_dir))
        })
    }

    pub fn delete_folder(&mut self, folder: FolderId) -> Result<DeletedFolder, SessionError> {
        let catalog = self.catalog();
        let deleted =
            self.store
                .delete_folder(folder, &self.removed.folders, &catalog, &self.read_whole);
        self.unsettle_unseen();
        let deleted = deleted?;
        self.removed.folders = deleted.order().clone();
        Ok(deleted)
    }

    pub fn remove_rule(&mut self, host: &Host) -> Result<RemovedRule, SessionError> {
        let catalog = self.catalog();
        let removed = self
            .store
            .remove_rule(host, &self.removed.rules, &catalog, &self.read_whole);
        self.unsettle_unseen();
        let removed = removed?;
        self.removed.rules = removed.order().clone();
        Ok(removed)
    }

    pub fn name_profile(
        &mut self,
        profile: &ProfileId,
        typed: &str,
    ) -> Result<Naming, SessionError> {
        let listed = self
            .profiles
            .iter()
            .find(|listed| listed.id == *profile)
            .ok_or_else(|| {
                EditError::from(LayoutError::NoSuchProfile {
                    profile: profile.clone(),
                })
            })?
            .clone();
        let catalog = self.catalog();
        let naming = self.store.name_profile(
            &listed,
            typed,
            &self.removed.names,
            &catalog,
            &self.read_whole,
        );
        self.unsettle_unseen();
        let naming = naming?;
        if let Naming::Cleared(dropped) | Naming::MatchesBrowser(dropped) = &naming {
            self.removed.names = dropped.order().clone();
        }
        self.show_names();
        Ok(naming)
    }

    pub fn launch(
        &mut self,
        profile: &ProfileId,
        request: &LaunchRequest,
        at: SystemTime,
        always: bool,
    ) -> Result<Launched, SessionError> {
        self.start_profile(profile, request)?;
        let record = Edit::RecordLaunch {
            profile: profile.clone(),
            at,
            host: request.link.as_ref().map(Link::host),
            always,
        };
        let catalog = self.catalog();
        let unrecorded = self
            .store
            .edit_layout(&record, &catalog, &self.read_whole)
            .err()
            .filter(|error| !matches!(error, EditError::Unavailable(_)));
        self.unsettle_unseen();
        Ok(Launched { unrecorded })
    }

    fn start_profile(
        &self,
        profile: &ProfileId,
        request: &LaunchRequest,
    ) -> Result<(), SessionError> {
        let listed = self
            .profiles
            .iter()
            .find(|listed| listed.id == *profile)
            .ok_or_else(|| SessionError::NoSuchProfile {
                profile: profile.clone(),
            })?;
        Ok(launch(listed, request, &self.starter)?)
    }

    fn forget_rule(&mut self, host: &Host) -> Result<(), EditError> {
        let catalog = self.catalog();
        let forgotten = self.store.forget_rule(host, &catalog, &self.read_whole);
        self.unsettle_unseen();
        forgotten?;
        self.dropped_rules.retain(|rule| rule.host != *host);
        Ok(())
    }

    fn show_names(&mut self) {
        self.store.forget_browsers_names(&self.profiles);
        named(&mut self.profiles, self.store.layout());
    }

    fn catalog(&self) -> BTreeSet<ProfileId> {
        self.profiles
            .iter()
            .map(|profile| profile.id.clone())
            .collect()
    }
}

impl<D, I, S> Session<D, I, S>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers,
    S: Starter,
{
    pub fn start(directories: D, installed: I, starter: S) -> Self {
        let mut session = Self::open(directories, installed, starter);
        session.refresh();
        session
    }

    pub fn refresh(&mut self) -> Shown {
        self.queued.clear();
        self.listing = None;
        let listed = Listed::read(&*self.installed);
        self.found_now(listed);
        let mut shown = self.shelve(Asked::Every);
        for read in self.reads() {
            if self.take(read.answer()) == Shown::Changed {
                shown = Shown::Changed;
            }
        }
        shown
    }

    pub fn take(&mut self, answered: Answered) -> Shown {
        match answered.got {
            Answer::Listed(listed) => {
                if self.listing != Some(answered.ticket) {
                    return Shown::Unchanged;
                }
                self.listing = None;
                self.found_now(listed);
                self.shelve(Asked::Idle)
            }
            Answer::Browser(got) => {
                let Some(held) = self
                    .shelves
                    .iter_mut()
                    .find(|held| held.asked == Some(answered.ticket))
                else {
                    return Shown::Unchanged;
                };
                held.asked = None;
                self.unsettled.retain(|data_dir, after| {
                    answered.ticket < *after
                        || !got
                            .folders
                            .iter()
                            .any(|folder| folder.data_dir == *data_dir)
                });
                held.answer = Some(*got);
                self.gather()
            }
        }
    }

    fn read_of(&self, wanted: &Wanted, ticket: Ticket) -> Read {
        let (wanted, directories) = (wanted.clone(), Arc::clone(&self.directories));
        Read {
            ticket,
            work: Box::new(move || Answer::Browser(Box::new(wanted.read(&*directories)))),
            finds: false,
        }
    }

    fn shelve(&mut self, asked: Asked) -> Shown {
        let wanted = self.found.iter().cloned().chain(
            self.store
                .settings()
                .added
                .iter()
                .cloned()
                .map(Wanted::Added),
        );
        let wanted: Vec<Wanted> = wanted.collect();
        let mut kept = mem::take(&mut self.shelves);
        for wanted in wanted {
            let mut held = kept
                .iter()
                .position(|held| held.wanted == wanted)
                .map_or_else(|| Shelf::new(wanted), |at| kept.remove(at));
            let asks = match asked {
                Asked::Every => true,
                Asked::Idle => held.asked.is_none(),
                Asked::New => held.asked.is_none() && held.answer.is_none(),
            };
            if asks {
                let ticket = self.ticket();
                held.asked = Some(ticket);
                let read = self.read_of(&held.wanted, ticket);
                self.queued.push(read);
            }
            self.shelves.push(held);
        }
        self.gather()
    }

    pub fn edit_settings(&mut self, edit: &SettingsEdit) -> Result<(), SessionError> {
        if let SettingsEdit::AddBrowser {
            executable,
            data_dir,
            icon,
        } = edit
        {
            let mut check = self.check_added(executable, data_dir, icon.as_deref());
            while let Adding::Again(again) = self.add_checked(check.run())? {
                check = *again;
            }
            return Ok(());
        }
        self.edit_settings_all(slice::from_ref(edit))
    }

    pub fn edit_settings_all(&mut self, edits: &[SettingsEdit]) -> Result<(), SessionError> {
        for edit in edits {
            if let SettingsEdit::AddBrowser {
                executable,
                data_dir,
                icon,
            } = edit
            {
                self.check_added(executable, data_dir, icon.as_deref())
                    .run()
                    .verdict()?;
            }
            for path in edit.paths() {
                path_fits(&self.starter, path)?;
            }
        }
        let added = self.store.settings().added.clone();
        if self.store.edit_settings_all(edits)?.added != added {
            self.shelve(Asked::New);
        }
        Ok(())
    }

    pub fn remove_browser(&mut self, browser: BrowserId) -> Result<RemovedBrowser, SessionError> {
        let removed = self.store.remove_browser(browser, &self.removed.browsers)?;
        self.removed.browsers = removed.order().clone();
        self.shelve(Asked::New);
        Ok(removed)
    }

    pub fn read_store_again(&mut self) -> Shown {
        let layout = self.store.layout().clone();
        let settings = self.store.settings().clone();
        let failure = self.store.failure().cloned();
        self.store.read_again();
        self.unsettle_unseen();
        if self.unsettled_idle() {
            self.shelve(Asked::Idle);
        } else if self.store.settings().added == settings.added {
            self.show_names();
            self.reconcile_store();
        } else {
            self.shelve(Asked::New);
        }
        let same_failure = match (&failure, self.store.failure()) {
            (None, None) => true,
            (Some(before), Some(after)) => Arc::ptr_eq(before, after),
            _ => false,
        };
        if same_failure && *self.store.layout() == layout && *self.store.settings() == settings {
            Shown::Unchanged
        } else {
            Shown::Changed
        }
    }
}

impl<D, I, S> Session<D, I, S>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers + Send + Sync + 'static,
    S: Starter,
{
    pub fn reread(&mut self) {
        if self.listing.is_none() {
            let ticket = self.ticket();
            self.listing = Some(ticket);
            let installed = Arc::clone(&self.installed);
            self.queued.push(Read {
                ticket,
                work: Box::new(move || Answer::Listed(Listed::read(&*installed))),
                finds: true,
            });
        }
        self.shelve(Asked::Idle);
    }
}

fn browsers(
    installations: &[Installation],
    unlisted: &[Source],
    added: &[AddedBrowser],
    readable: &[Source],
) -> Vec<Browser> {
    let installed = installations.iter().filter_map(|installation| {
        let family = match &installation.listing {
            Listing::Known { id, .. } => browser(id)?.family,
            Listing::Unlisted { family, .. } => *family,
        };
        Some(Browser {
            name: installation.name.clone(),
            family: Some(family),
            icon: installation.icon.clone(),
        })
    });
    let unlisted = unlisted.iter().map(|source| Browser {
        name: source.browser.clone(),
        family: Some(source.family),
        icon: source.icon.clone(),
    });
    let added = added.iter().map(|added| {
        let source = readable
            .iter()
            .find(|source| source.data_dir == added.data_dir);
        Browser {
            name: added.name.clone(),
            family: source.map(|source| source.family),
            icon: source.and_then(|source| source.icon.clone()),
        }
    });
    let mut browsers: Vec<Browser> = Vec::new();
    for found in installed.chain(unlisted).chain(added) {
        if !browsers
            .iter()
            .any(|listed| listed.name == found.name && listed.family == found.family)
        {
            browsers.push(found);
        }
    }
    browsers
}

fn named(profiles: &mut [Profile], layout: &Layout) {
    for profile in profiles {
        profile.local_name = layout.local_name(&profile.id).map(str::to_owned);
    }
}

fn described(failures: Vec<&RefreshFailure>) -> Vec<Vec<String>> {
    failures
        .into_iter()
        .map(|failure| {
            iter::successors(Some(failure as &(dyn Error + 'static)), |error| {
                (*error).source()
            })
            .map(ToString::to_string)
            .collect()
        })
        .collect()
}
