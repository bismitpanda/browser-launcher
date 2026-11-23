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
    LauncherDirError, LinuxBrowsers as SystemBrowsers, LinuxDirectories as SystemDirectories,
};
#[cfg(target_os = "macos")]
pub use macos::{
    LauncherDirError, MacosBrowsers as SystemBrowsers, MacosDirectories as SystemDirectories,
};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use unix::UnixStarter as SystemStarter;
#[cfg(target_os = "windows")]
pub use windows::{
    LauncherDirError, WindowsBrowsers as SystemBrowsers, WindowsDirectories as SystemDirectories,
    WindowsStarter as SystemStarter,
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
pub const fn starter() -> SystemStarter {
    SystemStarter
}
