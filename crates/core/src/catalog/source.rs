use std::path::{Path, PathBuf};

use crate::icon::Icon;
use crate::installed::{Command, Identifier, Installation, Listing};
use crate::locate::{Directories, linux_data_dirs};
use crate::settings::BrowserId;
use crate::table::{BrowserEntry, Family, LaunchArguments, Sandbox, browser};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub browser: String,
    pub family: Family,
    pub launch: LaunchArguments,
    pub command: Command,
    pub data_dir: PathBuf,
    pub icon: Option<Icon>,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundFolder {
    pub browser: String,
    pub data_dir: PathBuf,
    pub origin: Origin,
}

impl From<Source> for FoundFolder {
    fn from(source: Source) -> Self {
        Self {
            browser: source.browser,
            data_dir: source.data_dir,
            origin: source.origin,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    Listed {
        id: &'static str,
        sandbox: Option<Sandbox>,
        place: usize,
    },
    Unlisted,
    Added(BrowserId),
}

pub fn sources(
    installations: impl IntoIterator<Item = Installation>,
    directories: &impl Directories,
) -> Vec<Source> {
    installations
        .into_iter()
        .flat_map(|installation| installation_sources(installation, directories))
        .collect()
}

fn installation_sources(installation: Installation, directories: &impl Directories) -> Vec<Source> {
    let (family, launch, data_dirs) = match installation.listing {
        Listing::Known { id, through } => {
            let Some(entry) = browser(id) else {
                return Vec::new();
            };
            let sandbox = sandbox_of(entry, through);
            let data_dirs = directories
                .data_dirs(entry, through)
                .into_iter()
                .enumerate();
            let placed = data_dirs.map(|(index, data_dir)| {
                let place = place_of(entry, through, &data_dir).unwrap_or(index);
                (Origin::Listed { id, sandbox, place }, data_dir)
            });
            (entry.family, entry.launch, placed.collect())
        }
        Listing::Unlisted { family, data_dir } => (
            family,
            family.launch_arguments(),
            vec![(Origin::Unlisted, data_dir)],
        ),
    };
    data_dirs
        .into_iter()
        .map(|(origin, data_dir)| Source {
            browser: installation.name.clone(),
            family,
            launch,
            command: installation.command.clone(),
            data_dir,
            icon: installation.icon.clone(),
            origin,
        })
        .collect()
}

fn sandbox_of(entry: &BrowserEntry, through: Identifier) -> Option<Sandbox> {
    let Identifier::DesktopId(desktop_id) = through else {
        return None;
    };
    entry
        .linux
        .packages
        .iter()
        .find(|package| package.desktop_id == desktop_id)
        .map(|package| package.sandbox)
}

fn place_of(entry: &BrowserEntry, through: Identifier, data_dir: &Path) -> Option<usize> {
    linux_data_dirs(&entry.linux, through)
        .iter()
        .position(|location| data_dir.ends_with(location.relative.iter().collect::<PathBuf>()))
}
