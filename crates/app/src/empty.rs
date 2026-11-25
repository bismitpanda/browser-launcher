#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::Profile;
use browser_launcher_core::layout::{LONGEST_FOLDER_NAME, Layout};
use browser_launcher_core::limits::first_characters;
use browser_launcher_core::session::{Browser, Filter, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remedy {
    AddBrowser,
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
            Self::AddBrowser => "Add a browser by hand…",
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
    if !shown.is_empty() {
        return None;
    }
    if browsers.is_empty() {
        return Some(EmptyState {
            sentence: "No browser was found in the usual places on this computer.".to_owned(),
            remedy: Some(Remedy::AddBrowser),
        });
    }
    if profiles.is_empty() {
        return Some(EmptyState {
            sentence: "None of the browsers found has a profile.".to_owned(),
            remedy: None,
        });
    }
    if !query.trim().is_empty() {
        return None;
    }
    let folder = match selected {
        Filter::Folder(folder) => layout
            .folder(folder)
            .map(|folder| first_characters(&folder.name, LONGEST_FOLDER_NAME)),
        Filter::Every => None,
    };
    Some(folder.map_or_else(
        || EmptyState {
            sentence: "No profile is shown.".to_owned(),
            remedy: None,
        },
        |folder| EmptyState {
            sentence: format!("No profile is in {folder}."),
            remedy: Some(Remedy::ShowEvery),
        },
    ))
}
