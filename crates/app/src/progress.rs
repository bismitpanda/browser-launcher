#[cfg(test)]
mod tests;

use std::time::Duration;

use crate::empty::listed;
use crate::text::shown;

pub const SHOWN_AFTER: Duration = Duration::from_millis(300);
pub const SLOW: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending<'a> {
    pub browser: Option<&'a str>,
    pub waited: Duration,
    pub answered_before: bool,
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub text: String,
    pub slow: bool,
}

#[must_use]
pub fn progress(pending: &[Pending<'_>], nothing_answered: bool) -> Option<Progress> {
    let told: Vec<&Pending<'_>> = told(pending).collect();
    let silent: Vec<&Pending<'_>> = told
        .iter()
        .copied()
        .filter(|waiting| waiting.waited >= SLOW)
        .collect();
    if silent.iter().any(|waiting| waiting.browser.is_none()) {
        return Some(Progress {
            text:
                "Looking for browsers has taken over 30 seconds. A folder may be on a drive that \
                   is slow or not connected."
                    .to_owned(),
            slow: true,
        });
    }
    if !silent.is_empty() {
        let (names, one) = named(&silent);
        let (has, its) = if one {
            ("has", "Its")
        } else {
            ("have", "Their")
        };
        let folder = if silent.len() == 1 {
            "folder"
        } else {
            "folders"
        };
        return Some(Progress {
            text: format!(
                "{names} {has} not answered for 30 seconds. {its} {folder} may be on a drive \
                 that is slow or not connected."
            ),
            slow: true,
        });
    }
    if told.iter().any(|waiting| waiting.browser.is_none()) {
        return Some(Progress {
            text: "Looking for the browsers on this computer…".to_owned(),
            slow: false,
        });
    }
    if told.is_empty() {
        return None;
    }
    let (names, one) = named(&told);
    let text = if nothing_answered {
        format!("Reading {names}…")
    } else if one {
        format!("Still reading {names}. Its profiles appear here when it answers.")
    } else {
        format!("Still reading {names}. Their profiles appear here when they answer.")
    };
    Some(Progress { text, slow: false })
}

#[must_use]
pub fn dismissed(pending: &[Pending<'_>]) -> Vec<usize> {
    pending
        .iter()
        .enumerate()
        .filter(|(_, waiting)| is_told(waiting) && waiting.waited >= SLOW)
        .map(|(index, _)| index)
        .collect()
}

fn named(told: &[&Pending<'_>]) -> (String, bool) {
    let mut names: Vec<String> = Vec::new();
    for name in told.iter().filter_map(|waiting| waiting.browser) {
        let name = shown(name);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    (listed(&names), names.len() == 1)
}

#[must_use]
pub fn chosen<'a, T: PartialEq>(
    selected: Option<&'a T>,
    defaulted: Option<&T>,
    following: bool,
) -> Option<&'a T> {
    selected.filter(|selected| !following || Some(*selected) != defaulted)
}

fn told<'p, 'a>(pending: &'p [Pending<'a>]) -> impl Iterator<Item = &'p Pending<'a>> {
    pending.iter().filter(|waiting| is_told(waiting))
}

fn is_told(waiting: &Pending<'_>) -> bool {
    let after = if waiting.answered_before {
        SLOW
    } else {
        SHOWN_AFTER
    };
    !waiting.hidden && waiting.waited >= after
}
