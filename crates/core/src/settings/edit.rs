use std::path::{Path, PathBuf};

use crate::installed::{DataDirError, data_dir_family, is_an_absolute_file};
use crate::settings::model::{AddedBrowser, BrowserId, Geometry, Position, Settings, Size, Theme};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsEdit {
    ChooseTheme(Theme),
    SetCloseAfterLaunch(bool),
    RecordGeometry {
        position: Position,
        width: i32,
        height: i32,
    },
    AddBrowser {
        executable: PathBuf,
        data_dir: PathBuf,
    },
    RemoveBrowser(BrowserId),
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("A window {width} wide and {height} high has no area, so its size is not kept")]
    InvalidSize { width: i32, height: i32 },
    #[error("{} is not a full path to a file that exists", executable.display())]
    NotAnExecutable { executable: PathBuf },
    #[error(transparent)]
    DataDir(#[from] DataDirError),
    #[error(
        "The browser started by {} with its data in {} is already added",
        executable.display(),
        data_dir.display()
    )]
    AlreadyAdded {
        executable: PathBuf,
        data_dir: PathBuf,
    },
    #[error("There is no added browser with the id {}", browser.0)]
    NoSuchBrowser { browser: BrowserId },
}

impl Settings {
    pub fn apply(&self, edit: &SettingsEdit) -> Result<Self, SettingsError> {
        let mut settings = self.clone();
        match edit {
            SettingsEdit::ChooseTheme(theme) => settings.theme = *theme,
            SettingsEdit::SetCloseAfterLaunch(close) => settings.close_after_launch = *close,
            SettingsEdit::RecordGeometry {
                position,
                width,
                height,
            } => {
                let size = Size::new(*width, *height).ok_or(SettingsError::InvalidSize {
                    width: *width,
                    height: *height,
                })?;
                settings.geometry = Some(Geometry {
                    position: *position,
                    size,
                });
            }
            SettingsEdit::AddBrowser {
                executable,
                data_dir,
            } => settings
                .added
                .push(self.added_browser(executable, data_dir)?),
            SettingsEdit::RemoveBrowser(browser) => {
                let position = settings
                    .added
                    .iter()
                    .position(|added| added.id == *browser)
                    .ok_or(SettingsError::NoSuchBrowser { browser: *browser })?;
                settings.added.remove(position);
            }
        }
        Ok(settings)
    }

    fn added_browser(
        &self,
        executable: &Path,
        data_dir: &Path,
    ) -> Result<AddedBrowser, SettingsError> {
        let name = executable
            .file_stem()
            .filter(|_| is_an_absolute_file(executable))
            .ok_or_else(|| SettingsError::NotAnExecutable {
                executable: executable.to_path_buf(),
            })?;
        data_dir_family(data_dir)?;
        if self
            .added
            .iter()
            .any(|added| added.executable == executable && added.data_dir == data_dir)
        {
            return Err(SettingsError::AlreadyAdded {
                executable: executable.to_path_buf(),
                data_dir: data_dir.to_path_buf(),
            });
        }
        let highest = self.added.iter().map(|added| added.id.0).max();
        Ok(AddedBrowser {
            id: BrowserId(highest.unwrap_or(0) + 1),
            name: name.to_string_lossy().into_owned(),
            executable: executable.to_path_buf(),
            data_dir: data_dir.to_path_buf(),
        })
    }
}
