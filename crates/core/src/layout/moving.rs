#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use crate::catalog::ProfileId;
use crate::layout::model::{FolderId, Layout, LocalName, Site, Use};
use crate::reference::profile_key;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    Carry,
    Drop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Pin,
    Name,
    Filing,
    Rule,
    Use,
    LastOpened,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count {
    pub item: Item,
    pub stored: usize,
    pub carried: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
    pub profiles: Vec<ProfileId>,
}

impl Item {
    pub const ALL: [Self; 6] = [
        Self::Pin,
        Self::Name,
        Self::Filing,
        Self::Rule,
        Self::Use,
        Self::LastOpened,
    ];

    fn held(self, layout: &Layout, within: &Path) -> usize {
        let profiles: Vec<&ProfileId> = match self {
            Self::Pin => layout.pinned.iter().collect(),
            Self::Name => layout.names.iter().map(|named| &named.profile).collect(),
            Self::Filing => layout.filed.keys().collect(),
            Self::Rule => layout.rules.iter().map(|rule| &rule.profile).collect(),
            Self::Use => layout.uses.keys().collect(),
            Self::LastOpened => layout
                .last_opened
                .iter()
                .map(|site| &site.profile)
                .collect(),
        };
        profiles
            .into_iter()
            .filter(|profile| profile.data_dir == within)
            .count()
    }
}

impl Move {
    #[must_use]
    pub fn counts(&self, layout: &Layout) -> Vec<Count> {
        let carried = self.applied(layout, Stored::Carry);
        Item::ALL
            .into_iter()
            .map(|item| Count {
                item,
                stored: item.held(layout, &self.from),
                carried: item.held(&carried, &self.to) - item.held(layout, &self.to),
            })
            .filter(|count| count.stored > 0)
            .collect()
    }

    #[must_use]
    pub fn applied(&self, layout: &Layout, stored: Stored) -> Layout {
        let filed: Vec<(ProfileId, FolderId)> = layout
            .filed
            .iter()
            .map(|(profile, folder)| (profile.clone(), *folder))
            .collect();
        let uses: Vec<(ProfileId, Use)> = layout
            .uses
            .iter()
            .map(|(profile, used)| (profile.clone(), *used))
            .collect();
        let sites = |sites: &[Site]| -> Vec<Site> {
            sites
                .iter()
                .filter_map(|site| {
                    Some(Site {
                        host: site.host.clone(),
                        profile: self.target(&site.profile, stored)?,
                    })
                })
                .collect()
        };
        Layout {
            folders: layout.folders.clone(),
            pinned: self.once_each(&layout.pinned, stored, |p| p, |_, p| p),
            filed: self
                .once_each(&filed, stored, |(p, _)| p, |(_, f), p| (p, *f))
                .into_iter()
                .collect(),
            uses: self
                .once_each(&uses, stored, |(p, _)| p, |(_, u), p| (p, *u))
                .into_iter()
                .collect(),
            names: self.once_each(
                &layout.names,
                stored,
                |held| &held.profile,
                |held, profile| LocalName {
                    profile,
                    name: held.name.clone(),
                },
            ),
            rules: sites(&layout.rules),
            last_opened: sites(&layout.last_opened),
        }
    }

    fn once_each<T>(
        &self,
        items: &[T],
        stored: Stored,
        profile_of: impl Fn(&T) -> &ProfileId,
        with: impl Fn(&T, ProfileId) -> T,
    ) -> Vec<T> {
        let staying: Vec<&ProfileId> = items
            .iter()
            .map(&profile_of)
            .filter(|profile| !self.leaves(profile))
            .collect();
        let mut kept: Vec<T> = Vec::new();
        for item in items {
            let profile = profile_of(item);
            let Some(target) = self.target(profile, stored) else {
                continue;
            };
            let taken = kept.iter().any(|each| *profile_of(each) == target)
                || (self.leaves(profile) && staying.contains(&&target));
            if !taken {
                kept.push(with(item, target));
            }
        }
        kept
    }

    fn leaves(&self, profile: &ProfileId) -> bool {
        profile.data_dir == self.from
    }

    fn target(&self, profile: &ProfileId, stored: Stored) -> Option<ProfileId> {
        if !self.leaves(profile) {
            return Some(profile.clone());
        }
        match stored {
            Stored::Carry => self.counterpart(profile),
            Stored::Drop => None,
        }
    }

    fn counterpart(&self, profile: &ProfileId) -> Option<ProfileId> {
        let key = profile_key(profile);
        self.profiles
            .iter()
            .find(|candidate| profile_key(candidate) == key)
            .cloned()
    }
}
