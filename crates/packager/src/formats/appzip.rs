use std::path::{Path, PathBuf};

use browser_launcher_core::identity::PROGRAM;

use crate::clock::build_time;
use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{LauncherFiles, VERSION};
use crate::macos::bundle::{self, bundle};
use crate::target::{Os, Target};
use crate::tools::{build_into, fresh_dir};
use crate::zipping::zip_folder;

pub const FORMAT: Format = Format {
    kind: Kind::AppZip,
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
    let made = out.join(format!("{PROGRAM}_{VERSION}_{}.app.zip", target.arch));
    let work = out.join(".appzip");
    build_into(&made, &work, |staged| {
        let mtime = build_time()?;
        let stage = fresh_dir(&work.join("stage"))?;
        let app = bundle(launcher, options, &stage, &work)?;
        zip_folder(&app, staged, mtime)?;
        Ok::<(), PackagerError>(())
    })?;
    Ok(vec![made])
}
