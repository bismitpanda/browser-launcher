use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Chromium,
    Firefox,
}

impl Family {
    #[must_use]
    pub const fn launch_arguments(self) -> LaunchArguments {
        match self {
            Self::Chromium => LaunchArguments {
                profile: ProfileSelector::Joined {
                    prefix: "--profile-directory=",
                },
                private_window: "--incognito",
            },
            Self::Firefox => LaunchArguments {
                profile: ProfileSelector::Separate { flag: "--profile" },
                private_window: "--private-window",
            },
        }
    }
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
    pub native: Native,
    pub packages: &'static [Package],
}

impl Linux {
    pub fn desktop_ids(&self) -> impl Iterator<Item = &'static str> + use<> {
        self.native
            .desktop_ids
            .iter()
            .copied()
            .chain(self.packages.iter().map(|package| package.desktop_id))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Native {
    pub data_dirs: &'static [Location<LinuxBase>],
    pub executables: &'static [&'static str],
    pub desktop_ids: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sandbox {
    Flatpak,
    Snap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Package {
    pub sandbox: Sandbox,
    pub desktop_id: &'static str,
    pub data_dir: Option<Location<LinuxBase>>,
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
