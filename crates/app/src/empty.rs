#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::Profile;
use browser_launcher_core::layout::Layout;
use browser_launcher_core::session::{Browser, Filter, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remedy {
    OpenSettings,
    ClearSearch,
    ShowEvery,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyState {
    pub sentence: String,
    pub remedy: Option<Remedy>,
}

impl Remedy {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::OpenSettings => "Open settings",
            Self::ClearSearch => "Clear the search",
            Self::ShowEvery => "Show every profile",
        }
    }
}

#[must_use]
pub fn empty_state(
    browsers: &[Browser],
    profiles: &[Profile],
    shown: &View<'_>,
    query: &str,
    selected: Filter,
    layout: &Layout,
) -> Option<EmptyState> {
    if !shown.pinned.is_empty() || !shown.grid.is_empty() {
        return None;
    }
    if browsers.is_empty() {
        return Some(EmptyState {
            sentence:
                "No browser was found on this computer, and one can be added in the settings."
                    .to_owned(),
            remedy: Some(Remedy::OpenSettings),
        });
    }
    if profiles.is_empty() {
        return Some(EmptyState {
            sentence: "None of the browsers found has a profile.".to_owned(),
            remedy: None,
        });
    }
    let query = query.trim();
    let folder = match selected {
        Filter::Folder(folder) => layout.folder(folder).map(|folder| folder.name.as_str()),
        Filter::Every => None,
    };
    let (sentence, remedy) = match (query.is_empty(), folder) {
        (false, Some(folder)) => (
            format!("No profile in {folder} matches “{query}”."),
            Some(Remedy::ClearSearch),
        ),
        (false, None) => (
            format!("No profile matches “{query}”."),
            Some(Remedy::ClearSearch),
        ),
        (true, Some(folder)) => (
            format!("No profile is in {folder}."),
            Some(Remedy::ShowEvery),
        ),
        (true, None) => ("No profile is shown.".to_owned(), None),
    };
    Some(EmptyState { sentence, remedy })
}
