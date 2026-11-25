use std::path::{Path, PathBuf};

use crate::directory::folder_identity;
use crate::icon::read_image;
use crate::installed::{DataDirError, data_dir_family, is_an_absolute_file};
use crate::order::Order;
use crate::settings::model::{
    AddedBrowser, BrowserId, Geometry, Position, RemovedBrowser, Settings, Size, Theme, WorkMark,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsEdit {
    ChooseTheme(Theme),
    SetCloseAfterLaunch(bool),
    ChooseWorkMark(WorkMark),
    RecordGeometry {
        position: Position,
        width: i32,
        height: i32,
    },
    AddBrowser {
        executable: PathBuf,
        data_dir: PathBuf,
        icon: Option<PathBuf>,
    },
    SetBrowserIcon {
        browser: BrowserId,
        icon: Option<PathBuf>,
    },
    RemoveBrowser(BrowserId),
    RestoreBrowser(RemovedBrowser),
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("A window {width} wide and {height} high has no area, so its size is not kept")]
    InvalidSize { width: i32, height: i32 },
    #[error("{} is not a full path to a file that exists", executable.display())]
    NotAnExecutable { executable: PathBuf },
    #[error(transparent)]
    DataDir(#[from] DataDirError),
    #[error("The data folder {} is already added for {name}", data_dir.display())]
    DataDirTaken { name: String, data_dir: PathBuf },
    #[error("{} is not an image the launcher can show", path.display())]
    NotAnImage { path: PathBuf },
    #[error("There is no added browser with the id {}", browser.0)]
    NoSuchBrowser { browser: BrowserId },
}

impl SettingsEdit {
    #[must_use]
    pub fn paths(&self) -> Vec<&Path> {
        match self {
            Self::AddBrowser {
                executable,
                data_dir,
                icon,
            } => [
                Some(executable.as_path()),
                Some(data_dir.as_path()),
                icon.as_deref(),
            ]
            .into_iter()
            .flatten()
            .collect(),
            Self::SetBrowserIcon { icon, .. } => icon.as_deref().into_iter().collect(),
            Self::ChooseTheme(_)
            | Self::SetCloseAfterLaunch(_)
            | Self::ChooseWorkMark(_)
            | Self::RecordGeometry { .. }
            | Self::RemoveBrowser(_)
            | Self::RestoreBrowser(_) => Vec::new(),
        }
    }
}

impl Settings {
    pub fn apply(&self, edit: &SettingsEdit) -> Result<Self, SettingsError> {
        let mut settings = self.clone();
        match edit {
            SettingsEdit::ChooseTheme(theme) => settings.theme = *theme,
            SettingsEdit::SetCloseAfterLaunch(close) => settings.close_after_launch = *close,
            SettingsEdit::ChooseWorkMark(mark) => settings.work_mark = *mark,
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
                icon,
            } => settings
                .added
                .push(self.added_browser(executable, data_dir, icon.as_deref())?),
            SettingsEdit::SetBrowserIcon { browser, icon } => {
                let place = self.place(*browser)?;
                if let Some(icon) = icon {
                    image_at(icon)?;
                }
                settings.added[place].icon.clone_from(icon);
            }
            SettingsEdit::RemoveBrowser(browser) => {
                settings = self.removing(*browser, &Order::default())?.0;
            }
            SettingsEdit::RestoreBrowser(removed) => settings.restore(removed)?,
        }
        Ok(settings)
    }

    pub fn removing(
        &self,
        browser: BrowserId,
        remembered: &Order<PathBuf>,
    ) -> Result<(Self, RemovedBrowser), SettingsError> {
        let at = self.place(browser)?;
        let place = remembered.merged(&self.data_dirs());
        let mut settings = self.clone();
        let removed = settings.added.remove(at);
        Ok((
            settings,
            RemovedBrowser {
                browser: removed,
                place,
            },
        ))
    }

    fn restore(&mut self, removed: &RemovedBrowser) -> Result<(), SettingsError> {
        let mut browser = removed.browser.clone();
        self.data_dir_free(&browser.data_dir)?;
        if self.added.iter().any(|added| added.id == browser.id) {
            browser.id = self.next_id();
        }
        let at = removed
            .place
            .index_in(&removed.browser.data_dir, &self.data_dirs());
        self.added.insert(at, browser);
        Ok(())
    }

    fn place(&self, browser: BrowserId) -> Result<usize, SettingsError> {
        self.added
            .iter()
            .position(|added| added.id == browser)
            .ok_or(SettingsError::NoSuchBrowser { browser })
    }

    fn data_dirs(&self) -> Vec<PathBuf> {
        self.added
            .iter()
            .map(|added| added.data_dir.clone())
            .collect()
    }

    fn next_id(&self) -> BrowserId {
        let highest = self.added.iter().map(|added| added.id.0).max();
        BrowserId(highest.unwrap_or(0) + 1)
    }

    fn data_dir_free(&self, data_dir: &Path) -> Result<(), SettingsError> {
        let folder = folder_identity(data_dir);
        self.added
            .iter()
            .find(|added| folder_identity(&added.data_dir) == folder)
            .map_or(Ok(()), |holder| {
                Err(SettingsError::DataDirTaken {
                    name: holder.name.clone(),
                    data_dir: data_dir.to_path_buf(),
                })
            })
    }

    fn added_browser(
        &self,
        executable: &Path,
        data_dir: &Path,
        icon: Option<&Path>,
    ) -> Result<AddedBrowser, SettingsError> {
        let name = executable
            .file_stem()
            .filter(|_| is_an_absolute_file(executable))
            .ok_or_else(|| SettingsError::NotAnExecutable {
                executable: executable.to_path_buf(),
            })?;
        data_dir_family(data_dir)?;
        self.data_dir_free(data_dir)?;
        if let Some(icon) = icon {
            image_at(icon)?;
        }
        Ok(AddedBrowser {
            id: self.next_id(),
            name: name.to_string_lossy().into_owned(),
            executable: executable.to_path_buf(),
            data_dir: data_dir.to_path_buf(),
            icon: icon.map(Path::to_path_buf),
        })
    }
}

fn image_at(path: &Path) -> Result<(), SettingsError> {
    if path.is_absolute() && read_image(path).is_some() {
        Ok(())
    } else {
        Err(SettingsError::NotAnImage {
            path: path.to_path_buf(),
        })
    }
}
