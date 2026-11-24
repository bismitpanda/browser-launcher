#[cfg(test)]
mod tests;

use std::error::Error;
use std::iter;

use browser_launcher_core::catalog::Profile;
use browser_launcher_core::instance::{ClaimError, Refusal};
use browser_launcher_core::launch::{Link, LinkError, printable, shortened};
use browser_launcher_core::session::{RefreshFailure, SessionError, Unruled};
use browser_launcher_core::store::{EditError, StoreError};

use crate::fonts::FontError;
use crate::message::Message;

const A_LINK_STARTS: &str = ", and a link must start with http:// or https://";

#[must_use]
pub fn explained(error: &(dyn Error + 'static)) -> String {
    iter::successors(Some(error), |error| (*error).source())
        .map(|error| sentence(&error.to_string()))
        .collect::<Vec<_>>()
        .join(" ")
}

#[must_use]
pub fn unchangeable_line(error: &StoreError) -> String {
    format!(
        "{} Nothing can be changed until this is fixed.",
        explained(error)
    )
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
pub fn unreadable(error: &StoreError) -> Message {
    said(
        "Read only:",
        "the launcher’s saved data could not be read, so nothing can be changed until it is fixed.",
        Some(explained(error)),
    )
}

#[must_use]
pub fn unread(failure: &RefreshFailure) -> Message {
    said(
        "Not shown:",
        uncapitalised(&sentence(&failure.to_string())),
        failure.source().map(explained),
    )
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
                            listed.name, listed.browser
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

#[must_use]
pub fn refused_link(error: &LinkError) -> Message {
    let (text, what) = match error {
        LinkError::NotAUrl { text, .. } => (text, "not a web address".to_owned()),
        LinkError::NotWeb { text, scheme } => {
            let scheme = shortened(scheme);
            (text, format!("{} {scheme}", article(&scheme)))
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
        Refusal::TooLong => said(
            "Not opened:",
            "a link given to the launcher is too long to pass to this window, so close the \
             launcher and open the link again.",
            None,
        ),
    }
}

#[must_use]
pub fn told(message: &Message) -> String {
    let quote = message
        .quote
        .as_ref()
        .map_or_else(String::new, |quote| format!("“{quote}”"));
    let told = format!("{} {quote}{}", message.lead, message.text);
    message
        .cause
        .as_ref()
        .map_or_else(|| told.clone(), |cause| format!("{told} {cause}"))
}

#[must_use]
pub fn article(word: &str) -> &'static str {
    let lower = word.to_lowercase();
    let spoken_as_letters = !lower
        .chars()
        .take(3)
        .any(|letter| "aeiouy".contains(letter));
    let first = lower.chars().next().unwrap_or('a');
    let vowel_sound = if spoken_as_letters {
        "aefhilmnorsx".contains(first)
    } else {
        "aeiou".contains(first)
    };
    if vowel_sound { "an" } else { "a" }
}

fn sentence(message: &str) -> String {
    let mut letters = message.trim_end_matches('.').chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), letters.as_str())
    })
}

fn uncapitalised(clause: &str) -> String {
    let mut letters = clause.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}", first.to_lowercase(), letters.as_str())
    })
}
