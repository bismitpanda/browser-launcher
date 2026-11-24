use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};

use crate::installed::Identifier;
use crate::table::{BrowserEntry, Linux, LinuxBase, Location};

pub const LAUNCHER_DIR: &str = "browser-launcher";

pub trait Directories {
    type LauncherDirError: Error + Send + Sync + 'static;

    fn data_dirs(&self, entry: &BrowserEntry, through: Identifier) -> Vec<PathBuf>;

    fn launcher_dir(&self) -> Result<PathBuf, Self::LauncherDirError>;
}

pub trait Privacy {
    fn keep_dir_private(&self, dir: &Path) -> io::Result<()>;

    fn keep_file_private(&self, file: &Path) -> io::Result<()>;
}

pub fn existing_dirs<Base: Copy>(
    locations: &[Location<Base>],
    base_path: impl Fn(Base) -> Option<PathBuf>,
) -> Vec<PathBuf> {
    locations
        .iter()
        .filter_map(|location| location.path(&base_path))
        .filter(|path| path.is_dir())
        .collect()
}

#[must_use]
pub fn linux_data_dirs(linux: &Linux, through: Identifier) -> &[Location<LinuxBase>] {
    match through {
        Identifier::ExecutableName(_) => linux.native.data_dirs,
        Identifier::DesktopId(desktop_id) if linux.native.desktop_ids.contains(&desktop_id) => {
            linux.native.data_dirs
        }
        Identifier::DesktopId(desktop_id) => linux
            .packages
            .iter()
            .find(|package| package.desktop_id == desktop_id)
            .map_or(&[], |package| package.data_dir.as_slice()),
        Identifier::BundleId(_)
        | Identifier::MacosExecutable(_)
        | Identifier::WindowsExecutable(_) => &[],
    }
}
