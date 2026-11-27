mod browsers;
mod starter;

use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use browser_launcher_core::installed::Identifier;
use browser_launcher_core::limits::{Limits, SystemLimits};
use browser_launcher_core::locate::{Directories, LAUNCHER_DIR, Privacy, existing_dirs};
use browser_launcher_core::table::{BrowserEntry, WindowsBase};
use browser_launcher_core::window::Controls;
use known_folders::{KnownFolder, get_known_folder_path};

pub use self::browsers::WindowsBrowsers;
pub use self::starter::{WindowsOpener, WindowsStarter};

pub const CONTROLS: Controls = Controls::Marked;

pub const LINKS_BY_CALLBACK: bool = false;

const LONGEST_NAME: usize = 255;

const LONGEST_PATH: usize = 260;

#[derive(Debug, thiserror::Error)]
pub enum LauncherDirError {
    #[error("Windows reports no roaming application data folder")]
    NoRoamingAppData,
}

#[derive(Debug)]
pub struct WindowsDirectories {
    local_app_data: Option<PathBuf>,
    roaming_app_data: Option<PathBuf>,
    program_files: Option<PathBuf>,
    program_files_x86: Option<PathBuf>,
}

impl WindowsDirectories {
    pub(crate) fn read() -> Self {
        Self {
            local_app_data: get_known_folder_path(KnownFolder::LocalAppData),
            roaming_app_data: get_known_folder_path(KnownFolder::RoamingAppData),
            program_files: get_known_folder_path(KnownFolder::ProgramFiles),
            program_files_x86: get_known_folder_path(KnownFolder::ProgramFilesX86),
        }
    }

