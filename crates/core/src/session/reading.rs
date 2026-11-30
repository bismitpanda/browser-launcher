use std::path::{Path, PathBuf};

use crate::catalog::{FoundFolder, Origin, Profile, Source, read_folder, sources};
use crate::chromium::LOCAL_STATE_FILE;
use crate::directory::folder_identity;
use crate::firefox::PROFILES_INI_FILE;
use crate::installed::{
    Found, Installation, InstalledBrowsers, Match, Registration, family_of, found,
};
use crate::locate::Directories;
use crate::session::RefreshFailure;
use crate::settings::{AddedBrowser, added_source};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ticket(pub(super) u64);

#[must_use]
pub struct Read {
    pub(super) ticket: Ticket,
    pub(super) work: Box<dyn FnOnce() -> Answer + Send>,
    pub(super) finds: bool,
}

#[derive(Debug)]
#[must_use]
pub struct Answered {
    pub(super) ticket: Ticket,
    pub(super) got: Answer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting<'a> {
    pub browser: &'a str,
    pub ticket: Ticket,
    pub answered_before: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finding {
    pub ticket: Ticket,
    pub found_before: bool,
}

#[derive(Debug)]
pub(super) enum Answer {
    Browser(Box<Got>),
    Listed(Listed),
}

#[derive(Debug)]
pub(super) struct Listed {
    pub(super) installations: Vec<Installation>,
    pub(super) found: Vec<Wanted>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Wanted {
    Installed(Installation),
    Unlisted(Registration),
    Added(AddedBrowser),
}

#[derive(Debug, Default)]
pub(super) struct Got {
    pub(super) source: Option<Source>,
    pub(super) folders: Vec<Folder>,
    pub(super) failures: Vec<RefreshFailure>,
}

#[derive(Debug)]
pub(super) struct Folder {
    pub(super) source: Source,
    pub(super) data_dir: PathBuf,
    pub(super) identity: PathBuf,
    pub(super) profiles: Vec<Profile>,
    pub(super) failures: Vec<RefreshFailure>,
    pub(super) whole: bool,
    pub(super) counted: bool,
}

pub(super) struct Shelf {
    pub(super) wanted: Wanted,
    pub(super) asked: Option<Ticket>,
    pub(super) answer: Option<Got>,
}

impl Read {
    #[must_use]
    pub const fn ticket(&self) -> Ticket {
        self.ticket
    }

    #[must_use]
    pub const fn finds_browsers(&self) -> bool {
        self.finds
    }

    pub fn answer(self) -> Answered {
        Answered {
            ticket: self.ticket,
            got: (self.work)(),
        }
    }
}

impl Answered {
    #[must_use]
    pub const fn ticket(&self) -> Ticket {
        self.ticket
    }

    #[must_use]
    pub fn data_dirs(&self) -> Vec<&Path> {
        match &self.got {
            Answer::Browser(got) => got.folders.iter().map(|folder| &*folder.data_dir).collect(),
            Answer::Listed(_) => Vec::new(),
        }
    }
}

impl Listed {
    pub(super) fn read(installed: &impl InstalledBrowsers) -> Self {
        let found = found(installed.registrations());
        Self {
            installations: found
                .iter()
                .filter_map(|found| match found {
                    Found::Known(installation) => Some(installation.clone()),
                    Found::Unlisted(_) => None,
                })
                .collect(),
            found: found
                .into_iter()
                .map(|found| match found {
                    Found::Known(installation) => Wanted::Installed(installation),
                    Found::Unlisted(registration) => Wanted::Unlisted(registration),
                })
                .collect(),
        }
    }
}

impl Wanted {
    pub(super) fn browser(&self) -> &str {
        match self {
            Self::Installed(installation) => &installation.name,
            Self::Unlisted(registration) => &registration.name,
            Self::Added(browser) => &browser.name,
        }
    }

    pub(super) fn read(&self, directories: &impl Directories) -> Got {
        match self {
            Self::Installed(installation) => {
                let sources = sources([installation.clone()], directories);
                Got {
                    folders: sources.iter().map(folder).collect(),
                    ..Got::default()
                }
            }
            Self::Unlisted(registration) => unlisted(registration),
            Self::Added(browser) => match added_source(browser) {
                Ok(source) => Got {
                    folders: vec![folder(&source)],
                    source: Some(source),
                    failures: Vec::new(),
                },
                Err(unreadable) => Got {
                    failures: vec![unreadable.into()],
                    ..Got::default()
                },
            },
        }
    }

    pub(super) fn folders(&self, directories: &impl Directories) -> Vec<PathBuf> {
        match self {
            Self::Installed(installation) => sources([installation.clone()], directories)
                .into_iter()
                .map(|source| source.data_dir)
                .collect(),
            Self::Unlisted(registration) => match &registration.matched {
                Match::Unlisted {
                    candidate_data_dirs,
                } => candidate_data_dirs.clone(),
                Match::Entry { .. } => Vec::new(),
            },
            Self::Added(browser) => vec![browser.data_dir.clone()],
        }
    }
}

impl Got {
    pub(super) const fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.failures.is_empty()
    }
}

impl Shelf {
    pub(super) const fn new(wanted: Wanted) -> Self {
        Self {
            wanted,
            asked: None,
            answer: None,
        }
    }

    pub(super) fn holds(&self, data_dir: &Path) -> bool {
        self.answer
            .as_ref()
            .is_some_and(|got| got.folders.iter().any(|folder| folder.data_dir == data_dir))
    }
}

fn unlisted(registration: &Registration) -> Got {
    let Match::Unlisted {
        candidate_data_dirs,
    } = &registration.matched
    else {
        return Got::default();
    };
    let Some((family, data_dir)) = candidate_data_dirs
        .iter()
        .find_map(|data_dir| Some((family_of(data_dir)?, data_dir)))
    else {
        return Got::default();
    };
    let source = Source {
        browser: registration.name.clone(),
        family,
        launch: family.launch_arguments(),
        command: registration.command.clone(),
        data_dir: data_dir.clone(),
        icon: registration.icon.clone(),
        origin: Origin::Unlisted,
    };
    Got {
        folders: vec![folder(&source)],
        source: Some(source),
        failures: Vec::new(),
    }
}

pub(super) fn unlisted_folder(registration: &Registration) -> Option<FoundFolder> {
    let Match::Unlisted {
        candidate_data_dirs,
    } = &registration.matched
    else {
        return None;
    };
    let data_dir = candidate_data_dirs.iter().find(|data_dir| {
        [LOCAL_STATE_FILE, PROFILES_INI_FILE]
            .iter()
            .any(|list| data_dir.join(list).is_file())
    })?;
    Some(FoundFolder {
        browser: registration.name.clone(),
        data_dir: data_dir.clone(),
        origin: Origin::Unlisted,
    })
}

fn folder(source: &Source) -> Folder {
    let read = read_folder(source);
    Folder {
        source: source.clone(),
        data_dir: source.data_dir.clone(),
        identity: folder_identity(&source.data_dir),
        profiles: read.profiles,
        failures: read.failures.into_iter().map(Into::into).collect(),
        whole: read.whole,
        counted: false,
    }
}
