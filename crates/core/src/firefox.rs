mod account;
mod browser_dir;
mod colour;
mod group_database;
mod picture;
mod profile;
mod profile_groups;
mod profiles_ini;

pub use account::signed_in_address;
pub(crate) use browser_dir::read_listed_profiles;
pub use browser_dir::{BrowserDirError, PROFILES_INI_FILE, read_browser_dir};
pub use colour::css_colour;
pub use group_database::{GroupDatabaseError, GroupRow, read_group_database};
pub use picture::{STANDARD_AVATARS, resolve_picture};
pub use profile::{FirefoxProfile, FirefoxProfiles, ListedProfiles, SkippedProfile};
pub use profile_groups::ProfileGroupsError;
pub use profiles_ini::{ProfilesIniError, parse_profiles_ini};
