#[cfg(test)]
mod tests;

use std::error::Error;
use std::iter;

use browser_launcher_core::catalog::Profile;
use browser_launcher_core::instance::{ClaimError, Refusal};
use browser_launcher_core::launch::{Link, LinkError, OpenFolderError, printable, shortened};
use browser_launcher_core::layout::LayoutError;
use browser_launcher_core::session::{SessionError, Unruled};
use browser_launcher_core::settings::SettingsError;
use browser_launcher_core::store::{EditError, StoreError};

use crate::fonts::FontError;
use crate::message::Message;
use crate::reading::{Reach, Unread};
use crate::text::clipped;

const A_LINK_STARTS: &str = ", and a link must start with http:// or https://";

#[must_use]
pub fn explained(error: &(dyn Error + 'static)) -> String {
    iter::successors(Some(error), |error| (*error).source())
        .map(|error| sentence(&error.to_string()))
        .collect::<Vec<_>>()
        .join(" ")
}

#[must_use]
pub fn unopened_line(error: &OpenFolderError) -> String {
    format!("The folder did not open. {}", explained(error))
}

#[must_use]
pub fn chooser_line(error: &(dyn Error + 'static)) -> String {
    format!("The file chooser did not open. {}", explained(error))
}

#[must_use]
pub fn edit_line(error: &SessionError) -> String {
    format!("The change was not kept. {}", explained(error))
}

fn said(lead: &'static str, text: impl Into<String>, cause: Option<String>) -> Message {
    Message {
        lead,
        quote: None,
        text: text.into(),
        cause,
    }
}

#[must_use]
pub fn unreadable(error: &StoreError, stopped: bool) -> Message {
    let text = if stopped {
        "the launcher’s saved data changed in a way this window cannot follow, so nothing more can be changed. Close the launcher and open it again."
    } else {
        "the launcher’s saved data could not be read, so nothing can be changed until it is fixed."
    };
    said("Read only:", text, Some(explained(error)))
}

#[must_use]
pub fn unread(unread: &Unread) -> Message {
    let lead = match unread.reach {
        Reach::Every | Reach::Some => "Not shown:",
        Reach::One(_) => "",
    };
    said(lead, unread.line(), Some(unread.help.clone()))
}

#[must_use]
pub fn unclaimed(error: &ClaimError) -> Message {
    said(
        "Second start:",
        "starting the launcher again opens a second window instead of bringing back this one.",
        Some(explained(error)),
    )
}

#[must_use]
pub fn unfonted(error: &FontError) -> Message {
    said(
        "System font:",
        "the launcher’s own font could not be loaded, so the system’s font is used.",
        error.source().map(explained),
    )
}

#[must_use]
pub fn not_started(name: &str, browser: &str, error: &SessionError) -> Message {
    said(
        "Not started:",
        format!("{name} in {browser}."),
        Some(explained(error)),
    )
}

#[must_use]
pub fn unruled(link: &Link, why: &Unruled, profiles: &[Profile]) -> Message {
    let host = link.host();
    let host = host.as_str();
    match why {
        Unruled::Gone => said(
            "Not found:",
            format!(
                "the profile {host} always opens in is no longer found, so choose one for this link."
            ),
            None,
        ),
        Unruled::Unread => said(
            "Not read:",
            format!(
                "the profiles of {host}’s browser could not be read this time, so choose one for this link."
            ),
            None,
        ),
        Unruled::NotStarted { profile, error } => {
            let named = profiles
                .iter()
                .find(|listed| listed.id == *profile)
                .map_or_else(
                    || format!("the profile {host} always opens in"),
                    |listed| {
                        format!(
                            "{} in {}, where {host} always opens",
                            listed.shown_name(),
                            listed.browser
                        )
                    },
                );
            said("Not started:", format!("{named}."), Some(explained(error)))
        }
    }
}

#[must_use]
pub fn not_kept(error: &SessionError) -> Message {
    said(
        "Not kept:",
        "the change could not be saved.",
        Some(explained(error)),
    )
}

#[must_use]
pub fn unrecorded(error: &EditError) -> Message {
    said(
        "Not kept:",
        "the profile started, but its use could not be saved.",
        Some(explained(error)),
    )
}

#[must_use]
pub fn unplaced(error: &SessionError) -> Message {
    said(
        "Not kept:",
        "the window’s size and place could not be saved.",
        Some(explained(error)),
    )
}

fn too_long() -> Message {
    said(
        "Not opened:",
        "the link is too long to give to a browser.",
        None,
    )
}

#[must_use]
pub fn refused_link(error: &LinkError) -> Message {
    let (text, what) = match error {
        LinkError::TooLong => return too_long(),
        LinkError::NotAUrl { text, .. } => (text, "not a web address".to_owned()),
        LinkError::NotWeb { text, scheme } => {
            let separator = if text
                .get(scheme.len()..)
                .is_some_and(|rest| rest.starts_with("://"))
            {
                "://"
            } else {
                ":"
            };
            let scheme = shortened(scheme);
            return Message {
                lead: "Not opened:",
                quote: Some(printable(text)),
                text: format!(" starts with {scheme}{separator}{A_LINK_STARTS}"),
                cause: None,
            };
        }
    };
    Message {
        lead: "Not opened:",
        quote: Some(printable(text)),
        text: format!(" is {what}{A_LINK_STARTS}"),
        cause: None,
    }
}

#[must_use]
pub fn handed_refusal(refusal: Refusal) -> Message {
    match refusal {
        Refusal::NotALink => said(
            "Not opened:",
            format!("a link given to the launcher is not a web address{A_LINK_STARTS}"),
            None,
        ),
        Refusal::SeveralLinks => said(
            "Not opened:",
            "several links came at once, so open them one at a time.",
            None,
        ),
        Refusal::TooLong => too_long(),
    }
}

#[must_use]
pub fn told(message: &Message) -> String {
    let quote = message
        .quote
        .as_ref()
        .map_or_else(String::new, |quote| format!("“{quote}”"));
    let told = if message.lead.is_empty() {
        format!("{quote}{}", message.text)
    } else {
        format!("{} {quote}{}", message.lead, message.text)
    };
    message
        .cause
        .as_ref()
        .map_or_else(|| told.clone(), |cause| format!("{told} {cause}"))
}

fn sentence(message: &str) -> String {
    let mut letters = message.trim_end_matches('.').chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), letters.as_str())
    })
}

