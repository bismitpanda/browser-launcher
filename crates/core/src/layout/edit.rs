use std::collections::BTreeSet;

use crate::catalog::{Order, ProfileId};
use crate::layout::model::{Folder, FolderId, Layout};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    Pin(ProfileId),
    Unpin(ProfileId),
    File {
        profile: ProfileId,
        folder: FolderId,
    },
    Unfile(ProfileId),
    CreateFolder(String),
    RenameFolder {
        folder: FolderId,
        name: String,
    },
    DeleteFolder(FolderId),
    ChooseOrder(Order),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError {
    #[error(
        "No profile {} of the browser data in {} is in the catalog",
        profile.selector.display(),
        profile.data_dir.display()
    )]
    NoSuchProfile { profile: ProfileId },
    #[error("There is no folder with the id {}", folder.0)]
    NoSuchFolder { folder: FolderId },
    #[error("A folder name cannot be blank")]
    BlankName,
    #[error("Another folder is already named {name}")]
    NameTaken { name: String },
}

impl Edit {
    #[must_use]
    pub const fn profile(&self) -> Option<&ProfileId> {
        match self {
            Self::Pin(profile)
            | Self::Unpin(profile)
            | Self::File { profile, .. }
            | Self::Unfile(profile) => Some(profile),
            Self::CreateFolder(_)
            | Self::RenameFolder { .. }
            | Self::DeleteFolder(_)
            | Self::ChooseOrder(_) => None,
        }
    }
}

impl Layout {
    pub fn apply(&self, edit: &Edit, catalog: &BTreeSet<ProfileId>) -> Result<Self, LayoutError> {
        if let Some(profile) = edit.profile()
            && !catalog.contains(profile)
        {
            return Err(LayoutError::NoSuchProfile {
                profile: profile.clone(),
            });
        }
        let mut layout = self.clone();
        match edit {
            Edit::Pin(profile) => {
                if !layout.is_pinned(profile) {
                    layout.pinned.push(profile.clone());
                }
            }
            Edit::Unpin(profile) => layout.pinned.retain(|pinned| pinned != profile),
            Edit::File { profile, folder } => {
                layout.position(*folder)?;
                layout.filed.insert(profile.clone(), *folder);
            }
            Edit::Unfile(profile) => {
                layout.filed.remove(profile);
            }
            Edit::CreateFolder(name) => {
                let name = layout.valid_name(name, None)?;
                let id = FolderId(
                    layout
                        .folders
                        .iter()
                        .map(|folder| folder.id.0)
                        .max()
                        .unwrap_or(0)
                        + 1,
                );
                layout.folders.push(Folder { id, name });
            }
            Edit::RenameFolder { folder, name } => {
                let position = layout.position(*folder)?;
                layout.folders[position].name = layout.valid_name(name, Some(*folder))?;
            }
            Edit::DeleteFolder(folder) => {
                layout.folders.remove(layout.position(*folder)?);
                layout.filed.retain(|_, filed_in| filed_in != folder);
            }
            Edit::ChooseOrder(order) => layout.order = *order,
        }
        Ok(layout)
    }

    fn position(&self, folder: FolderId) -> Result<usize, LayoutError> {
        self.folders
            .iter()
            .position(|each| each.id == folder)
            .ok_or(LayoutError::NoSuchFolder { folder })
    }

    fn valid_name(&self, name: &str, renaming: Option<FolderId>) -> Result<String, LayoutError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(LayoutError::BlankName);
        }
        let folded = name.to_lowercase();
        if self
            .folders
            .iter()
            .any(|folder| Some(folder.id) != renaming && folder.name.to_lowercase() == folded)
        {
            return Err(LayoutError::NameTaken {
                name: name.to_owned(),
            });
        }
        Ok(name.to_owned())
    }
}
