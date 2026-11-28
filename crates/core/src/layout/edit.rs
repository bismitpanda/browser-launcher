use std::collections::BTreeSet;
use std::time::SystemTime;

use crate::catalog::{Profile, ProfileId};
use crate::launch::Host;
use crate::layout::folder_icon::FolderIcon;
use crate::layout::model::{
    Folder, FolderId, HOSTS_REMEMBERED, LONGEST_FOLDER_NAME, LONGEST_LOCAL_NAME, Layout, LocalName,
    Site, Use,
};
use crate::limits::characters;
use crate::order::Order;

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
    RestoreRule(RemovedRule),
    RestoreName(DroppedName),
    Name {
        profile: ProfileId,
        name: String,
        browsers_name: String,
    },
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
    place: Order<String>,
    profiles: Vec<ProfileId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedRule {
    rule: Site,
    place: Order<Host>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedName {
    named: LocalName,
    place: Order<ProfileId>,
}

impl DroppedName {
    #[must_use]
    pub const fn local(&self) -> &LocalName {
        &self.named
    }

    #[must_use]
    pub const fn order(&self) -> &Order<ProfileId> {
        &self.place
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Naming {
    Unchanged,
    Named,
    Cleared(DroppedName),
    MatchesBrowser(DroppedName),
}

impl RemovedRule {
    #[must_use]
    pub const fn rule(&self) -> &Site {
        &self.rule
    }

    #[must_use]
    pub const fn order(&self) -> &Order<Host> {
        &self.place
    }
}

impl DeletedFolder {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn order(&self) -> &Order<String> {
        &self.place
    }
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
    #[error("A folder name can be at most {LONGEST_FOLDER_NAME} characters long")]
    NameTooLong,
    #[error("Another folder is already named {name}")]
    NameTaken { name: String },
    #[error("Another folder is now named {name}, so the deleted one cannot come back")]
    NameReturned { name: String },
    #[error("No site rule is kept for {}", host.as_str())]
    NoSuchRule { host: Host },
    #[error("{} has another rule now, so the removed one cannot come back", host.as_str())]
    RuleReturned { host: Host },
    #[error("A name of your own for a profile can be at most {LONGEST_LOCAL_NAME} characters long")]
    LocalNameTooLong,
    #[error("The profile is called {name} now, so the name it had cannot come back")]
    RenamedSince { name: String },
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
            | Self::RestoreRule(RemovedRule {
                rule: Site { profile, .. },
                ..
            })
            | Self::RestoreName(DroppedName {
                named: LocalName { profile, .. },
                ..
            })
            | Self::Name { profile, .. }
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
            Edit::RestoreRule(removed) => {
                if layout.rule_for(&removed.rule.host).is_some() {
                    return Err(LayoutError::RuleReturned {
                        host: removed.rule.host.clone(),
                    });
                }
                let at = removed.place.index_in(&removed.rule.host, &layout.hosts());
                layout.rules.insert(at, removed.rule.clone());
            }
            Edit::RestoreName(dropped) => layout.restore_name(dropped)?,
            Edit::Name {
                profile,
                name,
                browsers_name,
            } => {
                layout = self
                    .naming_of(profile, browsers_name, name, catalog, &Order::default())?
                    .0;
            }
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
        self.deleting_after(folder, &Order::default())
    }

    pub fn deleting_after(
        &self,
        folder: FolderId,
        remembered: &Order<String>,
    ) -> Result<(Self, DeletedFolder), LayoutError> {
        let at = self.position(folder)?;
        let place = remembered.merged(&self.folded_names());
        let mut layout = self.clone();
        let removed = layout.folders.remove(at);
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

    pub fn removing_rule(&self, host: &Host) -> Result<(Self, RemovedRule), LayoutError> {
        self.removing_rule_after(host, &Order::default())
    }

    pub fn removing_rule_after(
        &self,
        host: &Host,
        remembered: &Order<Host>,
    ) -> Result<(Self, RemovedRule), LayoutError> {
        let at = self
            .rules
            .iter()
            .position(|rule| rule.host == *host)
            .ok_or_else(|| LayoutError::NoSuchRule { host: host.clone() })?;
        let place = remembered.merged(&self.hosts());
        let mut layout = self.clone();
        let rule = layout.rules.remove(at);
        Ok((layout, RemovedRule { rule, place }))
    }

    pub fn naming(
        &self,
        profile: &Profile,
        typed: &str,
        catalog: &BTreeSet<ProfileId>,
        remembered: &Order<ProfileId>,
    ) -> Result<(Self, Naming), LayoutError> {
        self.naming_of(&profile.id, &profile.name, typed, catalog, remembered)
    }

    fn naming_of(
        &self,
        profile: &ProfileId,
        browsers_name: &str,
        typed: &str,
        catalog: &BTreeSet<ProfileId>,
        remembered: &Order<ProfileId>,
    ) -> Result<(Self, Naming), LayoutError> {
        if !catalog.contains(profile) {
            return Err(LayoutError::NoSuchProfile {
                profile: profile.clone(),
            });
        }
        let typed = typed.trim();
        if characters(typed) > LONGEST_LOCAL_NAME {
            return Err(LayoutError::LocalNameTooLong);
        }
        let held = self.local_name(profile);
        let unchanged = (self.clone(), Naming::Unchanged);
        if held == Some(typed) {
            return Ok(unchanged);
        }
        let cleared = typed.is_empty();
        if cleared || typed == browsers_name.trim() {
            let Some(at) = self
                .names
                .iter()
                .position(|named| named.profile == *profile)
            else {
                return Ok(unchanged);
            };
            let place = remembered.merged(&self.named_profiles());
            let mut layout = self.clone();
            let named = layout.names.remove(at);
            let dropped = DroppedName { named, place };
            let naming = if cleared {
                Naming::Cleared(dropped)
            } else {
                Naming::MatchesBrowser(dropped)
            };
            return Ok((layout, naming));
        }
        let mut layout = self.clone();
        match layout
            .names
            .iter_mut()
            .find(|named| named.profile == *profile)
        {
            Some(named) => typed.clone_into(&mut named.name),
            None => layout.names.push(LocalName {
                profile: profile.clone(),
                name: typed.to_owned(),
            }),
        }
        Ok((layout, Naming::Named))
    }

    fn restore_name(&mut self, dropped: &DroppedName) -> Result<(), LayoutError> {
        let profile = &dropped.named.profile;
        if let Some(name) = self.local_name(profile) {
            return Err(LayoutError::RenamedSince {
                name: name.to_owned(),
            });
        }
        let at = dropped.place.index_in(profile, &self.named_profiles());
        self.names.insert(at, dropped.named.clone());
        Ok(())
    }

    fn named_profiles(&self) -> Vec<ProfileId> {
        self.names
            .iter()
            .map(|named| named.profile.clone())
            .collect()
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
        let at = deleted
            .place
            .index_in(&deleted.name.to_lowercase(), &self.folded_names());
        self.folders.insert(
            at,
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

    fn folded_names(&self) -> Vec<String> {
        self.folders
            .iter()
            .map(|folder| folder.name.to_lowercase())
            .collect()
    }

    fn hosts(&self) -> Vec<Host> {
        self.rules.iter().map(|rule| rule.host.clone()).collect()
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
        if characters(name) > LONGEST_FOLDER_NAME {
            return Err(LayoutError::NameTooLong);
        }
        let folded = name.to_lowercase();
        if let Some(holder) = self
            .folders
            .iter()
            .find(|folder| Some(folder.id) != renaming && folder.name.to_lowercase() == folded)
        {
            return Err(LayoutError::NameTaken {
                name: holder.name.clone(),
            });
        }
        Ok(name.to_owned())
    }
}
