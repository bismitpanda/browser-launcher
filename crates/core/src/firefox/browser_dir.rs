use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::directory::{DirectoryError, ReadFailure, check_directory, file_read_failure};
use crate::firefox::profile::{FirefoxProfile, FirefoxProfiles};
use crate::firefox::profile_groups::read_profile_groups;
use crate::firefox::profiles_ini::{ProfilesIniError, parse_profiles_ini};

const PROFILES_INI_FILE: &str = "profiles.ini";

#[derive(Debug, thiserror::Error)]
pub enum BrowserDirError {
    #[error(transparent)]
    Directory(#[from] DirectoryError),
    #[error("The folder {} holds no browser profile file", path.display())]
    NotFirefoxDirectory { path: PathBuf },
    #[error("The browser's profile file at {} cannot be read", path.display())]
    Unreadable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("The browser's profile file at {} was refused", path.display())]
    Refused {
        path: PathBuf,
        #[source]
        source: ProfilesIniError,
    },
}

pub fn read_browser_dir(browser_dir: &Path) -> Result<FirefoxProfiles, BrowserDirError> {
    let listed = read_listed_profiles(browser_dir)?;
    Ok(read_profile_groups(browser_dir, listed))
}

pub fn read_listed_profiles(browser_dir: &Path) -> Result<Vec<FirefoxProfile>, BrowserDirError> {
    check_directory(browser_dir)?;

    let path = browser_dir.join(PROFILES_INI_FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Err(match file_read_failure(browser_dir, &path, error) {
                ReadFailure::Directory(directory) => directory.into(),
                ReadFailure::File(error) if error.kind() == io::ErrorKind::NotFound => {
                    BrowserDirError::NotFirefoxDirectory {
                        path: browser_dir.to_path_buf(),
                    }
                }
                ReadFailure::File(source) => BrowserDirError::Unreadable { path, source },
            });
        }
    };
    parse_profiles_ini(&bytes, browser_dir)
        .map_err(|source| BrowserDirError::Refused { path, source })
}
