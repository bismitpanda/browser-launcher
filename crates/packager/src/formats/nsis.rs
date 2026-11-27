use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::PROGRAM;

use crate::formats::{Format, Kind, PackagerError, Tools};
use crate::launcher::{LICENSE_FILE, LauncherFiles, VERSION, WINDOWS_ICON};
use crate::target::{Os, Target};
use crate::tools::{FILE_MODE, PROGRAM_MODE, ToolError, copy, fresh_dir, remove_dir, run, write};
use crate::windows::defines::defines;
use crate::windows::{NSIS_SCRIPT, program_name};

pub const FORMAT: Format = Format {
    kind: Kind::Nsis,
    os: Os::Windows,
    build,
};

fn stage(launcher: &LauncherFiles, target: &Target, into: &Path) -> Result<(), ToolError> {
    copy(
        &launcher.program,
        &into.join(program_name(target)),
        PROGRAM_MODE,
    )?;
    copy(&launcher.license(), &into.join(LICENSE_FILE), FILE_MODE)?;
    for (source, name) in launcher.notices() {
        copy(&source, &into.join(name), FILE_MODE)?;
    }
    copy(
        &launcher.windows_icon(),
        &into.join(WINDOWS_ICON),
        FILE_MODE,
    )
}

fn build(
    launcher: &LauncherFiles,
    target: &Target,
    _tools: &Tools,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let work = fresh_dir(&out.join(".nsis"))?;
    let staged = work.join("stage");
    stage(launcher, target, &staged)?;
    let script = work.join("installer.nsi");
    write(&script, NSIS_SCRIPT)?;
    let made = out.join(format!(
        "{PROGRAM}_{VERSION}_{}-setup.exe",
        target.arch.windows()
    ));
    let mut command = Command::new("makensis");
    command.args(["-V2", "-INPUTCHARSET", "UTF8"]);
    for (name, value) in defines(target, &staged, &launcher.license(), &made) {
        command.arg(format!("-D{name}={value}"));
    }
    run(command.arg(&script))?;
    remove_dir(&work)?;
    Ok(vec![made])
}
