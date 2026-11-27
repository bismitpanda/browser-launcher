use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::{PRODUCT, PROGRAM};

use crate::formats::{Format, Kind, PackagerError, app};
use crate::launcher::{LauncherFiles, VERSION};
use crate::target::{Os, Target};
use crate::tools::{ToolError, fresh_dir, remove_dir, run, symlink};

pub const FORMAT: Format = Format {
    kind: Kind::Dmg,
    os: Os::Macos,
};

pub type Options = app::Options;

fn disk_image(bundle: &Path, target: &Target, out: &Path) -> Result<PathBuf, ToolError> {
    let work = fresh_dir(&out.join(".dmg"))?;
    run(Command::new("ditto")
        .arg(bundle)
        .arg(work.join(format!("{PRODUCT}.app"))))?;
    symlink("/Applications", &work.join("Applications"))?;
    let made = out.join(format!("{PROGRAM}_{VERSION}_{}.dmg", target.arch));
    run(Command::new("hdiutil")
        .args(["create", "-volname", PRODUCT, "-srcfolder"])
        .arg(&work)
        .args(["-ov", "-format", "UDZO"])
        .arg(&made))?;
    remove_dir(&work)?;
    Ok(made)
}

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    options: &Options,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let bundle = app::bundle(launcher, options, out)?;
    let dmg = disk_image(&bundle, target, out)?;
    if let Some(identity) = &options.sign_identity {
        app::codesign(&dmg, identity)?;
    }
    Ok(vec![bundle, dmg])
}
