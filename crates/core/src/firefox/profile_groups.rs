use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::firefox::group_database::{GroupDatabaseError, GroupRow, read_group_database};
use crate::firefox::profile::{
    FirefoxProfile, FirefoxProfiles, name_from_directory, relative_directory,
};

const PROFILE_GROUPS_DIR: &str = "Profile Groups";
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

struct Member {
    name: String,
    directory: PathBuf,
    avatar: Option<String>,
    theme_foreground: Option<String>,
    theme_background: Option<String>,
}

type Group = (String, Vec<Member>);

pub(super) fn read_profile_groups(
    browser_dir: &Path,
    listed: Vec<FirefoxProfile>,
) -> FirefoxProfiles {
    let groups_dir = browser_dir.join(PROFILE_GROUPS_DIR);
    let databases = match group_databases(&groups_dir) {
        Ok(databases) => databases,
        Err(source) => {
            return FirefoxProfiles {
                profiles: listed,
                unread_groups: vec![ProfileGroupsError::Unlistable {
                    path: groups_dir,
                    source,
                }],
            };
        }
    };

    let mut profiles = listed;
    let mut groups: Vec<Group> = Vec::new();
    let mut unread_groups = Vec::new();
    for (store_id, database) in databases {
        match read_group_database(&database) {
            Ok(rows) => {
                let members = rows
                    .into_iter()
                    .filter_map(|row| join_row(browser_dir, row, &mut profiles))
                    .collect();
                groups.push((store_id, members));
            }
            Err(error) => unread_groups.push(error.into()),
        }
    }
    FirefoxProfiles {
        profiles: place_members(profiles, groups),
        unread_groups,
    }
}

fn group_databases(groups_dir: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let entries = match fs::read_dir(groups_dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut databases = Vec::new();
    for entry in entries {
        let entry = entry?;
        if let Some(store_id) = entry
            .file_name()
            .to_string_lossy()
            .strip_suffix(DATABASE_SUFFIX)
        {
            databases.push((store_id.to_owned(), entry.path()));
        }
    }
    databases.sort();
    Ok(databases)
}

fn join_row(browser_dir: &Path, row: GroupRow, listed: &mut [FirefoxProfile]) -> Option<Member> {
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
    Some(Member {
        name: row
            .name
            .unwrap_or_else(|| name_from_directory(&directory, &row.path)),
        directory,
        avatar: row.avatar,
        theme_foreground: row.theme_foreground,
        theme_background: row.theme_background,
    })
}

fn place_members(listed: Vec<FirefoxProfile>, mut groups: Vec<Group>) -> Vec<FirefoxProfile> {
    let mut placed = Vec::new();
    for profile in listed {
        let carried = profile
            .store_id
            .as_ref()
            .and_then(|store_id| groups.iter().position(|(id, _)| id == store_id))
            .map(|index| groups.remove(index));
        placed.push(FirefoxProfile {
            browser_order: placed.len(),
            ..profile
        });
        if let Some(group) = carried {
            place_group(&mut placed, group);
        }
    }
    for group in groups {
        place_group(&mut placed, group);
    }
    placed
}

fn place_group(placed: &mut Vec<FirefoxProfile>, (store_id, members): Group) {
    for member in members {
        placed.push(FirefoxProfile {
            name: member.name,
            directory: member.directory,
            is_default: false,
            store_id: Some(store_id.clone()),
            browser_order: placed.len(),
            avatar: member.avatar,
            theme_foreground: member.theme_foreground,
            theme_background: member.theme_background,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use proptest::prelude::*;

    use super::{Group, Member, place_members};
    use crate::firefox::profile::FirefoxProfile;

    fn listed_profile(position: usize, store: Option<u8>) -> FirefoxProfile {
        FirefoxProfile {
            name: format!("Listed {position}"),
            directory: PathBuf::from(format!("listed-{position}")),
            is_default: position == 0,
            store_id: store.map(|store| format!("store-{store}")),
            browser_order: position,
            avatar: None,
            theme_foreground: None,
            theme_background: None,
        }
    }

    fn group(store: u8, size: usize) -> Group {
        let members = (0..size)
            .map(|index| Member {
                name: format!("Member {store}.{index}"),
                directory: PathBuf::from(format!("member-{store}-{index}")),
                avatar: Some("star".to_owned()),
                theme_foreground: Some("#010203".to_owned()),
                theme_background: Some("#fdfeff".to_owned()),
            })
            .collect();
        (format!("store-{store}"), members)
    }

    proptest! {
        #[test]
        fn placing_members_keeps_the_listed_order_and_places_every_profile_once_at_its_position(
            stores in prop::collection::vec(prop::option::of(0..4_u8), 0..8),
            sizes in prop::collection::btree_map(0..6_u8, 0..4_usize, 0..6)
                .prop_map(|sizes| sizes.into_iter().collect::<Vec<_>>())
                .prop_shuffle(),
        ) {
            let listed: Vec<FirefoxProfile> = stores
                .iter()
                .enumerate()
                .map(|(position, store)| listed_profile(position, *store))
                .collect();
            let groups: Vec<Group> = sizes.iter().map(|(store, size)| group(*store, *size)).collect();
            let mut expected: Vec<PathBuf> = listed
                .iter()
                .map(|profile| profile.directory.clone())
                .chain(groups.iter().flat_map(|(_, members)| {
                    members.iter().map(|member| member.directory.clone())
                }))
                .collect();
            expected.sort();
            let listed_directories: Vec<PathBuf> =
                listed.iter().map(|profile| profile.directory.clone()).collect();

            let placed = place_members(listed, groups);

            let mut directories: Vec<PathBuf> =
                placed.iter().map(|profile| profile.directory.clone()).collect();
            let listed_in_placed: Vec<PathBuf> = directories
                .iter()
                .filter(|directory| directory.to_string_lossy().starts_with("listed-"))
                .cloned()
                .collect();
            directories.sort();
            prop_assert_eq!(directories, expected);
            prop_assert_eq!(listed_in_placed, listed_directories);
            prop_assert_eq!(
                placed.iter().map(|profile| profile.browser_order).collect::<Vec<_>>(),
                (0..placed.len()).collect::<Vec<_>>()
            );
        }
    }
}
