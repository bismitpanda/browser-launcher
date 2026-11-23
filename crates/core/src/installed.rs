use std::path::{Path, PathBuf};

use crate::chromium::read_user_data_dir;
use crate::firefox::read_listed_profiles;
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
        self.program.is_absolute() && self.program.is_file()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    pub name: String,
    pub command: Command,
    pub listing: Listing,
}

pub trait InstalledBrowsers {
    fn list(&self) -> Vec<Installation>;
}

#[derive(Debug)]
pub enum Match {
    Entry {
        entry: &'static BrowserEntry,
        through: Identifier,
    },
    Unlisted {
        candidate_data_dirs: Vec<PathBuf>,
    },
}

#[derive(Debug)]
pub struct Registration {
    pub name: String,
    pub command: Command,
    pub matched: Match,
}

#[must_use]
pub fn family_of(dir: &Path) -> Option<Family> {
    if read_user_data_dir(dir).is_ok() {
        Some(Family::Chromium)
    } else if read_listed_profiles(dir).is_ok() {
        Some(Family::Firefox)
    } else {
        None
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
            });
        }
    }
    found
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
