pub mod catalog;
pub mod chromium;
mod directory;
pub mod firefox;
#[cfg(test)]
mod fixture;
pub mod installed;
pub mod launch;
pub mod layout;
pub mod locate;
pub mod session;
pub mod settings;
pub mod store;
pub mod table;

pub use directory::DirectoryError;