const NAME_IN_A_TOAST: usize = 40;

#[must_use]
pub fn deleted_folder(name: &str, count: usize) -> String {
    let name = clipped(name, NAME_IN_A_TOAST);
    match count {
        0 => format!("Deleted the folder “{name}”."),
        1 => format!("Deleted the folder “{name}”. Its profile is still under All."),
        count => format!("Deleted the folder “{name}”. Its {count} profiles are still under All."),
    }
}

#[must_use]
pub fn removed_rule(host: &str, profile: &str) -> String {
    format!(
        "{} no longer always opens in {}.",
        clipped(host, NAME_IN_A_TOAST),
        clipped(profile, NAME_IN_A_TOAST)
    )
}

#[must_use]
pub fn removed_browser(name: &str) -> String {
    format!(
        "Removed {}. Its profiles are no longer listed.",
        clipped(name, NAME_IN_A_TOAST)
    )
}

const OWN_NAME: &str = "The browser’s own name for this profile";

#[must_use]
pub fn own_name_tip(name: &str, cut: bool) -> String {
    if cut {
        format!("{name}\n{OWN_NAME}")
    } else {
        OWN_NAME.to_owned()
    }
}

#[must_use]
pub fn named_again(local: &str, own: &str) -> String {
    format!(
        "“{}” is called “{}” again.",
        clipped(local, NAME_IN_A_TOAST),
        clipped(own, NAME_IN_A_TOAST)
    )
}

#[must_use]
pub fn added_browser(name: &str) -> String {
    format!("Added {}.", clipped(name, NAME_IN_A_TOAST))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undone {
    pub text: String,
    pub retry: bool,
}

#[must_use]
pub fn not_undone(error: &SessionError, undoing: &str) -> Undone {
    let because = |reason: String, retry| Undone {
        text: format!("Could not {undoing}, because {reason}"),
        retry,
    };
    match error {
        SessionError::Edit(EditError::Write { .. }) => {
            because("the change could not be saved.".to_owned(), true)
        }
        SessionError::Edit(EditError::Unavailable(_)) => because(
            "the launcher’s saved data cannot be changed now.".to_owned(),
            false,
        ),
        SessionError::Edit(EditError::Layout(LayoutError::NameReturned { name })) => because(
            format!(
                "another folder is named “{}” now. Rename that folder, then try again.",
                clipped(name, NAME_IN_A_TOAST)
            ),
            true,
        ),
        SessionError::Edit(EditError::Layout(LayoutError::RuleReturned { host })) => because(
            format!(
                "{} has another rule now. Remove that rule, then try again.",
                clipped(&host.unicode(), NAME_IN_A_TOAST)
            ),
            true,
        ),
        SessionError::Edit(EditError::Layout(LayoutError::RenamedSince { name })) => because(
            format!(
                "the profile is called “{}” now. Give it the browser’s name back, then try again.",
                clipped(name, NAME_IN_A_TOAST)
            ),
            true,
        ),
        SessionError::Edit(EditError::Layout(LayoutError::NoSuchProfile { .. })) => because(
            "its profile is no longer found. Bring its browser or profile back first, then try \
                 again."
                .to_owned(),
            true,
        ),
        SessionError::Edit(EditError::Settings(SettingsError::DataDirTaken { name, .. })) => {
            let name = clipped(name, NAME_IN_A_TOAST);
            because(
                format!("its data folder is added for {name} now. Remove {name}, then try again."),
                true,
            )
        }
        SessionError::Edit(EditError::Settings(SettingsError::NoSuchBrowser { .. })) => {
            because("it is already removed.".to_owned(), false)
        }
        _ => Undone {
            text: format!("Could not {undoing}."),
            retry: false,
        },
    }
}

#[must_use]
pub fn dead_rule(host: &str) -> String {
    format!(
        "Removed the rule for {}. Its profile is no longer found, so it cannot come back.",
        clipped(host, NAME_IN_A_TOAST)
    )
}
