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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Browser,
    Person,
    Alert,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alone {
    pub glyph: Glyph,
    pub sentence: String,
    pub detail: Option<String>,
    pub remedy: Option<Remedy>,
    pub gear: bool,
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
pub fn alone(browsers: &[Browser], profiles: &[Profile], unread: &[&str]) -> Option<Alone> {
    if !profiles.is_empty() {
        return None;
    }
    if browsers.is_empty() {
        return Some(Alone {
            glyph: Glyph::Browser,
            sentence: "No browser was found in the usual places on this computer.".to_owned(),
            detail: None,
            remedy: Some(Remedy::AddBrowser),
            gear: false,
        });
    }
    let mut unread_names: Vec<&str> = Vec::new();
    for name in unread {
        if !unread_names.contains(name) {
            unread_names.push(name);
        }
    }
    if !unread_names.is_empty() {
        let (were, their) = if unread_names.len() == 1 {
            ("was", "its")
        } else {
            ("were", "their")
        };
        return Some(Alone {
            glyph: Glyph::Alert,
            sentence: format!(
                "{} {were} found, but {their} profiles could not be read.",
                listed(&unread_names)
            ),
            detail: Some("Point at a browser to see what to do.".to_owned()),
            remedy: None,
            gear: true,
        });
    }
    let mut names: Vec<&str> = Vec::new();
    for browser in browsers {
        if !names.contains(&browser.name.as_str()) {
            names.push(&browser.name);
        }
    }
    let (sentence, detail) = match names.as_slice() {
        [one] => (
            format!("{one} was found, and it has no profile yet."),
            "Make a profile in it. It appears here the next time the launcher opens.",
        ),
        [first, second] => (
            format!("{first} and {second} were found, and neither has a profile yet."),
            "Make a profile in one of them. It appears here the next time the launcher opens.",
        ),
        names => (
            format!(
                "{} were found, and none of them has a profile yet.",
                listed(names)
            ),
            "Make a profile in one of them. It appears here the next time the launcher opens.",
        ),
    };
    Some(Alone {
        glyph: Glyph::Person,
        sentence,
        detail: Some(detail.to_owned()),
        remedy: None,
        gear: true,
    })
}

pub fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[must_use]
pub fn empty_state(
    shown: &View<'_>,
    query: &str,
    selected: Filter,
    layout: &Layout,
) -> Option<EmptyState> {
    if !shown.is_empty() {
        return None;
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

#[must_use]
pub fn balanced(text: &str, most: f32, width: impl Fn(&str) -> f32) -> f32 {
    let whole = width(text);
    if whole <= most {
        return whole;
    }
    let words: Vec<&str> = text.split(' ').collect();
    let lines = |room: f32| {
        let mut count = 1;
        let mut line: Vec<&str> = Vec::new();
        for word in &words {
            line.push(word);
            if line.len() > 1 && width(&line.join(" ")) > room {
                count += 1;
                line = vec![word];
            }
        }
        count
    };
    let fewest = lines(most);
    let (mut low, mut high) = (0.0, most);
    for _ in 0..24 {
        let middle = f32::midpoint(low, high);
        if lines(middle) <= fewest {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}
