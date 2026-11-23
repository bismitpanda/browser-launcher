mod entry;
mod known;

pub use entry::{
    BrowserEntry, Family, LaunchArguments, Linux, LinuxBase, Location, Macos, MacosBase, Native,
    Package, ProfileSelector, Sandbox, Windows, WindowsBase,
};
pub use known::{
    browser, browser_at, browser_for_bundle_id, browser_for_desktop_id,
    browser_for_windows_executable_name, browsers,
};
