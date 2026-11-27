use std::fmt;
use std::path::{Path, PathBuf};

use clap::ValueEnum;

use crate::launcher::{LauncherError, LauncherFiles};
use crate::macos::MacosError;
use crate::target::{Os, Target, TargetError};
use crate::tools::{ToolError, io_error};

pub mod app;
pub mod appimage;
pub mod deb;
pub mod dmg;
pub mod nsis;
pub mod pacman;
pub mod rpm;

use appimage::{AppImageError, AppImageTools};

#[derive(Debug, thiserror::Error)]
pub enum PackagerError {
    #[error("{format} is built on {builds_on}, not {here}")]
    WrongPlatform {
        format: Kind,
        builds_on: Os,
        here: Os,
    },
    #[error("the appimage format needs --appimagetool and --appimage-runtime")]
    AppImageToolsMissing,
    #[error("{path} cannot be made absolute against the current folder: {source}")]
    NotAbsolute {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Launcher(#[from] LauncherError),
    #[error(transparent)]
    Target(#[from] TargetError),
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error(transparent)]
    AppImage(#[from] AppImageError),
    #[error(transparent)]
    Macos(#[from] MacosError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, ValueEnum)]
#[value(rename_all = "lower")]
pub enum Kind {
    Deb,
    Rpm,
    Pacman,
    AppImage,
    App,
    Dmg,
    Nsis,
}

impl Kind {
    #[must_use]
    pub const fn format(self) -> Format {
        match self {
            Self::Deb => deb::FORMAT,
            Self::Rpm => rpm::FORMAT,
            Self::Pacman => pacman::FORMAT,
            Self::AppImage => appimage::FORMAT,
            Self::App => app::FORMAT,
            Self::Dmg => dmg::FORMAT,
            Self::Nsis => nsis::FORMAT,
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.to_possible_value()
            .map_or(Ok(()), |value| f.write_str(value.get_name()))
    }
}

pub type Build = fn(&LauncherFiles, &Target, &Tools, &Path) -> Result<Vec<PathBuf>, PackagerError>;

#[derive(Clone, Copy)]
pub struct Format {
    pub kind: Kind,
    pub os: Os,
    pub build: Build,
}

#[derive(Debug, Clone, Default)]
pub struct Tools {
    pub appimage: Option<AppImageTools>,
}

fn plan(kinds: &[Kind]) -> Vec<Kind> {
    let mut planned: Vec<Kind> = kinds.to_vec();
    planned.sort_unstable();
    planned.dedup();
    if planned.contains(&Kind::Dmg) {
        planned.retain(|kind| *kind != Kind::App);
    }
    planned
}

fn absolute(path: &Path) -> Result<PathBuf, PackagerError> {
    std::path::absolute(path).map_err(|source| PackagerError::NotAbsolute {
        path: path.to_owned(),
        source,
    })
}

pub fn package(
    launcher: &LauncherFiles,
    kinds: &[Kind],
    tools: &Tools,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let here = Os::running();
    if let Some(format) = kinds
        .iter()
        .map(|kind| kind.format())
        .find(|format| format.os != here)
    {
        return Err(PackagerError::WrongPlatform {
            format: format.kind,
            builds_on: format.os,
            here,
        });
    }
    let launcher = LauncherFiles {
        program: absolute(&launcher.program)?,
        target_triple: launcher.target_triple.clone(),
        root: absolute(&launcher.root)?,
    };
    let out = absolute(out)?;
    launcher.check()?;
    let target = Target::parse(&launcher.target_triple)?;
    std::fs::create_dir_all(&out).map_err(io_error(&out))?;
    let mut made = Vec::new();
    for kind in plan(kinds) {
        made.extend((kind.format().build)(&launcher, &target, tools, &out)?);
    }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn a_plan_builds_each_format_once_and_the_app_once(kinds in prop::collection::vec(prop::sample::select(Kind::value_variants().to_vec()), 0..12)) {
            let planned = plan(&kinds);
            let mut unique = planned.clone();
            unique.dedup();
            prop_assert_eq!(&unique, &planned);
            prop_assert!(!(planned.contains(&Kind::App) && planned.contains(&Kind::Dmg)));
            for kind in &kinds {
                prop_assert!(planned.contains(kind) || (*kind == Kind::App && planned.contains(&Kind::Dmg)));
            }
            for kind in &planned {
                prop_assert!(kinds.contains(kind));
            }
        }
    }

    #[test]
    fn every_kind_the_command_line_knows_maps_to_the_format_of_that_kind() {
        for kind in Kind::value_variants() {
            assert_eq!(kind.format().kind, *kind);
        }
    }

    #[test]
    fn each_format_is_typed_by_the_name_it_has_always_had() {
        assert_eq!(
            Kind::value_variants()
                .iter()
                .map(Kind::to_string)
                .collect::<Vec<_>>(),
            ["deb", "rpm", "pacman", "appimage", "app", "dmg", "nsis"]
        );
    }

    #[test]
    fn each_format_builds_on_its_own_system() {
        assert_eq!(
            Kind::value_variants()
                .iter()
                .map(|kind| (*kind, kind.format().os))
                .collect::<Vec<_>>(),
            [
                (Kind::Deb, Os::Linux),
                (Kind::Rpm, Os::Linux),
                (Kind::Pacman, Os::Linux),
                (Kind::AppImage, Os::Linux),
                (Kind::App, Os::Macos),
                (Kind::Dmg, Os::Macos),
                (Kind::Nsis, Os::Windows),
            ]
        );
    }
}
