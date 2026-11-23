use std::path::{Path, PathBuf};

use crate::app::{AppError, AppFiles};
use crate::appimage::{AppImageError, AppImageTools, build_appimage};
use crate::deb::build_deb;
use crate::macos::MacosError;
use crate::pacman::build_pacman;
use crate::rpm_package::build_rpm;
use crate::target::{Target, TargetError};
use crate::tools::{ToolError, io_error};

#[derive(Debug, thiserror::Error)]
pub enum PackagerError {
    #[error("unknown format {0}; the formats are deb, rpm, pacman, appimage, app, dmg and nsis")]
    UnknownFormat(String),
    #[error("{format} is built on {builds_on}, not {here}")]
    WrongPlatform {
        format: &'static str,
        builds_on: &'static str,
        here: &'static str,
    },
    #[error("the appimage format needs --appimagetool and --appimage-runtime")]
    AppImageToolsMissing,
    #[error("{path} cannot be made absolute against the current folder: {source}")]
    NotAbsolute {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    App(#[from] AppError),
    #[error(transparent)]
    Target(#[from] TargetError),
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error(transparent)]
    AppImage(#[from] AppImageError),
    #[error(transparent)]
    Macos(#[from] MacosError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Format {
    Deb,
    Rpm,
    Pacman,
    AppImage,
    App,
    Dmg,
    Nsis,
}

impl Format {
    pub const ALL: [Self; 7] = [
        Self::Deb,
        Self::Rpm,
        Self::Pacman,
        Self::AppImage,
        Self::App,
        Self::Dmg,
        Self::Nsis,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Deb => "deb",
            Self::Rpm => "rpm",
            Self::Pacman => "pacman",
            Self::AppImage => "appimage",
            Self::App => "app",
            Self::Dmg => "dmg",
            Self::Nsis => "nsis",
        }
    }

    #[must_use]
    pub const fn builds_on(self) -> &'static str {
        match self {
            Self::Deb | Self::Rpm | Self::Pacman | Self::AppImage => "linux",
            Self::App | Self::Dmg => "macos",
            Self::Nsis => "windows",
        }
    }

    pub fn parse(name: &str) -> Result<Self, PackagerError> {
        Self::ALL
            .into_iter()
            .find(|format| format.name() == name)
            .ok_or_else(|| PackagerError::UnknownFormat(name.to_owned()))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Tools {
    pub appimage: Option<AppImageTools>,
}

fn build_one(
    format: Format,
    app: &AppFiles,
    target: &Target,
    tools: &Tools,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    Ok(match format {
        Format::Deb => vec![build_deb(app, target, out)?],
        Format::Rpm => vec![build_rpm(app, target, out)?],
        Format::Pacman => vec![build_pacman(app, target, out)?],
        Format::AppImage => {
            let tools = tools
                .appimage
                .as_ref()
                .ok_or(PackagerError::AppImageToolsMissing)?;
            vec![build_appimage(app, target, tools, out)?]
        }
        Format::Nsis => vec![crate::windows::build_nsis(app, target, out)?],
        Format::App => vec![crate::macos::build_app(app, out)?],
        Format::Dmg => {
            let bundle = crate::macos::build_app(app, out)?;
            let dmg = crate::macos::build_dmg(&bundle, target, out)?;
            vec![bundle, dmg]
        }
    })
}

fn plan(formats: &[Format]) -> Vec<Format> {
    let mut planned: Vec<Format> = formats.to_vec();
    planned.sort_unstable();
    planned.dedup();
    if planned.contains(&Format::Dmg) {
        planned.retain(|format| *format != Format::App);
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
    app: &AppFiles,
    formats: &[Format],
    tools: &Tools,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let here = std::env::consts::OS;
    if let Some(format) = formats.iter().find(|format| format.builds_on() != here) {
        return Err(PackagerError::WrongPlatform {
            format: format.name(),
            builds_on: format.builds_on(),
            here,
        });
    }
    let app = AppFiles {
        program: absolute(&app.program)?,
        target_triple: app.target_triple.clone(),
        root: absolute(&app.root)?,
    };
    let out = absolute(out)?;
    app.check()?;
    let target = Target::parse(&app.target_triple)?;
    std::fs::create_dir_all(&out).map_err(io_error(&out))?;
    let mut made = Vec::new();
    for format in plan(formats) {
        made.extend(build_one(format, &app, &target, tools, &out)?);
    }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn a_format_reads_back_from_its_name(format in prop::sample::select(Format::ALL.to_vec())) {
            prop_assert_eq!(Format::parse(format.name()).unwrap(), format);
        }

        #[test]
        fn a_plan_builds_each_format_once_and_the_app_once(formats in prop::collection::vec(prop::sample::select(Format::ALL.to_vec()), 0..12)) {
            let planned = plan(&formats);
            let mut unique = planned.clone();
            unique.dedup();
            prop_assert_eq!(&unique, &planned);
            prop_assert!(!(planned.contains(&Format::App) && planned.contains(&Format::Dmg)));
            for format in &formats {
                prop_assert!(planned.contains(format) || (*format == Format::App && planned.contains(&Format::Dmg)));
            }
            for format in &planned {
                prop_assert!(formats.contains(format));
            }
        }
    }

    #[test]
    fn the_format_names_are_the_ones_the_workflow_passes() {
        assert_eq!(
            Format::ALL.map(Format::name),
            ["deb", "rpm", "pacman", "appimage", "app", "dmg", "nsis"]
        );
    }

    #[test]
    fn each_format_builds_on_its_own_system() {
        assert_eq!(
            Format::ALL.map(Format::builds_on),
            [
                "linux", "linux", "linux", "linux", "macos", "macos", "windows"
            ]
        );
    }

    #[test]
    fn an_unknown_format_is_refused() {
        assert!(
            matches!(Format::parse("msi"), Err(PackagerError::UnknownFormat(name)) if name == "msi")
        );
    }
}
