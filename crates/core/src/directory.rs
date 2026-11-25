use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Debug, thiserror::Error)]
pub enum DirectoryError {
    #[error("There is no folder at {}", path.display())]
    Missing { path: PathBuf },
    #[error("{} is a file, not a folder", path.display())]
    NotADirectory { path: PathBuf },
    #[error("The folder {} cannot be opened", path.display())]
    Inaccessible {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

pub fn check_directory(directory: &Path) -> Result<(), DirectoryError> {
    match fs::metadata(directory) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(DirectoryError::NotADirectory {
            path: directory.to_path_buf(),
        }),
        Err(error) => Err(metadata_error(directory, error)),
    }
}

#[must_use]
pub fn folder_identity(folder: &Path) -> PathBuf {
    fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf())
}

#[derive(Debug)]
pub enum ReadFailure {
    Directory(DirectoryError),
    File(io::Error),
}

pub fn file_read_failure(directory: &Path, file: &Path, read_error: io::Error) -> ReadFailure {
    attribute_read_failure(directory, read_error, || fs::metadata(file).map(drop))
}

fn attribute_read_failure(
    directory: &Path,
    read_error: io::Error,
    file_metadata: impl FnOnce() -> io::Result<()>,
) -> ReadFailure {
    if read_error.kind() != io::ErrorKind::PermissionDenied {
        return ReadFailure::File(read_error);
    }
    match file_metadata() {
        Err(source) if source.kind() == io::ErrorKind::PermissionDenied => {
            ReadFailure::Directory(DirectoryError::Inaccessible {
                path: directory.to_path_buf(),
                source,
            })
        }
        _ => ReadFailure::File(read_error),
    }
}

fn metadata_error(directory: &Path, error: io::Error) -> DirectoryError {
    let path = directory.to_path_buf();
    match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => DirectoryError::Missing { path },
        _ => DirectoryError::Inaccessible {
            path,
            source: error,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::Path;

    use super::{DirectoryError, ReadFailure, attribute_read_failure, metadata_error};

    fn denied() -> io::Error {
        io::Error::from(io::ErrorKind::PermissionDenied)
    }

    #[test]
    fn a_denied_read_of_a_file_that_cannot_be_examined_reports_the_folder_as_inaccessible() {
        let folder = Path::new("Quillmere Browser");

        let failure = attribute_read_failure(folder, denied(), || Err(denied()));

        assert!(
            matches!(
                &failure,
                ReadFailure::Directory(DirectoryError::Inaccessible { path, source })
                    if path == folder && source.kind() == io::ErrorKind::PermissionDenied
            ),
            "{failure:?}"
        );
    }

    #[test]
    fn a_denied_read_of_a_file_that_can_be_examined_is_the_file_failing() {
        let failure = attribute_read_failure(Path::new("Quillmere Browser"), denied(), || Ok(()));

        assert!(
            matches!(&failure, ReadFailure::File(error) if error.kind() == io::ErrorKind::PermissionDenied),
            "{failure:?}"
        );
    }

    #[test]
    fn a_denied_read_of_a_file_whose_examination_fails_otherwise_is_the_file_failing() {
        let failure = attribute_read_failure(Path::new("Quillmere Browser"), denied(), || {
            Err(io::Error::from(io::ErrorKind::NotFound))
        });

        assert!(
            matches!(&failure, ReadFailure::File(error) if error.kind() == io::ErrorKind::PermissionDenied),
            "{failure:?}"
        );
    }

    #[test]
    fn a_read_failing_other_than_by_denial_is_the_file_failing_without_examining_it() {
        for kind in [io::ErrorKind::NotFound, io::ErrorKind::IsADirectory] {
            let failure = attribute_read_failure(
                Path::new("Quillmere Browser"),
                io::Error::from(kind),
                || Err(denied()),
            );

            assert!(
                matches!(&failure, ReadFailure::File(error) if error.kind() == kind),
                "{failure:?}"
            );
        }
    }

    #[test]
    fn a_directory_check_denied_access_reports_the_folder_as_inaccessible() {
        let folder = Path::new("Quillmere Browser");

        let error = metadata_error(folder, io::Error::from(io::ErrorKind::PermissionDenied));

        assert!(
            matches!(
                &error,
                DirectoryError::Inaccessible { path, source }
                    if path == folder && source.kind() == io::ErrorKind::PermissionDenied
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_directory_check_through_a_file_reports_the_folder_as_missing() {
        let folder = Path::new("Quillmere Browser");

        let error = metadata_error(folder, io::Error::from(io::ErrorKind::NotADirectory));

        assert!(
            matches!(&error, DirectoryError::Missing { path } if path == folder),
            "{error:?}"
        );
    }
}
