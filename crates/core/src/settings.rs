mod edit;
mod model;
mod sources;
#[cfg(test)]
mod tests;

pub use edit::{SettingsEdit, SettingsError};
pub use model::{AddedBrowser, BrowserId, Geometry, Position, Settings, Size, Theme};
pub use sources::{AddedSources, UnreadableBrowser, added_sources};
