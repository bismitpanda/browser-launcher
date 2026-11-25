mod browser_dir;
mod group_database;
mod profile;
mod profile_groups;
mod profiles_ini;

pub(crate) use browser_dir::read_listed_profiles;
pub use browser_dir::{BrowserDirError, read_browser_dir};
pub use group_database::{GroupDatabaseError, GroupRow, read_group_database};
pub use profile::{FirefoxProfile, FirefoxProfiles, ListedProfiles, SkippedProfile};
pub use profile_groups::ProfileGroupsError;
pub use profiles_ini::{ProfilesIniError, parse_profiles_ini};
