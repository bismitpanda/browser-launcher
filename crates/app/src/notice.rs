#[cfg(test)]
mod tests;

use std::error::Error;
use std::iter;

use browser_launcher_core::instance::ClaimError;
use browser_launcher_core::launch::LinkError;
use browser_launcher_core::session::SessionError;
use browser_launcher_core::store::{EditError, StoreError};

use crate::fonts::FontError;

#[must_use]
pub fn explained(error: &(dyn Error + 'static)) -> String {
    iter::successors(Some(error), |error| (*error).source())
        .map(|error| sentence(&error.to_string()))
        .collect::<Vec<_>>()
        .join(" ")
}

#[must_use]
pub fn store_line(error: &StoreError) -> String {
    format!(
        "Folders, pins and settings cannot be kept. {}",
        explained(error)
    )
}

#[must_use]
pub fn unchangeable_line(error: &StoreError) -> String {
    format!(
        "{} Nothing can be changed until this is fixed.",
        explained(error)
    )
}

#[must_use]
pub fn unclaimed_line(error: &ClaimError) -> String {
    format!(
        "Starting the launcher again opens a second window instead of bringing back this one. {}",
        explained(error)
    )
}

#[must_use]
pub const fn font_line(_: &FontError) -> &'static str {
    "The launcher's own font could not be loaded, so the system's font is used."
}

#[must_use]
pub fn chooser_line(error: &(dyn Error + 'static)) -> String {
    format!("The file chooser did not open. {}", explained(error))
}

#[must_use]
pub fn start_line(name: &str, browser: &str, error: &SessionError) -> String {
    format!("{name} in {browser} did not start. {}", explained(error))
}

#[must_use]
pub fn unrecorded_line(error: &EditError) -> String {
    format!(
        "The profile started, but its use was not kept. {}",
        explained(error)
    )
}

#[must_use]
pub fn refused_link_line(error: &LinkError) -> String {
    format!(
        "The link was not opened. {} A link that opens starts with http:// or https://.",
        sentence(&error.to_string())
    )
}

#[must_use]
pub fn edit_line(error: &SessionError) -> String {
    format!("The change was not kept. {}", explained(error))
}

fn sentence(message: &str) -> String {
    let mut letters = message.trim_end_matches('.').chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), letters.as_str())
    })
}
