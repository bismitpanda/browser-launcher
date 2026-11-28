use std::collections::BTreeMap;
use std::time::SystemTime;

use crate::catalog::ProfileId;
use crate::launch::Host;
use crate::layout::folder_icon::FolderIcon;

pub const HOSTS_REMEMBERED: usize = 256;

pub const LONGEST_FOLDER_NAME: usize = 64;

pub const LONGEST_LOCAL_NAME: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FolderId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: FolderId,
    pub name: String,
    pub icon: FolderIcon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Use {
    pub last: SystemTime,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub host: Host,
    pub profile: ProfileId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalName {
    pub profile: ProfileId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    pub folders: Vec<Folder>,
    pub filed: BTreeMap<ProfileId, FolderId>,
    pub pinned: Vec<ProfileId>,
    pub uses: BTreeMap<ProfileId, Use>,
    pub rules: Vec<Site>,
    pub last_opened: Vec<Site>,
    pub names: Vec<LocalName>,
}

impl Layout {
    #[must_use]
    pub fn folder(&self, id: FolderId) -> Option<&Folder> {
        self.folders.iter().find(|folder| folder.id == id)
    }

    #[must_use]
    pub fn folder_named(&self, name: &str) -> Option<&Folder> {
        let folded = name.trim().to_lowercase();
        self.folders
            .iter()
            .find(|folder| folder.name.to_lowercase() == folded)
    }

    #[must_use]
    pub fn folder_of(&self, profile: &ProfileId) -> Option<&Folder> {
        self.filed.get(profile).and_then(|&id| self.folder(id))
    }

    #[must_use]
    pub fn is_pinned(&self, profile: &ProfileId) -> bool {
        self.pinned.contains(profile)
    }

    #[must_use]
    pub fn local_name(&self, profile: &ProfileId) -> Option<&str> {
        self.names
            .iter()
            .find(|named| named.profile == *profile)
            .map(|named| named.name.as_str())
    }

    #[must_use]
    pub fn rule_for(&self, host: &Host) -> Option<&ProfileId> {
        profile_for(&self.rules, host)
    }

    #[must_use]
    pub fn last_opened_for(&self, host: &Host) -> Option<&ProfileId> {
        profile_for(&self.last_opened, host)
    }
}

fn profile_for<'a>(sites: &'a [Site], host: &Host) -> Option<&'a ProfileId> {
    sites
        .iter()
        .find(|site| site.host == *host)
        .map(|site| &site.profile)
}
