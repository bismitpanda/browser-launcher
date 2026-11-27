use browser_launcher_core::window::Controls;

#[cfg(test)]
mod fixture;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod start;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod unix;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!("browser-launcher builds for Linux, macOS and Windows only");

#[cfg(target_os = "linux")]
pub use linux::{
    CONTROLS, LINKS_BY_CALLBACK, LauncherDirError, LinuxBrowsers as SystemBrowsers,
    LinuxDirectories as SystemDirectories, LinuxOpener as SystemOpener,
};
#[cfg(target_os = "macos")]
pub use macos::{
    CONTROLS, LINKS_BY_CALLBACK, LauncherDirError, MacosBrowsers as SystemBrowsers,
    MacosDirectories as SystemDirectories, MacosOpener as SystemOpener,
};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use unix::{UnixPrivacy as SystemPrivacy, UnixStarter as SystemStarter};
#[cfg(target_os = "windows")]
pub use windows::{
    CONTROLS, LINKS_BY_CALLBACK, LauncherDirError, WindowsBrowsers as SystemBrowsers,
    WindowsDirectories as SystemDirectories, WindowsOpener as SystemOpener,
    WindowsPrivacy as SystemPrivacy, WindowsStarter as SystemStarter,
};

#[must_use]
pub fn directories() -> SystemDirectories {
    SystemDirectories::read()
}

#[must_use]
pub fn installed_browsers() -> SystemBrowsers {
    SystemBrowsers::read()
}

#[must_use]
pub const fn controls() -> Controls {
    CONTROLS
}

#[must_use]
pub const fn links_by_callback() -> bool {
    LINKS_BY_CALLBACK
}

#[must_use]
pub const fn opener() -> SystemOpener {
    SystemOpener
}

#[must_use]
pub const fn privacy() -> SystemPrivacy {
    SystemPrivacy
}

#[must_use]
pub const fn starter() -> SystemStarter {
    SystemStarter
}
