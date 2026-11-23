use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::chromium::local_state::{LocalState, LocalStateError, parse_local_state};

const LOCAL_STATE_FILE: &str = "Local State";

#[derive(Debug, thiserror::Error)]
pub enum UserDataError {
    #[error("There is no folder at {}", path.display())]
    DirectoryMissing { path: PathBuf },
    #[error("{} is a file, not a folder", path.display())]
    NotADirectory { path: PathBuf },
    #[error("The folder {} cannot be opened", path.display())]
    DirectoryInaccessible {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("The folder {} holds no browser profile file", path.display())]
    NotChromiumDirectory { path: PathBuf },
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
        source: LocalStateError,
    },
}

pub fn read_user_data_dir(user_data_dir: &Path) -> Result<LocalState, UserDataError> {
    match fs::metadata(user_data_dir) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => {
            return Err(UserDataError::NotADirectory {
                path: user_data_dir.to_path_buf(),
            });
        }
        Err(error) => return Err(directory_check_error(user_data_dir, error)),
    }

    let path = user_data_dir.join(LOCAL_STATE_FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(UserDataError::NotChromiumDirectory {
                path: user_data_dir.to_path_buf(),
            });
        }
        Err(source) => return Err(UserDataError::Unreadable { path, source }),
    };
    parse_local_state(&bytes).map_err(|source| UserDataError::Refused { path, source })
}

fn directory_check_error(user_data_dir: &Path, error: io::Error) -> UserDataError {
    let path = user_data_dir.to_path_buf();
    match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => {
            UserDataError::DirectoryMissing { path }
        }
        _ => UserDataError::DirectoryInaccessible {
            path,
            source: error,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::Path;

    use super::{UserDataError, directory_check_error};

    #[test]
    fn a_directory_check_denied_access_reports_the_folder_as_inaccessible() {
        let folder = Path::new("Quillmere Browser");

        let error = directory_check_error(folder, io::Error::from(io::ErrorKind::PermissionDenied));

        assert!(
            matches!(
                &error,
                UserDataError::DirectoryInaccessible { path, source }
                    if path == folder && source.kind() == io::ErrorKind::PermissionDenied
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_directory_check_through_a_file_reports_the_folder_as_missing() {
        let folder = Path::new("Quillmere Browser");

        let error = directory_check_error(folder, io::Error::from(io::ErrorKind::NotADirectory));

        assert!(
            matches!(&error, UserDataError::DirectoryMissing { path } if path == folder),
            "{error:?}"
        );
    }
}
