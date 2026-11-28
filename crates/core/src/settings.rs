mod edit;
mod model;
mod sources;
#[cfg(test)]
mod tests;

pub use edit::{CheckedBrowser, SettingsEdit, SettingsError, checked_browser};
pub use model::{
    AddedBrowser, BrowserId, Geometry, Position, RemovedBrowser, Settings, Size, SortBy, Spacing,
    Theme, WorkMark,
};
pub use sources::{UnreadableBrowser, added_source};
