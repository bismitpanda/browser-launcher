#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::Profile;
use browser_launcher_core::session::View;

#[must_use]
pub fn first<'a>(shown: &View<'a>) -> Option<&'a Profile> {
    shown.pinned.first().or_else(|| shown.grid.first()).copied()
}
