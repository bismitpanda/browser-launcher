mod arrival;
mod selection;
#[cfg(test)]
mod tests;
mod view;

use std::collections::BTreeSet;
use std::error::Error;
use std::iter;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

pub use self::arrival::{Asking, Delivered, Opening, Unruled};
pub use self::selection::{Arriving, Step, arriving, by_digit, default_selection, kept, moved};
pub use self::view::{Filter, QUICK_ROW, View, view};
use crate::catalog::{CatalogError, Profile, ProfileId, Source, read_catalog, sources};
use crate::directory::folder_identity;
use crate::icon::Icon;
use crate::installed::{Installation, InstalledBrowsers, Listing};
use crate::launch::{Host, LaunchRequest, Link, StartError, Starter, launch};
use crate::layout::{DeletedFolder, Edit, FolderId, Layout, RemovedRule, Site};
use crate::limits::{PathError, path_fits};
use crate::locate::Directories;
use crate::order::Order;
use crate::settings::{
    AddedBrowser, BrowserId, RemovedBrowser, Settings, SettingsEdit, UnreadableBrowser,
    added_sources,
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
    directories: D,
    installed: I,
    starter: S,
    store: Store,
    profiles: Vec<Profile>,
    browsers: Vec<Browser>,
    found: Vec<Found>,
    failures: Vec<RefreshFailure>,
    read_whole: BTreeSet<PathBuf>,
    dropped_rules: Vec<Site>,
    removed: Removed,
}

struct Found {
    browser: String,
    folder: PathBuf,
}

#[derive(Default)]
struct Removed {
    folders: Order<String>,
    rules: Order<Host>,
    browsers: Order<PathBuf>,
}

impl<D: Directories, I: InstalledBrowsers, S: Starter> Session<D, I, S> {
    pub fn start(directories: D, installed: I, starter: S) -> Self {
        let store = Store::open(&directories);
        let mut session = Self {
            directories,
            installed,
            starter,
            store,
            profiles: Vec::new(),
            browsers: Vec::new(),
            found: Vec::new(),
            failures: Vec::new(),
            read_whole: BTreeSet::new(),
            dropped_rules: Vec::new(),
            removed: Removed::default(),
        };
        session.refresh();
        session
    }

    #[must_use]
    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    #[must_use]
    pub fn browsers(&self) -> &[Browser] {
        &self.browsers
    }

    #[must_use]
    pub fn failures(&self) -> &[RefreshFailure] {
        &self.failures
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
    pub fn launcher_dir(&self) -> Option<&Path> {
        self.store.launcher_dir()
    }

    #[must_use]
    pub fn arriving(&self, link: &Link) -> Arriving {
        arriving(link, self.layout(), &self.profiles, &self.dropped_rules)
    }

    pub fn refresh(&mut self) -> Shown {
        let installations = self.installed.list();
        let added = added_sources(&self.store.settings().added);
        let browsers = browsers(&installations, &self.store.settings().added, &added.sources);
        let mut read_from = sources(installations, &self.directories);
        self.found = read_from
            .iter()
            .map(|source| Found {
                browser: source.browser.clone(),
                folder: folder_identity(&source.data_dir),
            })
            .collect();
        read_from.extend(added.sources);
        let catalog = read_catalog(&read_from);
        let failures: Vec<RefreshFailure> = catalog
            .failures
            .into_iter()
            .map(RefreshFailure::from)
            .chain(added.unreadable.into_iter().map(RefreshFailure::from))
            .collect();
        let shown = if catalog.profiles == self.profiles
            && browsers == self.browsers
            && described(&failures) == described(&self.failures)
        {
            Shown::Unchanged
        } else {
            Shown::Changed
        };
        self.profiles = catalog.profiles;
        self.browsers = browsers;
        self.failures = failures;
        self.read_whole = catalog.read_whole;
        let ruled = self.store.layout().rules.clone();
        self.store.reconcile(&self.catalog(), &self.read_whole);
        let kept = &self.store.layout().rules;
        self.dropped_rules
            .extend(ruled.into_iter().filter(|rule| !kept.contains(rule)));
        shown
    }

    pub fn edit_layout(&mut self, edit: &Edit) -> Result<(), SessionError> {
        let catalog = self.catalog();
        self.store.edit_layout(edit, &catalog, &self.read_whole)?;
        Ok(())
    }

    pub fn edit_settings(&mut self, edit: &SettingsEdit) -> Result<(), SessionError> {
        for path in edit.paths() {
            path_fits(&self.starter, path)?;
        }
        if let SettingsEdit::AddBrowser { data_dir, .. } = edit {
            self.data_dir_not_found(data_dir)?;
        }
        let added = self.store.settings().added.clone();
        if self.store.edit_settings(edit)?.added != added {
            self.refresh();
        }
        Ok(())
    }

    pub fn delete_folder(&mut self, folder: FolderId) -> Result<DeletedFolder, SessionError> {
        let catalog = self.catalog();
        let deleted =
            self.store
                .delete_folder(folder, &self.removed.folders, &catalog, &self.read_whole)?;
        self.removed.folders = deleted.order().clone();
        Ok(deleted)
    }

    pub fn remove_rule(&mut self, host: &Host) -> Result<RemovedRule, SessionError> {
        let catalog = self.catalog();
        let removed =
            self.store
                .remove_rule(host, &self.removed.rules, &catalog, &self.read_whole)?;
        self.removed.rules = removed.order().clone();
        Ok(removed)
    }

    pub fn remove_browser(&mut self, browser: BrowserId) -> Result<RemovedBrowser, SessionError> {
        let removed = self.store.remove_browser(browser, &self.removed.browsers)?;
        self.removed.browsers = removed.order().clone();
        self.refresh();
        Ok(removed)
    }

    pub fn launch(
        &mut self,
        profile: &ProfileId,
        request: &LaunchRequest,
        at: SystemTime,
        always: bool,
    ) -> Result<Launched, SessionError> {
        let listed = self
            .profiles
            .iter()
            .find(|listed| listed.id == *profile)
            .ok_or_else(|| SessionError::NoSuchProfile {
                profile: profile.clone(),
            })?;
        launch(listed, request, &self.starter)?;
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
        Ok(Launched { unrecorded })
    }

    fn data_dir_not_found(&self, data_dir: &Path) -> Result<(), SessionError> {
        let folder = folder_identity(data_dir);
        self.found
            .iter()
            .find(|found| found.folder == folder)
            .map_or(Ok(()), |found| {
                Err(SessionError::DataDirFound {
                    name: found.browser.clone(),
                    data_dir: data_dir.to_path_buf(),
                })
            })
    }

    fn catalog(&self) -> BTreeSet<ProfileId> {
        self.profiles
            .iter()
            .map(|profile| profile.id.clone())
            .collect()
    }
}

fn browsers(
    installations: &[Installation],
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
    for found in installed.chain(added) {
        if !browsers
            .iter()
            .any(|listed| listed.name == found.name && listed.family == found.family)
        {
            browsers.push(found);
        }
    }
    browsers
}

fn described(failures: &[RefreshFailure]) -> Vec<Vec<String>> {
    failures
        .iter()
        .map(|failure| {
            iter::successors(Some(failure as &(dyn Error + 'static)), |error| {
                (*error).source()
            })
            .map(ToString::to_string)
            .collect()
        })
        .collect()
}
