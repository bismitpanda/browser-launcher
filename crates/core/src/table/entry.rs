use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Chromium,
    Firefox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinuxBase {
    Home,
    XdgConfigHome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MacosBase {
    Home,
    Applications,
    ApplicationSupport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowsBase {
    LocalAppData,
    RoamingAppData,
    ProgramFiles,
    ProgramFilesX86,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Location<Base> {
    pub base: Base,
    pub relative: &'static [&'static str],
}

impl<Base: Copy> Location<Base> {
    pub fn path(&self, base_path: impl FnOnce(Base) -> Option<PathBuf>) -> Option<PathBuf> {
        let mut path = base_path(self.base)?;
        path.extend(self.relative);
        Some(path)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Linux {
    pub data_dirs: &'static [Location<LinuxBase>],
    pub executables: &'static [&'static str],
    pub desktop_ids: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Macos {
    pub data_dirs: &'static [Location<MacosBase>],
    pub executables: &'static [Location<MacosBase>],
    pub bundle_ids: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Windows {
    pub data_dirs: &'static [Location<WindowsBase>],
    pub executables: &'static [Location<WindowsBase>],
    pub executable_name: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileSelector {
    Joined { prefix: &'static str },
    Separate { flag: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchArguments {
    pub profile: ProfileSelector,
    pub private_window: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrowserEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub family: Family,
    pub launch: LaunchArguments,
    pub linux: Linux,
    pub macos: Macos,
    pub windows: Windows,
}
