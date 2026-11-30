use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::{CLI_PROGRAM, PRODUCT, PROGRAM};

use crate::launcher::{LICENSE_FILE, LauncherFiles};
use crate::macos::MacosError;
use crate::macos::iconset::icns;
use crate::macos::plist::info_plist;
use crate::macos::version::{MacosVersion, minimum_needed};
use crate::tools::{
    FILE_MODE, PROGRAM_MODE, ToolError, copy, fresh_dir, remove_dir, run, set_dir_modes, set_mode,
    write,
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

#[must_use]
pub fn bundle_name() -> String {
    format!("{PRODUCT}.app")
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
    into: &Path,
    work: &Path,
) -> Result<PathBuf, MacosError> {
    let minimum = minimum(launcher, options)?;
    let icons = fresh_dir(&work.join("icons"))?;
    let bundle = into.join(bundle_name());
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
    icns(launcher, &icons, &resources.join(format!("{PROGRAM}.icns")))?;
    let property_list = contents.join("Info.plist");
    info_plist(&minimum)
        .to_file_xml(&property_list)
        .map_err(|source| MacosError::InfoPlist {
            path: property_list.clone(),
            source,
        })?;
    set_mode(&property_list, FILE_MODE)?;
    let package_info = contents.join("PkgInfo");
    write(&package_info, "APPL????")?;
    set_mode(&package_info, FILE_MODE)?;
    codesign(&bundle, identity)?;
    set_mode(
        &contents.join("_CodeSignature").join("CodeResources"),
        FILE_MODE,
    )?;
    set_dir_modes(&bundle)?;
    remove_dir(&icons)?;
    Ok(bundle)
}
