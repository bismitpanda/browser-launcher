use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::{PRODUCT, PROGRAM};

use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{LauncherFiles, VERSION};
use crate::macos::bundle::{self, bundle, codesign};
use crate::target::{Os, Target};
use crate::tools::{DIR_MODE, build_into, fresh_dir, run, set_mode, symlink};

pub const FORMAT: Format = Format {
    kind: Kind::Dmg,
    target: Some(Os::Macos),
    builds_on: Some(Os::Macos),
};

pub type Options = bundle::Options;

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    options: &Options,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let made = out.join(format!("{PROGRAM}_{VERSION}_{}.dmg", target.arch));
    let work = out.join(".dmg");
    build_into(&made, &work, |staged| {
        let stage = fresh_dir(&work.join("stage"))?;
        bundle(launcher, options, &stage, &work)?;
        symlink("/Applications", &stage.join("Applications"))?;
        set_mode(&stage, DIR_MODE)?;
        run(Command::new("hdiutil")
            .args(["create", "-volname", PRODUCT, "-srcfolder"])
            .arg(&stage)
            .args(["-ov", "-format", "UDZO"])
            .arg(staged))?;
        if let Some(identity) = &options.sign_identity {
            codesign(staged, identity)?;
        }
        Ok::<(), PackagerError>(())
    })?;
    Ok(vec![made])
}
