use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::directory::folder_identity;
use crate::installed::InstalledBrowsers;
use crate::launch::Starter;
use crate::limits::{PathError, path_fits};
use crate::locate::Directories;
use crate::session::reading::{Listed, Wanted};
use crate::session::{Asked, Session, SessionError};
use crate::settings::{AddedBrowser, CheckedBrowser, checked_browser};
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
            answered: self
                .shelves
                .iter()
                .filter_map(|held| {
                    let got = held.answer.as_ref()?;
                    let identities = got.folders.iter().map(|folder| folder.identity.clone());
                    Some((held.wanted.clone(), identities.collect()))
                })
                .collect(),
            unavailable: self.store.failure().cloned(),
            added: self.store.settings().added.clone(),
            against: self.store.settings().data_dirs(),
        }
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
