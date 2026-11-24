mod edit;
mod model;
mod sources;
#[cfg(test)]
mod tests;

pub use edit::{SettingsEdit, SettingsError};
pub use model::{
    AddedBrowser, BrowserId, Geometry, Position, RemovedBrowser, Settings, Size, Theme, WorkMark,
};
pub use sources::{AddedSources, UnreadableBrowser, added_sources};
