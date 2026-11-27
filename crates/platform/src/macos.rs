mod browsers;

use std::env;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use browser_launcher_core::installed::Identifier;
use browser_launcher_core::launch::{FolderOpener, OpenFolderError, Starter};
use browser_launcher_core::limits::{Limits, SystemLimits};
use browser_launcher_core::locate::{Directories, LAUNCHER_DIR, existing_dirs};
use browser_launcher_core::table::{BrowserEntry, MacosBase};
use browser_launcher_core::window::Controls;

pub use self::browsers::MacosBrowsers;
use crate::unix::UnixStarter;

pub const CONTROLS: Controls = Controls::System;

pub const LINKS_BY_CALLBACK: bool = true;

const OPEN: &str = "/usr/bin/open";

const LONGEST_NAME: usize = 255;

const LONGEST_PATH: usize = 1_024;

#[derive(Debug, thiserror::Error)]
pub enum LauncherDirError {
    #[error("The home folder is unknown or not an absolute path")]
    NoHome,
}

#[derive(Debug)]
pub struct MacosDirectories {
    home: Option<PathBuf>,
}

impl MacosDirectories {
    pub(crate) fn read() -> Self {
        Self {
            home: env::home_dir(),
        }
    }

    fn home(&self) -> Option<&Path> {
        self.home.as_deref().filter(|home| home.is_absolute())
    }

    fn base(&self, base: MacosBase) -> Option<PathBuf> {
        match base {
            MacosBase::Home => self.home().map(Path::to_path_buf),
            MacosBase::Applications => Some(PathBuf::from("/Applications")),
            MacosBase::ApplicationSupport => self
                .home()
                .map(|home| home.join("Library/Application Support")),
        }
    }
}

impl Directories for MacosDirectories {
    type LauncherDirError = LauncherDirError;

    fn data_dirs(&self, entry: &BrowserEntry, _through: Identifier) -> Vec<PathBuf> {
        existing_dirs(entry.macos.data_dirs, |base| self.base(base))
    }

    fn launcher_dir(&self) -> Result<PathBuf, LauncherDirError> {
        self.base(MacosBase::ApplicationSupport)
            .map(|support| support.join(LAUNCHER_DIR))
            .ok_or(LauncherDirError::NoHome)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MacosOpener;

impl FolderOpener for MacosOpener {
    fn open_folder(&self, folder: &Path) -> Result<(), OpenFolderError> {
        Ok(UnixStarter.start(Path::new(OPEN), &[folder.into()])?)
    }
}

impl SystemLimits for UnixStarter {
    fn length(&self, text: &OsStr) -> usize {
        text.as_bytes().len()
    }

    fn limits(&self) -> Limits {
        Limits {
            name: LONGEST_NAME,
            path: LONGEST_PATH,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use browser_launcher_core::installed::Identifier;
    use browser_launcher_core::limits::path_fits;
    use browser_launcher_core::locate::Directories;
    use browser_launcher_core::table::{BrowserEntry, Location, Macos, MacosBase};

    use super::{LauncherDirError, MacosDirectories};
    use crate::fixture::{self, folders};
    use crate::unix::UnixStarter;

    fn entry(data_dirs: &'static [Location<MacosBase>]) -> BrowserEntry {
        let entry = fixture::entry();
        BrowserEntry {
            macos: Macos {
                data_dirs,
                ..entry.macos
            },
            ..entry
        }
    }

    const THROUGH_BUNDLE_ID: Identifier = Identifier::BundleId("org.quillmere.Quillmere");

    fn with_home(home: Option<PathBuf>) -> MacosDirectories {
        MacosDirectories { home }
    }

    #[test]
    fn a_home_location_resolves_under_the_home_folder() {
        let home = folders(&[".quillmere/nest"]);
        let directories = with_home(Some(home.path().to_path_buf()));

        let found = directories.data_dirs(
            &entry(&[Location {
                base: MacosBase::Home,
                relative: &[".quillmere", "nest"],
            }]),
            THROUGH_BUNDLE_ID,
        );

        assert_eq!(found, vec![home.path().join(".quillmere/nest")]);
    }

    #[test]
    fn an_application_support_location_resolves_under_library_application_support() {
        let home = folders(&["Library/Application Support/Quillmere", "Quillmere"]);
        let directories = with_home(Some(home.path().to_path_buf()));

        let found = directories.data_dirs(
            &entry(&[Location {
                base: MacosBase::ApplicationSupport,
                relative: &["Quillmere"],
            }]),
            THROUGH_BUNDLE_ID,
        );

        assert_eq!(
            found,
            vec![home.path().join("Library/Application Support/Quillmere")]
        );
    }

    #[test]
    fn an_unknown_home_leaves_the_home_unresolved() {
        let directories = with_home(None);

        assert_eq!(directories.base(MacosBase::Home), None);
    }

    #[test]
    fn an_unknown_home_leaves_application_support_unresolved() {
        let directories = with_home(None);

        assert_eq!(directories.base(MacosBase::ApplicationSupport), None);
    }

    #[test]
    fn a_relative_home_leaves_the_home_unresolved() {
        let directories = with_home(Some(PathBuf::from("wren")));

        assert_eq!(directories.base(MacosBase::Home), None);
    }

    #[test]
    fn the_launcher_dir_is_under_library_application_support() {
        let directories = with_home(Some(PathBuf::from("/Users/wren")));

        assert_eq!(
            directories.launcher_dir().unwrap(),
            PathBuf::from("/Users/wren/Library/Application Support/browser-launcher")
        );
    }

    #[test]
    fn resolving_the_launcher_dir_creates_nothing() {
        let home = folders(&[]);
        let directories = with_home(Some(home.path().to_path_buf()));

        directories.launcher_dir().unwrap();

        assert!(!home.path().join("Library").exists());
    }

    #[test]
    fn the_launcher_dir_is_unresolved_when_the_home_is_unknown() {
        let directories = with_home(None);

        assert!(matches!(
            directories.launcher_dir(),
            Err(LauncherDirError::NoHome)
        ));
    }

    #[test]
    fn a_name_is_counted_in_bytes_so_two_byte_letters_fill_it_at_half_the_count() {
        let fits = |letters| path_fits(&UnixStarter, &Path::new("/srv").join("é".repeat(letters)));

        assert_eq!([fits(127).is_ok(), fits(128).is_ok()], [true, false]);
    }
}
