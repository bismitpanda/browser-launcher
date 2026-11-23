#[cfg(test)]
mod tests;

use crate::catalog::{Profile, search, sort_by_name};
use crate::layout::{FolderId, Layout};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Every,
    Folder(FolderId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View<'a> {
    pub pinned: Vec<&'a Profile>,
    pub grid: Vec<&'a Profile>,
}

#[must_use]
pub fn view<'a>(profiles: &'a [Profile], layout: &Layout, query: &str, filter: Filter) -> View<'a> {
    let mut shown = search(query, profiles);
    if let Filter::Folder(folder) = filter {
        shown.retain(|profile| layout.filed.get(&profile.id) == Some(&folder));
    }
    sort_by_name(&mut shown);
    let (pinned, grid) = shown
        .into_iter()
        .partition(|profile| layout.is_pinned(&profile.id));
    View { pinned, grid }
}
