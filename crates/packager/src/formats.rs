use std::fmt;
use std::path::{Path, PathBuf};

use clap::{Subcommand, ValueEnum};

use crate::clock::ClockError;
use crate::formats::deb::ar::ArError;
use crate::formats::msix::MsixError;
use crate::launcher::{LauncherError, LauncherFiles};
use crate::linux::elf::{ElfError, check_machine};
use crate::macos::MacosError;
use crate::tarball::TarballError;
use crate::target::{Os, Target, TargetError};
use crate::tools::{ToolError, io_error};
use crate::zipping::ZippingError;

pub mod appimage;
pub mod appzip;
pub mod archive;
pub mod deb;
pub mod dmg;
pub mod msix;
pub mod nsis;
pub mod pacman;
pub mod pkg;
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
    #[error("{format} packages a program for {packages}, and {triple} is a target for {target}")]
    WrongTarget {
        format: Kind,
        packages: Os,
        triple: String,
        target: Os,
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
    Clock(#[from] ClockError),
    #[error(transparent)]
    Elf(#[from] ElfError),
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error(transparent)]
    Tarball(#[from] TarballError),
    #[error(transparent)]
    Ar(#[from] ArError),
    #[error("the rpm cannot be built: {0}")]
    Rpm(#[from] ::rpm::Error),
    #[error(transparent)]
    Zipping(#[from] ZippingError),
    #[error(transparent)]
    Msix(#[from] MsixError),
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
    Archive,
    Dmg,
    AppZip,
    Pkg,
    Nsis,
    Msix,
}

impl Kind {
    #[must_use]
    pub const fn format(self) -> Format {
        match self {
            Self::Deb => deb::FORMAT,
            Self::Rpm => rpm::FORMAT,
            Self::Pacman => pacman::FORMAT,
            Self::AppImage => appimage::FORMAT,
            Self::Archive => archive::FORMAT,
            Self::Dmg => dmg::FORMAT,
            Self::AppZip => appzip::FORMAT,
            Self::Pkg => pkg::FORMAT,
            Self::Nsis => nsis::FORMAT,
            Self::Msix => msix::FORMAT,
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.to_possible_value()
            .map_or(Ok(()), |value| f.write_str(value.get_name()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub kind: Kind,
    pub target: Option<Os>,
    pub builds_on: Option<Os>,
}

#[derive(Debug, Clone, Subcommand)]
pub enum Bundle {
    #[doc = "A Debian package"]
    Deb(deb::Options),
    #[doc = "An RPM package"]
    Rpm(rpm::Options),
    #[doc = "An Arch Linux package"]
    Pacman(pacman::Options),
    #[command(name = "appimage")]
    #[doc = "An appimage, built with appimagetool on Linux"]
    AppImage(appimage::Options),
    #[doc = "The two programs alone, in a .tar.gz for Linux and macOS and a .zip for Windows"]
    Archive,
    #[doc = "A macOS disk image holding the app, built with hdiutil on macOS"]
    Dmg(dmg::Options),
    #[command(name = "appzip")]
    #[doc = "The macOS app in a zip archive, built on macOS"]
    AppZip(appzip::Options),
    #[doc = "A macOS installer package, built with pkgbuild on macOS"]
    Pkg(pkg::Options),
    #[doc = "A Windows installer, built with makensis on Windows"]
    Nsis(nsis::Options),
    #[doc = "A Windows MSIX package"]
    Msix(msix::Options),
}

impl Bundle {
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Deb(_) => Kind::Deb,
            Self::Rpm(_) => Kind::Rpm,
            Self::Pacman(_) => Kind::Pacman,
            Self::AppImage(_) => Kind::AppImage,
            Self::Archive => Kind::Archive,
            Self::Dmg(_) => Kind::Dmg,
            Self::AppZip(_) => Kind::AppZip,
            Self::Pkg(_) => Kind::Pkg,
            Self::Nsis(_) => Kind::Nsis,
            Self::Msix(_) => Kind::Msix,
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
            Self::Archive => archive::build(launcher, target, out),
            Self::Dmg(options) => dmg::build(launcher, target, options, out),
            Self::AppZip(options) => appzip::build(launcher, target, options, out),
            Self::Pkg(options) => pkg::build(launcher, target, options, out),
            Self::Nsis(options) => nsis::build(launcher, target, options, out),
            Self::Msix(options) => msix::build(launcher, target, options, out),
        }
    }
}

fn absolute(path: &Path) -> Result<PathBuf, PackagerError> {
    std::path::absolute(path).map_err(|source| PackagerError::NotAbsolute {
        path: path.to_owned(),
        source,
    })
}

pub fn check_platform(format: Format, here: Os) -> Result<(), PackagerError> {
    match format.builds_on {
        Some(builds_on) if builds_on != here => Err(PackagerError::WrongPlatform {
            format: format.kind,
            builds_on,
            here,
        }),
        _ => Ok(()),
    }
}

pub fn check_target(format: Format, triple: &str, target: &Target) -> Result<(), PackagerError> {
    match format.target {
        Some(packages) if packages != target.os => Err(PackagerError::WrongTarget {
            format: format.kind,
            packages,
            triple: triple.to_owned(),
            target: target.os,
        }),
        _ => Ok(()),
    }
}

pub fn package(
    launcher: &LauncherFiles,
    bundle: &Bundle,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let format = bundle.kind().format();
    check_platform(format, Os::running())?;
    let target = Target::parse(&launcher.target_triple)?;
    check_target(format, &launcher.target_triple, &target)?;
    let launcher = LauncherFiles {
        program: absolute(&launcher.program)?,
        cli_program: absolute(&launcher.cli_program)?,
        target_triple: launcher.target_triple.clone(),
        root: absolute(&launcher.root)?,
    };
    let out = absolute(out)?;
    launcher.check()?;
    if target.os == Os::Linux {
        for program in [&launcher.program, &launcher.cli_program] {
            check_machine(program, target.arch)?;
        }
    }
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
    fn each_format_is_typed_by_its_own_name() {
        assert_eq!(
            Kind::value_variants()
                .iter()
                .map(Kind::to_string)
                .collect::<Vec<_>>(),
            [
                "deb", "rpm", "pacman", "appimage", "archive", "dmg", "appzip", "pkg", "nsis",
                "msix"
            ]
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
            [
                "deb", "rpm", "pacman", "appimage", "archive", "dmg", "appzip", "pkg", "nsis",
                "msix"
            ]
        );
    }

    #[test]
    fn a_format_built_by_a_tool_builds_only_on_that_tools_system_and_the_rest_anywhere() {
        assert_eq!(
            Kind::value_variants()
                .iter()
                .map(|kind| (*kind, kind.format().builds_on))
                .collect::<Vec<_>>(),
            [
                (Kind::Deb, None),
                (Kind::Rpm, None),
                (Kind::Pacman, None),
                (Kind::AppImage, Some(Os::Linux)),
                (Kind::Archive, None),
                (Kind::Dmg, Some(Os::Macos)),
                (Kind::AppZip, Some(Os::Macos)),
                (Kind::Pkg, Some(Os::Macos)),
                (Kind::Nsis, Some(Os::Windows)),
                (Kind::Msix, None),
            ]
        );
    }

    #[test]
    fn each_format_packages_a_program_of_its_own_system_and_the_archive_any() {
        assert_eq!(
            Kind::value_variants()
                .iter()
                .map(|kind| (*kind, kind.format().target))
                .collect::<Vec<_>>(),
            [
                (Kind::Deb, Some(Os::Linux)),
                (Kind::Rpm, Some(Os::Linux)),
                (Kind::Pacman, Some(Os::Linux)),
                (Kind::AppImage, Some(Os::Linux)),
                (Kind::Archive, None),
                (Kind::Dmg, Some(Os::Macos)),
                (Kind::AppZip, Some(Os::Macos)),
                (Kind::Pkg, Some(Os::Macos)),
                (Kind::Nsis, Some(Os::Windows)),
                (Kind::Msix, Some(Os::Windows)),
            ]
        );
    }

    #[test]
    fn a_format_tied_to_a_tool_is_refused_on_another_system() {
        let refused = check_platform(Kind::Pkg.format(), Os::Linux);
        assert_eq!(
            refused.unwrap_err().to_string(),
            "pkg is built on macos, not linux"
        );
    }

    #[test]
    fn a_format_built_by_the_packager_is_taken_on_every_system() {
        for here in [Os::Linux, Os::Macos, Os::Windows] {
            assert!(check_platform(Kind::Msix.format(), here).is_ok());
        }
    }

    #[test]
    fn a_program_for_another_system_than_the_format_packages_is_refused() {
        let target = Target::parse("x86_64-pc-windows-msvc").unwrap();
        let refused = check_target(Kind::Deb.format(), "x86_64-pc-windows-msvc", &target);
        assert_eq!(
            refused.unwrap_err().to_string(),
            "deb packages a program for linux, and x86_64-pc-windows-msvc is a target for windows"
        );
    }

    #[test]
    fn the_archive_takes_a_program_of_any_system() {
        for triple in [
            "x86_64-unknown-linux-gnu",
            "aarch64-apple-darwin",
            "x86_64-pc-windows-msvc",
        ] {
            let target = Target::parse(triple).unwrap();
            assert!(check_target(Kind::Archive.format(), triple, &target).is_ok());
        }
    }
}
