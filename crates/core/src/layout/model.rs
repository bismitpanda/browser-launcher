use std::collections::BTreeMap;

use crate::catalog::{Order, ProfileId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FolderId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: FolderId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    pub folders: Vec<Folder>,
    pub filed: BTreeMap<ProfileId, FolderId>,
    pub pinned: Vec<ProfileId>,
    pub order: Order,
}

impl Layout {
    #[must_use]
    pub fn folder(&self, id: FolderId) -> Option<&Folder> {
        self.folders.iter().find(|folder| folder.id == id)
    }

    #[must_use]
    pub fn folder_of(&self, profile: &ProfileId) -> Option<&Folder> {
        self.filed.get(profile).and_then(|&id| self.folder(id))
    }

    #[must_use]
    pub fn is_pinned(&self, profile: &ProfileId) -> bool {
        self.pinned.contains(profile)
    }
}
