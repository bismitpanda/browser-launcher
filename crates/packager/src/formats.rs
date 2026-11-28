use std::fmt;
use std::path::{Path, PathBuf};

use clap::{Subcommand, ValueEnum};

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

use appimage::AppImageError;

#[derive(Debug, thiserror::Error)]
pub enum PackagerError {
    #[error("{format} is built on {builds_on}, not {here}")]
    WrongPlatform {
        format: Kind,
        builds_on: Os,
        here: Os,
    },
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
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

#[derive(Clone, Copy)]
pub struct Format {
    pub kind: Kind,
    pub os: Os,
}

#[derive(Debug, Clone, Subcommand)]
pub enum Bundle {
    #[doc = "A Debian package, built with dpkg-deb"]
    Deb(deb::Options),
    #[doc = "An RPM package, built with rpmbuild"]
    Rpm(rpm::Options),
    #[doc = "An Arch Linux package, built with makepkg"]
    Pacman(pacman::Options),
    #[command(name = "appimage")]
    #[doc = "An appimage, built with appimagetool"]
    AppImage(appimage::Options),
    #[doc = "A macOS app"]
    App(app::Options),
    #[doc = "A macOS disk image holding the app, which it builds too"]
    Dmg(dmg::Options),
    #[doc = "A Windows installer, built with makensis"]
    Nsis(nsis::Options),
}

impl Bundle {
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Deb(_) => Kind::Deb,
            Self::Rpm(_) => Kind::Rpm,
            Self::Pacman(_) => Kind::Pacman,
            Self::AppImage(_) => Kind::AppImage,
            Self::App(_) => Kind::App,
            Self::Dmg(_) => Kind::Dmg,
            Self::Nsis(_) => Kind::Nsis,
        }
    }

    fn build(
        &self,
        launcher: &LauncherFiles,
        target: &Target,
        out: &Path,
    ) -> Result<Vec<PathBuf>, PackagerError> {
        match self {
            Self::Deb(options) => deb::build(launcher, target, options, out),
            Self::Rpm(options) => rpm::build(launcher, target, options, out),
            Self::Pacman(options) => pacman::build(launcher, target, options, out),
            Self::AppImage(options) => appimage::build(launcher, target, options, out),
            Self::App(options) => app::build(launcher, options, out),
            Self::Dmg(options) => dmg::build(launcher, target, options, out),
            Self::Nsis(options) => nsis::build(launcher, target, options, out),
        }
    }
}

fn absolute(path: &Path) -> Result<PathBuf, PackagerError> {
    std::path::absolute(path).map_err(|source| PackagerError::NotAbsolute {
        path: path.to_owned(),
        source,
    })
}

pub fn package(
    launcher: &LauncherFiles,
    bundle: &Bundle,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let format = bundle.kind().format();
    let here = Os::running();
    if format.os != here {
        return Err(PackagerError::WrongPlatform {
            format: format.kind,
            builds_on: format.os,
            here,
        });
    }
    let launcher = LauncherFiles {
        program: absolute(&launcher.program)?,
        cli_program: absolute(&launcher.cli_program)?,
        target_triple: launcher.target_triple.clone(),
        root: absolute(&launcher.root)?,
    };
    let out = absolute(out)?;
    launcher.check()?;
    let target = Target::parse(&launcher.target_triple)?;
    std::fs::create_dir_all(&out).map_err(io_error(&out))?;
    bundle.build(&launcher, &target, &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_maps_to_the_format_of_that_kind() {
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
    fn each_format_is_a_subcommand_of_bundle_by_its_name() {
        let bundle = Bundle::augment_subcommands(clap::Command::new("bundle"));
        assert_eq!(
            bundle
                .get_subcommands()
                .map(|format| format.get_name().to_owned())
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