    fn base(&self, base: WindowsBase) -> Option<PathBuf> {
        match base {
            WindowsBase::LocalAppData => self.local_app_data.clone(),
            WindowsBase::RoamingAppData => self.roaming_app_data.clone(),
            WindowsBase::ProgramFiles => self.program_files.clone(),
            WindowsBase::ProgramFilesX86 => self.program_files_x86.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsPrivacy;

// NOTE: the per-user local application data folder's own access control keeps this private.
impl Privacy for WindowsPrivacy {
    fn keep_dir_private(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn keep_file_private(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }
}

impl Directories for WindowsDirectories {
    type LauncherDirError = LauncherDirError;

    fn data_dirs(&self, entry: &BrowserEntry, _through: Identifier) -> Vec<PathBuf> {
        existing_dirs(entry.windows.data_dirs, |base| self.base(base))
    }

    fn launcher_dir(&self) -> Result<PathBuf, LauncherDirError> {
        self.roaming_app_data
            .as_ref()
            .map(|roaming| roaming.join(LAUNCHER_DIR))
            .ok_or(LauncherDirError::NoRoamingAppData)
    }
}

impl SystemLimits for WindowsStarter {
    fn length(&self, text: &OsStr) -> usize {
        text.encode_wide().count()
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
    use std::path::Path;

    use browser_launcher_core::installed::Identifier;
    use browser_launcher_core::limits::path_fits;
    use browser_launcher_core::locate::Directories;
    use browser_launcher_core::table::{BrowserEntry, Location, Windows, WindowsBase};
    use tempfile::TempDir;

    use super::{LauncherDirError, WindowsDirectories, WindowsStarter};
    use crate::fixture::{self, folders};

    const THROUGH_NAME: Identifier = Identifier::ExecutableName("quillmere.exe");

    const LOCAL: &str = "Local";
    const ROAMING: &str = "Roaming";
    const PROGRAM_FILES: &str = "Program Files";
    const PROGRAM_FILES_X86: &str = "Program Files (x86)";

    fn entry(data_dirs: &'static [Location<WindowsBase>]) -> BrowserEntry {
        let entry = fixture::entry();
        BrowserEntry {
            windows: Windows {
                data_dirs,
                ..entry.windows
            },
            ..entry
        }
    }

    fn every_folder_holding_quillmere() -> TempDir {
        folders(&[
            "Local/Quillmere",
            "Roaming/Quillmere",
            "Program Files/Quillmere",
            "Program Files (x86)/Quillmere",
        ])
    }

    fn reporting_every_folder(root: &Path) -> WindowsDirectories {
        WindowsDirectories {
            local_app_data: Some(root.join(LOCAL)),
            roaming_app_data: Some(root.join(ROAMING)),
            program_files: Some(root.join(PROGRAM_FILES)),
            program_files_x86: Some(root.join(PROGRAM_FILES_X86)),
        }
    }

    const IN_LOCAL: &[Location<WindowsBase>] = &[Location {
        base: WindowsBase::LocalAppData,
        relative: &["Quillmere"],
    }];

    const IN_ROAMING: &[Location<WindowsBase>] = &[Location {
        base: WindowsBase::RoamingAppData,
        relative: &["Quillmere"],
    }];

    const IN_PROGRAM_FILES: &[Location<WindowsBase>] = &[Location {
        base: WindowsBase::ProgramFiles,
        relative: &["Quillmere"],
    }];

    const IN_PROGRAM_FILES_X86: &[Location<WindowsBase>] = &[Location {
        base: WindowsBase::ProgramFilesX86,
        relative: &["Quillmere"],
    }];

    #[test]
    fn a_local_app_data_location_resolves_under_the_local_app_data_folder() {
        let root = every_folder_holding_quillmere();

        let found = reporting_every_folder(root.path()).data_dirs(&entry(IN_LOCAL), THROUGH_NAME);

        assert_eq!(found, vec![root.path().join("Local").join("Quillmere")]);
    }

    #[test]
    fn a_roaming_app_data_location_resolves_under_the_roaming_app_data_folder() {
        let root = every_folder_holding_quillmere();

        let found = reporting_every_folder(root.path()).data_dirs(&entry(IN_ROAMING), THROUGH_NAME);

        assert_eq!(found, vec![root.path().join("Roaming").join("Quillmere")]);
    }

    #[test]
    fn a_program_files_location_resolves_under_the_program_files_folder() {
        let root = every_folder_holding_quillmere();

        let found =
            reporting_every_folder(root.path()).data_dirs(&entry(IN_PROGRAM_FILES), THROUGH_NAME);

        assert_eq!(
            found,
            vec![root.path().join("Program Files").join("Quillmere")]
        );
    }

    #[test]
    fn a_program_files_x86_location_resolves_under_the_program_files_x86_folder() {
        let root = every_folder_holding_quillmere();

        let found = reporting_every_folder(root.path())
            .data_dirs(&entry(IN_PROGRAM_FILES_X86), THROUGH_NAME);

        assert_eq!(
            found,
            vec![root.path().join("Program Files (x86)").join("Quillmere")]
        );
    }

    #[test]
    fn an_unreported_folder_skips_its_locations_and_keeps_the_others() {
        let root = every_folder_holding_quillmere();
        let directories = WindowsDirectories {
            roaming_app_data: None,
            ..reporting_every_folder(root.path())
        };

        let found = directories.data_dirs(
            &entry(&[
                Location {
                    base: WindowsBase::RoamingAppData,
                    relative: &["Quillmere"],
                },
                Location {
                    base: WindowsBase::LocalAppData,
                    relative: &["Quillmere"],
                },
            ]),
            THROUGH_NAME,
        );

        assert_eq!(found, vec![root.path().join("Local").join("Quillmere")]);
    }

    #[test]
    fn the_launcher_dir_is_under_the_roaming_app_data_folder() {
        let root = tempfile::tempdir().unwrap();

        let launcher_dir = reporting_every_folder(root.path()).launcher_dir().unwrap();

        assert_eq!(
            launcher_dir,
            root.path().join("Roaming").join("browser-launcher")
        );
    }

    #[test]
    fn resolving_the_launcher_dir_creates_nothing() {
        let root = tempfile::tempdir().unwrap();

        reporting_every_folder(root.path()).launcher_dir().unwrap();

        assert!(!root.path().join("Roaming").exists());
    }

    #[test]
    fn the_launcher_dir_is_unresolved_when_no_roaming_app_data_folder_is_reported() {
        let root = tempfile::tempdir().unwrap();
        let directories = WindowsDirectories {
            roaming_app_data: None,
            ..reporting_every_folder(root.path())
        };

        assert!(matches!(
            directories.launcher_dir(),
            Err(LauncherDirError::NoRoamingAppData)
        ));
    }

    #[test]
    fn a_name_is_counted_in_utf16_units_so_letters_past_the_basic_plane_fill_it_at_half_the_count()
    {
        let fits = |letters| {
            path_fits(
                &WindowsStarter,
                &Path::new(r"C:\").join("\u{1D11E}".repeat(letters)),
            )
        };

        assert_eq!([fits(127).is_ok(), fits(128).is_ok()], [true, false]);
    }
}
