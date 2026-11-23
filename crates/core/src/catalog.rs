mod fold;
mod profile;
mod read;
mod search;
mod sort;
mod source;

pub use fold::fold;
pub use profile::{FirefoxPicture, Picture, Profile, ProfileId};
pub use read::{Catalog, CatalogError, read_catalog};
pub use search::{Found, LONGEST_QUERY, search};
pub use sort::sort_by_name;
pub use source::{Source, sources};
