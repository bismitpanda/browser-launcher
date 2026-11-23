use std::path::PathBuf;

use crate::icon::Icon;
use crate::installed::{Command, Installation, Listing};
use crate::locate::Directories;
use crate::table::{Family, LaunchArguments, browser};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub browser: String,
    pub family: Family,
    pub launch: LaunchArguments,
    pub command: Command,
    pub data_dir: PathBuf,
    pub icon: Option<Icon>,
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
            (
                entry.family,
                entry.launch,
                directories.data_dirs(entry, through),
            )
        }
        Listing::Unlisted { family, data_dir } => {
            (family, family.launch_arguments(), vec![data_dir])
        }
    };
    data_dirs
        .into_iter()
        .map(|data_dir| Source {
            browser: installation.name.clone(),
            family,
            launch,
            command: installation.command.clone(),
            data_dir,
            icon: installation.icon.clone(),
        })
        .collect()
}
