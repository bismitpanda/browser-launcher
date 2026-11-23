mod browser_dir;
mod profile;
mod profiles_ini;

pub use browser_dir::{BrowserDirError, read_browser_dir};
pub use profile::FirefoxProfile;
pub use profiles_ini::{ProfilesIniError, parse_profiles_ini};
