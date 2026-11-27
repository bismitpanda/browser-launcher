use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::{PRODUCT, PROGRAM};

use crate::formats::{Format, Kind, PackagerError, Tools};
use crate::launcher::{LICENSE_FILE, LauncherFiles};
use crate::macos::MacosError;
use crate::macos::iconset::icns;
use crate::macos::plist::info_plist;
use crate::target::{Os, Target};
use crate::tools::{
    FILE_MODE, PROGRAM_MODE, ToolError, copy, fresh_dir, io_error, remove_dir, run, write,
};

pub const FORMAT: Format = Format {
    kind: Kind::App,
    os: Os::Macos,
    build,
};

fn codesign(path: &Path) -> Result<(), ToolError> {
    run(Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(path))
}

pub fn bundle(launcher: &LauncherFiles, out: &Path) -> Result<PathBuf, MacosError> {
    let work = fresh_dir(&out.join(".app"))?;
    let bundle = out.join(format!("{PRODUCT}.app"));
    if bundle.exists() {
        std::fs::remove_dir_all(&bundle).map_err(io_error(&bundle))?;
    }
    let contents = bundle.join("Contents");
    let resources = contents.join("Resources");
    copy(
        &launcher.program,
        &contents.join("MacOS").join(PROGRAM),
        PROGRAM_MODE,
    )?;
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
    info_plist()
        .to_file_xml(&info)
        .map_err(|source| MacosError::InfoPlist { path: info, source })?;
    write(&contents.join("PkgInfo"), "APPL????")?;
    codesign(&bundle)?;
    remove_dir(&work)?;
    Ok(bundle)
}

fn build(
    launcher: &LauncherFiles,
    _target: &Target,
    _tools: &Tools,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    Ok(vec![bundle(launcher, out)?])
}
