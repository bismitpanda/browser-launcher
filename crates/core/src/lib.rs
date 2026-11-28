pub mod catalog;
pub mod chromium;
mod directory;
pub mod firefox;
#[cfg(test)]
mod fixture;
pub mod icon;
pub mod identity;
pub mod installed;
pub mod instance;
pub mod launch;
pub mod layout;
pub mod limits;
pub mod locate;
pub mod order;
pub mod picture;
pub mod reference;
pub mod session;
pub mod settings;
pub mod store;
pub mod table;
pub mod window;

pub use directory::DirectoryError;
