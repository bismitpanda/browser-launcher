use std::error::Error;
use std::path::PathBuf;

use crate::table::{BrowserEntry, Location};

pub const LAUNCHER_DIR: &str = "browser-launcher";

pub trait Directories {
    type LauncherDirError: Error + Send + Sync + 'static;

    fn data_dirs(&self, entry: &BrowserEntry) -> Vec<PathBuf>;

    fn launcher_dir(&self) -> Result<PathBuf, Self::LauncherDirError>;
}

pub fn existing_dirs<Base: Copy>(
    locations: &[Location<Base>],
    base_path: impl Fn(Base) -> Option<PathBuf>,
) -> Vec<PathBuf> {
    locations
        .iter()
        .filter_map(|location| {
            let mut path = base_path(location.base)?;
            path.extend(location.relative);
            path.is_dir().then_some(path)
        })
        .collect()
}
