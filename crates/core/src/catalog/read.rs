use std::collections::{BTreeSet, HashSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::catalog::profile::{FirefoxPicture, Picture, Profile, ProfileId, cut_name};
use crate::catalog::source::Source;
use crate::chromium::{UserDataError, read_user_data_dir, resolve_picture};
use crate::directory::{DirectoryError, folder_identity};
use crate::firefox::{BrowserDirError, ProfileGroupsError, SkippedProfile, read_browser_dir};
use crate::table::Family;

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error("The profiles of {browser} in {} cannot be read", data_dir.display())]
    Chromium {
        browser: String,
        data_dir: PathBuf,
        #[source]
        source: UserDataError,
    },
    #[error("The profiles of {browser} in {} cannot be read", data_dir.display())]
    Firefox {
        browser: String,
        data_dir: PathBuf,
        #[source]
        source: BrowserDirError,
    },
    #[error("A profile group of {browser} in {} cannot be read", data_dir.display())]
    ProfileGroup {
        browser: String,
        data_dir: PathBuf,
        #[source]
        source: ProfileGroupsError,
    },
    #[error(
        "The profile {} of {browser} in {} is skipped, because its folder {} is marked as a full path and is not one",
        profile.name,
        data_dir.display(),
        profile.written
    )]
    Skipped {
        browser: String,
        data_dir: PathBuf,
        profile: SkippedProfile,
    },
}

#[derive(Debug, Default)]
pub struct Catalog {
    pub profiles: Vec<Profile>,
    pub failures: Vec<CatalogError>,
    pub read_whole: BTreeSet<PathBuf>,
}

struct Listed {
    selector: OsString,
    name: String,
    account: Option<String>,
    account_name: Option<String>,
    picture: Picture,
    last_used: Option<SystemTime>,
    is_managed: bool,
}

#[must_use]
pub fn read_catalog(sources: &[Source]) -> Catalog {
    let mut catalog = Catalog::default();
    let mut read_dirs: HashSet<PathBuf> = HashSet::new();
    let mut ids: HashSet<ProfileId> = HashSet::new();
    for source in sources {
        if !read_dirs.insert(folder_identity(&source.data_dir)) {
            continue;
        }
        let failures_before = catalog.failures.len();
        let Some(read) = read_source(source, &mut catalog.failures) else {
            continue;
        };
        if catalog.failures.len() == failures_before {
            catalog.read_whole.insert(source.data_dir.clone());
        }
        for mut listed in read {
            listed.name.truncate(cut_name(&listed.name).len());
            let id = ProfileId {
                data_dir: source.data_dir.clone(),
                selector: listed.selector,
            };
            if !ids.insert(id.clone()) {
                continue;
            }
            catalog.profiles.push(Profile {
                id,
                browser: source.browser.clone(),
                family: source.family,
                launch: source.launch,
                command: source.command.clone(),
                icon: source.icon.clone(),
                name: listed.name,
                account: listed.account,
                account_name: listed.account_name,
                picture: listed.picture,
                last_used: listed.last_used,
                is_managed: listed.is_managed,
            });
        }
    }
    catalog
}

fn read_source(source: &Source, failures: &mut Vec<CatalogError>) -> Option<Vec<Listed>> {
    match source.family {
        Family::Chromium => read_chromium(source, failures),
        Family::Firefox => read_firefox(source, failures),
    }
}

fn read_chromium(source: &Source, failures: &mut Vec<CatalogError>) -> Option<Vec<Listed>> {
    let state = match read_user_data_dir(&source.data_dir) {
        Ok(state) => state,
        Err(UserDataError::Directory(DirectoryError::Missing { .. })) => return None,
        Err(error) => {
            failures.push(CatalogError::Chromium {
                browser: source.browser.clone(),
                data_dir: source.data_dir.clone(),
                source: error,
            });
            return None;
        }
    };
    let listed = state
        .profiles
        .into_iter()
        .map(|profile| Listed {
            picture: Picture::Chromium(resolve_picture(&source.data_dir, &profile)),
            selector: profile.key.as_str().into(),
            name: profile.name,
            account: profile.account,
            account_name: profile.account_name,
            last_used: profile.last_active,
            is_managed: profile.is_managed,
        })
        .collect();
    Some(listed)
}

fn read_firefox(source: &Source, failures: &mut Vec<CatalogError>) -> Option<Vec<Listed>> {
    let read = match read_browser_dir(&source.data_dir) {
        Ok(read) => read,
        Err(BrowserDirError::Directory(DirectoryError::Missing { .. })) => return None,
        Err(error) => {
            failures.push(CatalogError::Firefox {
                browser: source.browser.clone(),
                data_dir: source.data_dir.clone(),
                source: error,
            });
            return None;
        }
    };
    failures.extend(
        read.unread_groups
            .into_iter()
            .map(|error| CatalogError::ProfileGroup {
                browser: source.browser.clone(),
                data_dir: source.data_dir.clone(),
                source: error,
            }),
    );
    failures.extend(
        read.skipped
            .into_iter()
            .map(|profile| CatalogError::Skipped {
                browser: source.browser.clone(),
                data_dir: source.data_dir.clone(),
                profile,
            }),
    );
    let listed = read
        .profiles
        .into_iter()
        .map(|profile| Listed {
            selector: profile.directory.into_os_string(),
            name: profile.name,
            account: None,
            account_name: None,
            picture: Picture::Firefox(FirefoxPicture {
                avatar: profile.avatar,
                theme_foreground: profile.theme_foreground,
                theme_background: profile.theme_background,
            }),
            last_used: None,
            is_managed: false,
        })
        .collect();
    Some(listed)
}
