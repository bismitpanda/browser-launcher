#[cfg(test)]
mod tests;

use std::ops::Range;
use std::path::{Path, PathBuf};

use browser_launcher_core::DirectoryError;
use browser_launcher_core::installed::DataDirError;
use browser_launcher_core::limits::PathError;
use browser_launcher_core::session::SessionError;
use browser_launcher_core::settings::SettingsError;
use browser_launcher_core::store::{EditError, StoreError};
use gpui_kit::Pixels;

use crate::address::fitted_path;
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub line: String,
    pub path: Option<Range<usize>>,
}

impl From<String> for Refusal {
    fn from(line: String) -> Self {
        Self { line, path: None }
    }
}

impl From<&str> for Refusal {
    fn from(line: &str) -> Self {
        line.to_owned().into()
    }
}

fn naming(before: &str, path: &Path, after: &str) -> Refusal {
    let path = shown(&path.display().to_string());
    let start = before.len();
    Refusal {
        line: format!("{before}{path}{after}"),
        path: Some(start..start + path.len()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalLines {
    pub above: Option<String>,
    pub before: String,
    pub path: String,
    pub after: String,
    pub below: Option<String>,
    pub cut: bool,
}

#[must_use]
pub fn refusal_lines(
    refusal: &Refusal,
    separator: impl Fn(char) -> bool,
    room: Pixels,
    measure: impl Fn(&str) -> Pixels,
) -> Option<RefusalLines> {
    let range = refusal.path.clone()?;
    let line = &refusal.line;
    let (start, path, end) = (
        &line[..range.start],
        &line[range.clone()],
        &line[range.end..],
    );
    let ((above, before), (after, below)) = if measure(line) <= room {
        ((None, start.to_owned()), (end.to_owned(), None))
    } else {
        (
            start.rfind(". ").map_or_else(
                || (None, start.to_owned()),
                |at| (Some(start[..=at].to_owned()), start[at + 2..].to_owned()),
            ),
            end.split_once(". ").map_or_else(
                || (end.to_owned(), None),
                |(after, below)| (format!("{after}."), Some(below.to_owned())),
            ),
        )
    };
    let shown = fitted_path(
        path,
        separator,
        room - measure(&before) - measure(&after),
        &measure,
    );
    Some(RefusalLines {
        above,
        before,
        cut: shown != path,
        path: shown,
        after,
        below,
    })
}

#[must_use]
pub fn edit_refusal(error: &SessionError) -> Refusal {
    let line = shown(&edit_line(error));
    let path = named_path(error).and_then(|path| {
        let path = shown(&path.display().to_string());
        line.find(&path).map(|at| at..at + path.len())
    });
    Refusal { line, path }
}

fn named_path(error: &SessionError) -> Option<&Path> {
    match error {
        SessionError::Edit(edit) => edit_path(edit),
        SessionError::NoSuchProfile { profile } => Some(&profile.data_dir),
        SessionError::DataDirFound { data_dir, .. } => Some(data_dir),
        SessionError::Path(
            PathError::NameTooLong { path, .. } | PathError::PathTooLong { path },
        ) => Some(path),
        SessionError::Start(_) => None,
    }
}

fn edit_path(error: &EditError) -> Option<&Path> {
    match error {
        EditError::Unavailable(store) => store_path(store),
        EditError::Write { path, .. }
        | EditError::PathNotUnicode { path }
        | EditError::Settings(
            SettingsError::NotAnExecutable { executable: path }
            | SettingsError::DataDirTaken { data_dir: path, .. }
            | SettingsError::NotAnImage { path },
        ) => Some(path),
        EditError::ProfileNotUnicode { profile } => Some(&profile.data_dir),
        EditError::Settings(_) | EditError::Layout(_) | EditError::BeforeEpoch { .. } => None,
    }
}

fn store_path(error: &StoreError) -> Option<&Path> {
    match error {
        StoreError::LauncherDirUncreatable { path, .. }
        | StoreError::Uncheckable { path, .. }
        | StoreError::NotADatabase { path }
        | StoreError::NewerVersion { path, .. }
        | StoreError::NoMigration { path, .. }
        | StoreError::MigrationFailed { path, .. }
        | StoreError::UnknownVersion { path, .. }
        | StoreError::InUse { path }
        | StoreError::FileSystem { path, .. }
        | StoreError::Unreadable { path, .. }
        | StoreError::UnknownFolderIcon { path, .. }
        | StoreError::TimeOutOfRange { path, .. }
        | StoreError::UnknownTheme { path, .. }
        | StoreError::UnknownWorkMark { path, .. }
        | StoreError::UnknownSpacing { path, .. }
        | StoreError::UnknownSortBy { path, .. } => Some(path.as_path()),
        StoreError::LauncherDirUnresolved { .. } | StoreError::LauncherVersion { .. } => None,
    }
}

const NAME_IN_A_REFUSAL: usize = 40;

#[must_use]
pub fn browser_refusal(error: &SessionError) -> Refusal {
    if let SessionError::Path(refused) = error {
        return match refused {
            PathError::NameTooLong { name, .. } => format!(
                "“{}” is longer than a file or folder name can be on this system. Check the path.",
                clipped(&name.to_string_lossy(), NAME_IN_A_REFUSAL)
            )
            .into(),
            PathError::PathTooLong { .. } => {
                "That path is longer than this system allows. Check the path.".into()
            }
        };
    }
    if let SessionError::DataDirFound { name, .. } = error {
        return format!(
            "{} already uses that data folder, so its profiles are listed already.",
            shown(name)
        )
        .into();
    }
    let SessionError::Edit(EditError::Settings(refused)) = error else {
        return edit_refusal(error);
    };
    match refused {
        SettingsError::NotAnExecutable { executable } if executable.is_absolute() => {
            naming("No program at ", executable, ".")
        }
        SettingsError::NotAnExecutable { executable } => naming(
            "",
            executable,
            &format!(" is not a full path to a program file. {GIVE_PROGRAM}"),
        ),
        SettingsError::DataDir(DataDirError::Directory(DirectoryError::Missing { path })) => {
            naming(
                "There is no folder at ",
                path,
                ". Check the path of the data folder.",
            )
        }
        SettingsError::DataDir(DataDirError::Directory(DirectoryError::NotADirectory { path })) => {
            naming("", path, &format!(" is a file. {GIVE_DATA_FOLDER}"))
        }
        SettingsError::DataDir(DataDirError::Directory(DirectoryError::Inaccessible {
            path,
            ..
        })) => naming(
            "The folder ",
            path,
            " cannot be opened. Check that you may read it.",
        ),
        SettingsError::DataDir(error @ (DataDirError::Chromium(_) | DataDirError::Firefox(_))) => {
            list_refusal(data_dir_cause(error)).into()
        }
        SettingsError::DataDir(DataDirError::NotABrowserFolder { data_dir }) => naming(
            "",
            data_dir,
            &format!(" holds no browser profiles. {GIVE_DATA_FOLDER}"),
        ),
        SettingsError::DataDirTaken { name, .. } => format!(
            "That data folder is already added for {}. Each browser added by hand needs a data \
             folder of its own.",
            shown(name)
        )
        .into(),
        SettingsError::NotAnImage { path } => format!(
            "“{}” is not an image. Choose a PNG, SVG or ICO file, or leave the icon empty.",
            path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned()
            )
        )
        .into(),
        _ => edit_refusal(error),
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
