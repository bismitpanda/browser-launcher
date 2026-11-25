use std::error::Error;
use std::path::{Path, PathBuf};
use std::{fs, io};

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
        .filter(|path| {
            present(
                fs::metadata(path)
                    .map(|metadata| metadata.is_dir())
                    .map_err(|error| error.kind()),
            )
        })
        .collect()
}

const fn present(examined: Result<bool, io::ErrorKind>) -> bool {
    match examined {
        Ok(is_dir) => is_dir,
        Err(kind) => !matches!(kind, io::ErrorKind::NotFound | io::ErrorKind::NotADirectory),
    }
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

#[cfg(test)]
mod tests {
    use std::io;

    use super::present;

    #[test]
    fn a_folder_the_launcher_may_not_examine_is_kept_to_be_reported_as_unreadable() {
        assert!(present(Err(io::ErrorKind::PermissionDenied)));
    }

    #[test]
    fn a_path_that_is_not_there_or_runs_through_a_file_is_left_out() {
        assert_eq!(
            [
                present(Err(io::ErrorKind::NotFound)),
                present(Err(io::ErrorKind::NotADirectory)),
                present(Ok(false)),
            ],
            [false; 3]
        );
    }
}
