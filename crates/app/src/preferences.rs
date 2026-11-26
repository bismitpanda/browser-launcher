#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use browser_launcher_core::DirectoryError;
use browser_launcher_core::installed::DataDirError;
use browser_launcher_core::limits::PathError;
use browser_launcher_core::session::SessionError;
use browser_launcher_core::settings::SettingsError;
use browser_launcher_core::store::EditError;

use crate::notice::edit_line;
use crate::reading::{Cause, data_dir_cause};
use crate::text::{clipped, shown};

const GIVE_PROGRAM: &str = "Give the full path to the browser’s program.";
const GIVE_DATA_FOLDER: &str = "Give the folder the browser keeps its profiles in.";

#[must_use]
pub fn data_folder_line(launcher_dir: Option<&Path>) -> String {
    launcher_dir.map_or_else(
        || "The launcher cannot find a folder to keep its data in.".to_owned(),
        |dir| dir.display().to_string(),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToAdd {
    pub executable: PathBuf,
    pub data_dir: PathBuf,
    pub icon: Option<PathBuf>,
}

pub fn browser_to_add(program: &str, data_folder: &str, icon: &str) -> Result<ToAdd, &'static str> {
    if program.trim().is_empty() {
        return Err(GIVE_PROGRAM);
    }
    if data_folder.trim().is_empty() {
        return Err(GIVE_DATA_FOLDER);
    }
    Ok(ToAdd {
        executable: PathBuf::from(program),
        data_dir: PathBuf::from(data_folder),
        icon: (!icon.trim().is_empty()).then(|| PathBuf::from(icon)),
    })
}

const NAME_IN_A_REFUSAL: usize = 40;

#[must_use]
pub fn browser_refusal(error: &SessionError) -> String {
    if let SessionError::Path(refused) = error {
        return match refused {
            PathError::NameTooLong { name, .. } => format!(
                "“{}” is longer than a file or folder name can be on this system. Check the path.",
                clipped(&name.to_string_lossy(), NAME_IN_A_REFUSAL)
            ),
            PathError::PathTooLong { .. } => {
                "That path is longer than this system allows. Check the path.".to_owned()
            }
        };
    }
    if let SessionError::DataDirFound { name, .. } = error {
        return format!(
            "{} already uses that data folder, so its profiles are listed already.",
            shown(name)
        );
    }
    let SessionError::Edit(EditError::Settings(refused)) = error else {
        return edit_line(error);
    };
    match refused {
        SettingsError::NotAnExecutable { executable } if executable.is_absolute() => {
            format!("No program at {}.", executable.display())
        }
        SettingsError::NotAnExecutable { executable } => format!(
            "{} is not a full path to a program file. {GIVE_PROGRAM}",
            executable.display()
        ),
        SettingsError::DataDir(DataDirError::Directory(DirectoryError::Missing { path })) => {
            format!(
                "There is no folder at {}. Check the path of the data folder.",
                path.display()
            )
        }
        SettingsError::DataDir(DataDirError::Directory(DirectoryError::NotADirectory { path })) => {
            format!("{} is a file. {GIVE_DATA_FOLDER}", path.display())
        }
        SettingsError::DataDir(DataDirError::Directory(DirectoryError::Inaccessible {
            path,
            ..
        })) => format!(
            "The folder {} cannot be opened. Check that you may read it.",
            path.display()
        ),
        SettingsError::DataDir(error @ (DataDirError::Chromium(_) | DataDirError::Firefox(_))) => {
            list_refusal(data_dir_cause(error))
        }
        SettingsError::DataDir(DataDirError::NotABrowserFolder { data_dir }) => format!(
            "{} holds no browser profiles. {GIVE_DATA_FOLDER}",
            data_dir.display()
        ),
        SettingsError::DataDirTaken { name, .. } => format!(
            "That data folder is already added for {}. Each browser added by hand needs a data \
             folder of its own.",
            shown(name)
        ),
        SettingsError::NotAnImage { path } => format!(
            "“{}” is not an image. Choose a PNG, SVG or ICO file, or leave the icon empty.",
            path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned()
            )
        ),
        _ => edit_line(error),
    }
}

fn list_refusal(cause: Cause) -> String {
    let again = "then try again.";
    match cause {
        Cause::Missing => format!("That data folder cannot be found. {GIVE_DATA_FOLDER}"),
        Cause::File => format!("That data folder is a file. {GIVE_DATA_FOLDER}"),
        Cause::Denied => format!(
            "The launcher is not allowed to read that folder. Give your account read access to \
             it, {again}"
        ),
        Cause::Unopenable => format!(
            "That folder could not be opened. If it is on a drive that is slow or not connected, \
             check the drive, {again}"
        ),
        Cause::NoList => format!("That folder holds no browser profiles. {GIVE_DATA_FOLDER}"),
        Cause::ListDenied => format!(
            "The launcher is not allowed to read the list of profiles in that folder. Give your \
             account read access to the folder and what it holds, {again}"
        ),
        Cause::ListUnreadable => format!(
            "The list of profiles in that folder could not be read from the disk. Check the \
             drive, {again}"
        ),
        Cause::Damaged => format!(
            "The list of profiles in that folder is damaged. Open the browser once so it \
             rebuilds the list, {again}"
        ),
    }
}
