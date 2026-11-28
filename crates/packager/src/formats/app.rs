use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::{CLI_PROGRAM, PRODUCT, PROGRAM};

use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{LICENSE_FILE, LauncherFiles};
use crate::macos::MacosError;
use crate::macos::iconset::icns;
use crate::macos::plist::info_plist;
use crate::macos::version::{MacosVersion, minimum_needed};
use crate::target::Os;
use crate::tools::{
    FILE_MODE, PROGRAM_MODE, ToolError, copy, fresh_dir, io_error, remove_dir, run, write,
};

pub const FORMAT: Format = Format {
    kind: Kind::App,
    os: Os::Macos,
};

const AD_HOC: &str = "-";

#[derive(Debug, Clone, clap::Args)]
pub struct Options {
    #[arg(long, value_name = "VERSION")]
    #[doc = "The oldest macOS the app runs on, such as 11.0; read from the program when not given"]
    pub minimum_system_version: Option<MacosVersion>,
    #[arg(long, value_name = "IDENTITY")]
    #[doc = "The signing identity in the keychain that signs the app, and the disk image of dmg; when not given, the app is signed ad hoc and the disk image is not signed"]
    pub sign_identity: Option<String>,
}

pub fn codesign(path: &Path, identity: &str) -> Result<(), ToolError> {
    run(Command::new("codesign")
        .args(["--force", "--sign", identity])
        .arg(path))
}

fn minimum(launcher: &LauncherFiles, options: &Options) -> Result<MacosVersion, MacosError> {
    match &options.minimum_system_version {
        Some(version) => Ok(version.clone()),
        None => minimum_needed(&launcher.program)?
            .ok_or_else(|| MacosError::NoMinimumVersion(launcher.program.clone())),
    }
}

pub fn bundle(
    launcher: &LauncherFiles,
    options: &Options,
    out: &Path,
) -> Result<PathBuf, MacosError> {
    let minimum = minimum(launcher, options)?;
    let work = fresh_dir(&out.join(".app"))?;
    let bundle = out.join(format!("{PRODUCT}.app"));
    if bundle.exists() {
        std::fs::remove_dir_all(&bundle).map_err(io_error(&bundle))?;
    }
    let contents = bundle.join("Contents");
    let resources = contents.join("Resources");
    let identity = options.sign_identity.as_deref().unwrap_or(AD_HOC);
    copy(
        &launcher.program,
        &contents.join("MacOS").join(PROGRAM),
        PROGRAM_MODE,
    )?;
    let cli = contents.join("MacOS").join(CLI_PROGRAM);
    copy(&launcher.cli_program, &cli, PROGRAM_MODE)?;
    codesign(&cli, identity)?;
    copy(
        &launcher.license(),
        &resources.join(LICENSE_FILE),
        FILE_MODE,
    )?;
    for (source, name) in launcher.notices() {
        copy(&source, &resources.join(name), FILE_MODE)?;
    }
    icns(launcher, &work, &resources.join(format!("{PROGRAM}.icns")))?;
    let info = contents.join("Info.plist");
    info_plist(&minimum)
        .to_file_xml(&info)
        .map_err(|source| MacosError::InfoPlist { path: info, source })?;
    write(&contents.join("PkgInfo"), "APPL????")?;
    codesign(&bundle, identity)?;
    remove_dir(&work)?;
    Ok(bundle)
}

pub fn build(
    launcher: &LauncherFiles,
    options: &Options,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    Ok(vec![bundle(launcher, options, out)?])
}
