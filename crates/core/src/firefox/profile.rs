use std::path::{Path, PathBuf};

use crate::firefox::profile_groups::ProfileGroupsError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirefoxProfile {
    pub name: String,
    pub directory: PathBuf,
    pub is_default: bool,
    pub store_id: Option<String>,
    pub browser_order: usize,
    pub avatar: Option<String>,
    pub theme_foreground: Option<String>,
    pub theme_background: Option<String>,
}

#[derive(Debug)]
pub struct FirefoxProfiles {
    pub profiles: Vec<FirefoxProfile>,
    pub unread_groups: Vec<ProfileGroupsError>,
}

pub(super) fn relative_directory(browser_dir: &Path, written: &str) -> PathBuf {
    written
        .split('/')
        .fold(browser_dir.to_path_buf(), |directory, component| {
            directory.join(component)
        })
}

pub(super) fn name_from_directory(directory: &Path, written: &str) -> String {
    directory.file_name().map_or_else(
        || written.to_owned(),
        |last| last.to_string_lossy().into_owned(),
    )
}
