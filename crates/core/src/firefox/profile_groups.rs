use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::firefox::group_database::{GroupDatabaseError, GroupRow, read_group_database};
use crate::firefox::profile::{
    FirefoxProfile, FirefoxProfiles, ListedProfiles, name_from_directory, relative_directory,
};

pub(super) const PROFILE_GROUPS_DIR: &str = "Profile Groups";
const DATABASE_SUFFIX: &str = ".sqlite";

#[derive(Debug, thiserror::Error)]
pub enum ProfileGroupsError {
    #[error("The profile groups folder {} cannot be listed", path.display())]
    Unlistable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Database(#[from] GroupDatabaseError),
}

pub(super) fn read_profile_groups(browser_dir: &Path, listed: ListedProfiles) -> FirefoxProfiles {
    let ListedProfiles { profiles, skipped } = listed;
    let groups_dir = browser_dir.join(PROFILE_GROUPS_DIR);
    let databases = match group_databases(&groups_dir) {
        Ok(databases) => databases,
        Err(source) => {
            return FirefoxProfiles {
                profiles,
                skipped,
                unread_groups: vec![ProfileGroupsError::Unlistable {
                    path: groups_dir,
                    source,
                }],
            };
        }
    };

    let mut profiles = profiles;
    let mut members = Vec::new();
    let mut unread_groups = Vec::new();
    for database in databases {
        match read_group_database(&database) {
            Ok(rows) => members.extend(
                rows.into_iter()
                    .filter_map(|row| join_row(browser_dir, row, &mut profiles)),
            ),
            Err(error) => unread_groups.push(error.into()),
        }
    }
    profiles.extend(members);
    FirefoxProfiles {
        profiles,
        skipped,
        unread_groups,
    }
}

fn group_databases(groups_dir: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(groups_dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut databases = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry
            .file_name()
            .to_string_lossy()
            .ends_with(DATABASE_SUFFIX)
        {
            databases.push(entry.path());
        }
    }
    databases.sort();
    Ok(databases)
}

fn join_row(
    browser_dir: &Path,
    row: GroupRow,
    listed: &mut [FirefoxProfile],
) -> Option<FirefoxProfile> {
    let directory = if Path::new(&row.path).is_absolute() {
        PathBuf::from(&row.path)
    } else {
        relative_directory(browser_dir, &row.path)
    };
    if let Some(profile) = listed
        .iter_mut()
        .find(|profile| profile.directory == directory)
    {
        if let Some(name) = row.name {
            profile.name = name;
        }
        profile.avatar = row.avatar;
        profile.theme_foreground = row.theme_foreground;
        profile.theme_background = row.theme_background;
        return None;
    }
    Some(FirefoxProfile {
        name: row
            .name
            .unwrap_or_else(|| name_from_directory(&directory, &row.path)),
        directory,
        is_default: false,
        avatar: row.avatar,
        theme_foreground: row.theme_foreground,
        theme_background: row.theme_background,
    })
}
