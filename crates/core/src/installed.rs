#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use crate::chromium::{UserDataError, read_user_data_dir};
use crate::directory::DirectoryError;
use crate::firefox::{BrowserDirError, read_listed_profiles};
use crate::icon::Icon;
use crate::table::{BrowserEntry, Family, Location, MacosBase, WindowsBase};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Identifier {
    DesktopId(&'static str),
    BundleId(&'static str),
    ExecutableName(&'static str),
    MacosExecutable(Location<MacosBase>),
    WindowsExecutable(Location<WindowsBase>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listing {
    Known {
        id: &'static str,
        through: Identifier,
    },
    Unlisted {
        family: Family,
        data_dir: PathBuf,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub program: PathBuf,
    pub leading_arguments: Vec<String>,
}

impl Command {
    #[must_use]
    pub fn program_is_an_absolute_file(&self) -> bool {
        is_an_absolute_file(&self.program)
    }
}

#[must_use]
pub fn is_an_absolute_file(path: &Path) -> bool {
    path.is_absolute() && path.is_file()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    pub name: String,
    pub command: Command,
    pub listing: Listing,
    pub icon: Option<Icon>,
}

pub trait InstalledBrowsers {
    fn list(&self) -> Vec<Installation>;

    fn registrations(&self) -> Vec<Registration> {
        self.list().into_iter().filter_map(registered).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Known(Installation),
    Unlisted(Registration),
}

#[derive(Debug, thiserror::Error)]
pub enum DataDirError {
    #[error(transparent)]
    Directory(#[from] DirectoryError),
    #[error("The folder {} holds no browser profile file", data_dir.display())]
    NotABrowserFolder { data_dir: PathBuf },
    #[error(transparent)]
    Chromium(UserDataError),
    #[error(transparent)]
    Firefox(BrowserDirError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Match {
    Entry {
        entry: &'static BrowserEntry,
        through: Identifier,
    },
    Unlisted {
        candidate_data_dirs: Vec<PathBuf>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registration {
    pub name: String,
    pub command: Command,
    pub matched: Match,
    pub icon: Option<Icon>,
}

#[must_use]
pub fn family_of(dir: &Path) -> Option<Family> {
    data_dir_family(dir).ok()
}

pub fn data_dir_family(data_dir: &Path) -> Result<Family, DataDirError> {
    let chromium = match read_user_data_dir(data_dir) {
        Ok(_) => return Ok(Family::Chromium),
        Err(UserDataError::Directory(error)) => return Err(error.into()),
        Err(UserDataError::NotChromiumDirectory { .. }) => None,
        Err(error) => Some(DataDirError::Chromium(error)),
    };
    match read_listed_profiles(data_dir) {
        Ok(_) => Ok(Family::Firefox),
        Err(BrowserDirError::NotFirefoxDirectory { .. }) => {
            Err(chromium.unwrap_or_else(|| DataDirError::NotABrowserFolder {
                data_dir: data_dir.to_path_buf(),
            }))
        }
        Err(error) => Err(chromium.unwrap_or(DataDirError::Firefox(error))),
    }
}

pub fn installations(registrations: impl IntoIterator<Item = Registration>) -> Vec<Installation> {
    let mut found: Vec<Installation> = Vec::new();
    for registration in registrations {
        let command = registration.command;
        if !command.program_is_an_absolute_file() {
            continue;
        }
        let Some(listing) = listing(registration.matched) else {
            continue;
        };
        if found
            .iter()
            .all(|installation| installation.command != command)
        {
            found.push(Installation {
                name: registration.name,
                command,
                listing,
                icon: registration.icon,
            });
        }
    }
    found
}

pub fn found(registrations: impl IntoIterator<Item = Registration>) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    for registration in registrations {
        let same = found
            .iter()
            .position(|earlier| earlier.command() == &registration.command);
        match (registration.matched, same) {
            (Match::Entry { entry, through }, same) => {
                let known = Found::Known(Installation {
                    name: registration.name,
                    command: registration.command,
                    listing: Listing::Known {
                        id: entry.id,
                        through,
                    },
                    icon: registration.icon,
                });
                match same {
                    None => found.push(known),
                    Some(at) if matches!(found[at], Found::Unlisted(_)) => found[at] = known,
                    Some(_) => {}
                }
            }
            (matched @ Match::Unlisted { .. }, None) => found.push(Found::Unlisted(Registration {
                matched,
                ..registration
            })),
            (Match::Unlisted { .. }, Some(_)) => {}
        }
    }
    found
}

impl Found {
    #[must_use]
    pub const fn command(&self) -> &Command {
        match self {
            Self::Known(installation) => &installation.command,
            Self::Unlisted(registration) => &registration.command,
        }
    }
}

fn registered(installation: Installation) -> Option<Registration> {
    let matched = match installation.listing {
        Listing::Known { id, through } => Match::Entry {
            entry: crate::table::browser(id)?,
            through,
        },
        Listing::Unlisted { data_dir, .. } => Match::Unlisted {
            candidate_data_dirs: vec![data_dir],
        },
    };
    Some(Registration {
        name: installation.name,
        command: installation.command,
        matched,
        icon: installation.icon,
    })
}

fn listing(matched: Match) -> Option<Listing> {
    match matched {
        Match::Entry { entry, through } => Some(Listing::Known {
            id: entry.id,
            through,
        }),
        Match::Unlisted {
            candidate_data_dirs,
        } => candidate_data_dirs.into_iter().find_map(|data_dir| {
            Some(Listing::Unlisted {
                family: family_of(&data_dir)?,
                data_dir,
            })
        }),
    }
}
