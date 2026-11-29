use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::chromium::local_state::{LocalState, LocalStateError, parse_local_state};
use crate::directory::{DirectoryError, ReadFailure, check_directory, file_read_failure};

pub const LOCAL_STATE_FILE: &str = "Local State";

#[derive(Debug, thiserror::Error)]
pub enum UserDataError {
    #[error(transparent)]
    Directory(#[from] DirectoryError),
    #[error("The folder {} holds no browser profile file", path.display())]
    NotChromiumDirectory { path: PathBuf },
    #[error("The browser’s profile file at {} cannot be read", path.display())]
    Unreadable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("The browser’s profile file at {} was refused", path.display())]
    Refused {
        path: PathBuf,
        #[source]
        source: LocalStateError,
    },
}

pub fn read_user_data_dir(user_data_dir: &Path) -> Result<LocalState, UserDataError> {
    check_directory(user_data_dir)?;

    let path = user_data_dir.join(LOCAL_STATE_FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Err(match file_read_failure(user_data_dir, &path, error) {
                ReadFailure::Directory(directory) => directory.into(),
                ReadFailure::File(error) if error.kind() == io::ErrorKind::NotFound => {
                    UserDataError::NotChromiumDirectory {
                        path: user_data_dir.to_path_buf(),
                    }
                }
                ReadFailure::File(source) => UserDataError::Unreadable { path, source },
            });
        }
    };
    parse_local_state(&bytes).map_err(|source| UserDataError::Refused { path, source })
}
