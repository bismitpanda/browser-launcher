#[cfg(test)]
mod tests;

use std::cmp::Reverse;

use crate::catalog::{Found, Profile, search, sort_by_name};
use crate::layout::{FolderId, Layout};

pub const QUICK_ROW: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Every,
    Folder(FolderId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View<'a> {
    Zones {
        quick: Vec<&'a Profile>,
        rest: Vec<&'a Profile>,
    },
    Matches(Vec<Found<'a>>),
}

impl<'a> View<'a> {
    #[must_use]
    pub fn profiles(&self) -> Vec<&'a Profile> {
        match self {
            Self::Zones { quick, rest } => quick.iter().chain(rest).copied().collect(),
            Self::Matches(found) => found.iter().map(|found| found.profile).collect(),
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        match self {
            Self::Zones { quick, rest } => quick.is_empty() && rest.is_empty(),
            Self::Matches(found) => found.is_empty(),
        }
    }
}

#[must_use]
pub fn view<'a>(profiles: &'a [Profile], layout: &Layout, query: &str, filter: Filter) -> View<'a> {
    let within: Vec<&Profile> = profiles
        .iter()
        .filter(|profile| match filter {
            Filter::Every => true,
            Filter::Folder(folder) => layout.filed.get(&profile.id) == Some(&folder),
        })
        .collect();
    if query.split_whitespace().next().is_some() {
        return View::Matches(search(query, within));
    }
    let mut quick: Vec<&Profile> = layout
        .pinned
        .iter()
        .filter_map(|pinned| within.iter().find(|profile| profile.id == *pinned))
        .copied()
        .collect();
    let mut recent: Vec<&Profile> = within
        .iter()
        .filter(|profile| !layout.is_pinned(&profile.id) && layout.uses.contains_key(&profile.id))
        .copied()
        .collect();
    sort_by_name(&mut recent);
    recent.sort_by_key(|profile| Reverse(layout.uses.get(&profile.id).map(|used| used.last)));
    quick.extend(recent);
    quick.truncate(QUICK_ROW);
    let mut rest: Vec<&Profile> = within
        .into_iter()
        .filter(|profile| !quick.iter().any(|quick| quick.id == profile.id))
        .collect();
    sort_by_name(&mut rest);
    View::Zones { quick, rest }
}
