use std::collections::BTreeSet;
use std::time::SystemTime;

use crate::catalog::ProfileId;
use crate::launch::Host;
use crate::layout::folder_icon::FolderIcon;
use crate::layout::model::{Folder, FolderId, HOSTS_REMEMBERED, Layout, Site, Use};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    Pin(ProfileId),
    Unpin(ProfileId),
    File {
        profile: ProfileId,
        folder: FolderId,
    },
    Unfile(ProfileId),
    CreateFolder {
        name: String,
        icon: FolderIcon,
    },
    RenameFolder {
        folder: FolderId,
        name: String,
    },
    SetFolderIcon {
        folder: FolderId,
        icon: FolderIcon,
    },
    DeleteFolder(FolderId),
    RestoreFolder(DeletedFolder),
    SetRule(Site),
    RemoveRule(Host),
    RecordLaunch {
        profile: ProfileId,
        at: SystemTime,
        host: Option<Host>,
        always: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedFolder {
    name: String,
    icon: FolderIcon,
    place: usize,
    profiles: Vec<ProfileId>,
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
    #[error("Another folder is now named {name}, so the deleted one cannot come back")]
    NameReturned { name: String },
}

impl Edit {
    #[must_use]
    pub const fn profile(&self) -> Option<&ProfileId> {
        match self {
            Self::Pin(profile)
            | Self::Unpin(profile)
            | Self::File { profile, .. }
            | Self::Unfile(profile)
            | Self::SetRule(Site { profile, .. })
            | Self::RecordLaunch { profile, .. } => Some(profile),
            Self::CreateFolder { .. }
            | Self::RenameFolder { .. }
            | Self::SetFolderIcon { .. }
            | Self::DeleteFolder(_)
            | Self::RestoreFolder(_)
            | Self::RemoveRule(_) => None,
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
            Edit::CreateFolder { name, icon } => {
                let name = layout.valid_name(name, None)?;
                let id = layout.next_folder_id();
                layout.folders.push(Folder {
                    id,
                    name,
                    icon: *icon,
                });
            }
            Edit::RenameFolder { folder, name } => {
                let position = layout.position(*folder)?;
                layout.folders[position].name = layout.valid_name(name, Some(*folder))?;
            }
            Edit::SetFolderIcon { folder, icon } => {
                let position = layout.position(*folder)?;
                layout.folders[position].icon = *icon;
            }
            Edit::DeleteFolder(folder) => layout = self.deleting(*folder)?.0,
            Edit::RestoreFolder(deleted) => layout.restore(deleted, catalog)?,
            Edit::SetRule(rule) => layout.set_rule(rule),
            Edit::RemoveRule(host) => layout.rules.retain(|rule| rule.host != *host),
            Edit::RecordLaunch {
                profile,
                at,
                host,
                always,
            } => {
                let count = layout.uses.get(profile).map_or(0, |used| used.count);
                layout.uses.insert(
                    profile.clone(),
                    Use {
                        last: *at,
                        count: count.saturating_add(1),
                    },
                );
                if let Some(host) = host {
                    let site = Site {
                        host: host.clone(),
                        profile: profile.clone(),
                    };
                    layout.last_opened.retain(|opened| opened.host != *host);
                    layout.last_opened.insert(0, site.clone());
                    layout.last_opened.truncate(HOSTS_REMEMBERED);
                    if *always {
                        layout.set_rule(&site);
                    }
                }
            }
        }
        Ok(layout)
    }

    pub fn deleting(&self, folder: FolderId) -> Result<(Self, DeletedFolder), LayoutError> {
        let place = self.position(folder)?;
        let mut layout = self.clone();
        let removed = layout.folders.remove(place);
        layout.filed.retain(|_, filed_in| *filed_in != folder);
        let profiles = self
            .filed
            .iter()
            .filter(|(_, filed_in)| **filed_in == folder)
            .map(|(profile, _)| profile.clone())
            .collect();
        Ok((
            layout,
            DeletedFolder {
                name: removed.name,
                icon: removed.icon,
                place,
                profiles,
            },
        ))
    }

    fn restore(
        &mut self,
        deleted: &DeletedFolder,
        catalog: &BTreeSet<ProfileId>,
    ) -> Result<(), LayoutError> {
        let folded = deleted.name.to_lowercase();
        if self
            .folders
            .iter()
            .any(|folder| folder.name.to_lowercase() == folded)
        {
            return Err(LayoutError::NameReturned {
                name: deleted.name.clone(),
            });
        }
        let id = self.next_folder_id();
        self.folders.insert(
            deleted.place.min(self.folders.len()),
            Folder {
                id,
                name: deleted.name.clone(),
                icon: deleted.icon,
            },
        );
        for profile in deleted
            .profiles
            .iter()
            .filter(|profile| catalog.contains(*profile))
        {
            self.filed.insert(profile.clone(), id);
        }
        Ok(())
    }

    fn set_rule(&mut self, rule: &Site) {
        if !self.rules.contains(rule) {
            self.rules.retain(|kept| kept.host != rule.host);
            self.rules.push(rule.clone());
        }
    }

    fn next_folder_id(&self) -> FolderId {
        FolderId(
            self.folders
                .iter()
                .map(|folder| folder.id.0)
                .max()
                .unwrap_or(0)
                + 1,
        )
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
