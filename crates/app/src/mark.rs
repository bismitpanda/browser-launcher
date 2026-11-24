#[cfg(test)]
mod tests;

use browser_launcher_core::settings::WorkMark;

pub const MANAGED: &str = "Managed by an organisation";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Nothing,
    Badge,
    BeforeName,
}

#[must_use]
pub const fn on_tile(managed: bool, chosen: WorkMark) -> Mark {
    match (managed, chosen) {
        (false, _) | (true, WorkMark::Unmarked) => Mark::Nothing,
        (true, WorkMark::Badge) => Mark::Badge,
        (true, WorkMark::BeforeName) => Mark::BeforeName,
    }
}

#[must_use]
pub const fn in_footer(managed: bool, chosen: WorkMark) -> bool {
    managed && !matches!(chosen, WorkMark::Unmarked)
}
