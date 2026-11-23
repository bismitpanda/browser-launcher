mod entry;
mod known;

pub use entry::{
    BrowserEntry, Family, LaunchArguments, Linux, LinuxBase, Location, Macos, MacosBase,
    ProfileSelector, Windows, WindowsBase,
};
pub use known::{browser, browser_for_bundle_id, browser_for_desktop_id, browsers};
