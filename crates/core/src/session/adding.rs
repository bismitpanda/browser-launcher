use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::catalog::{ProfileId, read_folder};
use crate::directory::folder_identity;
use crate::installed::InstalledBrowsers;
use crate::launch::Starter;
use crate::layout::{Move, Stored};
use crate::limits::{PathError, path_fits};
use crate::locate::Directories;
use crate::session::reading::{Listed, Wanted};
use crate::session::{Asked, Session, SessionError};
use crate::settings::{
    AddedBrowser, BrowserId, CheckedBrowser, CheckedChange, added_source, checked_browser,
    checked_change,
};
use crate::store::{EditError, StoreError};

#[must_use]
pub struct Check<D, I> {
    directories: Arc<D>,
    installed: Arc<I>,
    browser: ToAdd,
    fits: Result<(), PathError>,
    found: Option<Vec<Wanted>>,
    answered: Vec<(Wanted, Vec<PathBuf>)>,
    unavailable: Option<Arc<StoreError>>,
    added: Vec<AddedBrowser>,
    against: Vec<PathBuf>,
}

#[derive(Debug)]
#[must_use]
pub struct Checked {
    browser: ToAdd,
    against: Vec<PathBuf>,
    verdict: Result<CheckedBrowser, SessionError>,
}

#[must_use]
pub enum Adding<D, I> {
    Added,
    Again(Box<Check<D, I>>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BrowserChange {
    pub executable: Option<PathBuf>,
    pub data_dir: Option<PathBuf>,
    pub icon: Option<PathBuf>,
}

#[derive(Debug)]
#[must_use]
pub struct Changing {
    checked: CheckedChange,
    moving: Option<Move>,
}

impl Changing {
    #[must_use]
    pub const fn moving(&self) -> Option<&Move> {
        self.moving.as_ref()
    }
}

#[derive(Debug)]
struct ToAdd {
    executable: PathBuf,
    data_dir: PathBuf,
    icon: Option<PathBuf>,
}

impl<D: Directories, I: InstalledBrowsers> Check<D, I> {
    pub fn run(self) -> Checked {
        let Self {
            directories,
            installed,
            browser,
            fits,
            found,
            answered,
            unavailable,
            added,
            against,
        } = self;
        let verdict = fits.map_err(SessionError::from).and_then(|()| {
            let found = found.unwrap_or_else(|| Listed::read(&*installed).found);
            not_found(&browser.data_dir, &found, &answered, &*directories)?;
            unavailable.map_or(Ok(()), |failure| Err(EditError::Unavailable(failure)))?;
            let checked = checked_browser(
                &added,
                &browser.executable,
                &browser.data_dir,
                browser.icon.as_deref(),
            );
            Ok(checked.map_err(EditError::from)?)
        });
        Checked {
            browser,
            against,
            verdict,
        }
    }
}

impl Checked {
    pub(super) fn verdict(self) -> Result<CheckedBrowser, SessionError> {
        self.verdict
    }
}

impl<D: Directories, I: InstalledBrowsers, S: Starter> Session<D, I, S> {
    pub fn check_added(
        &self,
        executable: &Path,
        data_dir: &Path,
        icon: Option<&Path>,
    ) -> Check<D, I> {
        let fits = [Some(executable), Some(data_dir), icon]
            .into_iter()
            .flatten()
            .try_for_each(|path| path_fits(&self.starter, path));
        Check {
            directories: Arc::clone(&self.directories),
            installed: Arc::clone(&self.installed),
            browser: ToAdd {
                executable: executable.to_path_buf(),
                data_dir: data_dir.to_path_buf(),
                icon: icon.map(Path::to_path_buf),
            },
            fits,
            found: self.listed_before.then(|| self.found.clone()),
            answered: self.answered(),
            unavailable: self.store.failure().cloned(),
            added: self.store.settings().added.clone(),
            against: self.store.settings().data_dirs(),
        }
    }

    pub fn check_change(
        &self,
        browser: BrowserId,
        change: &BrowserChange,
    ) -> Result<Changing, SessionError> {
        let paths = [&change.executable, &change.data_dir, &change.icon];
        for path in paths.into_iter().flatten() {
            path_fits(&self.starter, path)?;
        }
        if let Some(data_dir) = &change.data_dir {
            let found = if self.listed_before {
                self.found.clone()
            } else {
                Listed::read(&*self.installed).found
            };
            not_found(data_dir, &found, &self.answered(), &*self.directories)?;
        }
        if let Some(failure) = self.store.failure() {
            return Err(EditError::Unavailable(Arc::clone(failure)).into());
        }
        let added = &self.store.settings().added;
        let checked = checked_change(
            added,
            browser,
            change.executable.as_deref(),
            change.data_dir.as_deref(),
            change.icon.as_deref(),
        )
        .map_err(EditError::from)?;
        let moving = change.data_dir.as_ref().and_then(|to| {
            let held = added.iter().find(|held| held.id == browser)?;
            (held.data_dir != *to).then(|| Move {
                from: held.data_dir.clone(),
                to: to.clone(),
                profiles: profiles_in(&AddedBrowser {
                    data_dir: to.clone(),
                    ..held.clone()
                }),
            })
        });
        Ok(Changing { checked, moving })
    }

    fn answered(&self) -> Vec<(Wanted, Vec<PathBuf>)> {
        self.shelves
            .iter()
            .filter_map(|held| {
                let got = held.answer.as_ref()?;
                let identities = got.folders.iter().map(|folder| folder.identity.clone());
                Some((held.wanted.clone(), identities.collect()))
            })
            .collect()
    }
}

impl<D, I, S> Session<D, I, S>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers,
    S: Starter,
{
    pub fn add_checked(&mut self, checked: Checked) -> Result<Adding<D, I>, SessionError> {
        let Checked {
            browser,
            against,
            verdict,
        } = checked;
        if against != self.store.settings().data_dirs() {
            return Ok(Adding::Again(Box::new(self.check_added(
                &browser.executable,
                &browser.data_dir,
                browser.icon.as_deref(),
            ))));
        }
        self.store.add_checked(&verdict?)?;
        self.shelve(Asked::New);
        Ok(Adding::Added)
    }

    pub fn change_browser(
        &mut self,
        changing: &Changing,
        stored: Stored,
    ) -> Result<(), SessionError> {
        let edited = match &changing.moving {
            None => self.store.change_browser(&changing.checked).map(drop),
            Some(moving) => {
                let catalog = self.catalog();
                self.store.move_browser(
                    &changing.checked,
                    moving,
                    stored,
                    &catalog,
                    &self.read_whole,
                )
            }
        };
        self.unsettle_unseen();
        edited?;
        self.show_names();
        self.shelve(Asked::New);
        Ok(())
    }
}

fn profiles_in(browser: &AddedBrowser) -> Vec<ProfileId> {
    added_source(browser).map_or_else(
        |_| Vec::new(),
        |source| {
            read_folder(&source)
                .profiles
                .into_iter()
                .map(|profile| profile.id)
                .collect()
        },
    )
}

fn not_found(
    data_dir: &Path,
    found: &[Wanted],
    answered: &[(Wanted, Vec<PathBuf>)],
    directories: &impl Directories,
) -> Result<(), SessionError> {
    let folder = folder_identity(data_dir);
    found
        .iter()
        .find(|wanted| {
            answered
                .iter()
                .find(|(held, _)| held == *wanted)
                .map_or_else(
                    || {
                        wanted
                            .folders(directories)
                            .iter()
                            .any(|candidate| folder_identity(candidate) == folder)
                    },
                    |(_, identities)| identities.contains(&folder),
                )
        })
        .map_or(Ok(()), |wanted| {
            Err(SessionError::DataDirFound {
                name: wanted.browser().to_owned(),
                data_dir: data_dir.to_path_buf(),
            })
        })
}
