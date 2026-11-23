#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::Profile;
use browser_launcher_core::session::View;

const NOTHING_FOUND: &str = "No browser profiles were found.";
const NOTHING_PASSES: &str = "No profile matches.";

#[must_use]
pub fn first<'a>(shown: &View<'a>) -> Option<&'a Profile> {
    shown.pinned.first().or_else(|| shown.grid.first()).copied()
}

#[must_use]
pub const fn empty_line(profiles: &[Profile], shown: &View<'_>) -> Option<&'static str> {
    if !shown.pinned.is_empty() || !shown.grid.is_empty() {
        None
    } else if profiles.is_empty() {
        Some(NOTHING_FOUND)
    } else {
        Some(NOTHING_PASSES)
    }
}
