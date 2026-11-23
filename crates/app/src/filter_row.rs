#[cfg(test)]
mod tests;

use std::iter;

use browser_launcher_core::layout::Layout;
use browser_launcher_core::session::Filter;

const EVERY: &str = "All";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub filter: Filter,
    pub label: String,
}

#[must_use]
pub fn entries(layout: &Layout) -> Vec<Entry> {
    if layout.folders.is_empty() {
        return Vec::new();
    }
    let every = Entry {
        filter: Filter::Every,
        label: EVERY.to_owned(),
    };
    let folders = layout.folders.iter().map(|folder| Entry {
        filter: Filter::Folder(folder.id),
        label: folder.name.clone(),
    });
    iter::once(every).chain(folders).collect()
}

#[must_use]
pub fn surviving(selected: Filter, layout: &Layout) -> Filter {
    match selected {
        Filter::Folder(folder) if layout.folder(folder).is_none() => Filter::Every,
        kept => kept,
    }
}
