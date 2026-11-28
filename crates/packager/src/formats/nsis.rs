use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::PROGRAM;

use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{LICENSE_FILE, LauncherFiles, ProjectUrl, URL, VERSION, WINDOWS_ICON};
use crate::target::{Os, Target};
use crate::tools::{FILE_MODE, PROGRAM_MODE, ToolError, build_into, copy, run, write};
use crate::windows::defines::defines;
use crate::windows::{NSIS_SCRIPT, cli_program_name, program_name};

pub const FORMAT: Format = Format {
    kind: Kind::Nsis,
    target: Some(Os::Windows),
    builds_on: Some(Os::Windows),
};

#[derive(Debug, Clone, clap::Args)]
pub struct Options {
    #[arg(long, value_name = "URL", default_value = URL)]
    #[doc = "The project's web address, starting with http:// or https://, shown in the installed program's entry"]
    pub url: ProjectUrl,
    #[arg(long, value_name = "COMMAND")]
    #[doc = "A command that signs a file named by %1, run on the installer and its uninstaller; when not given, neither is signed"]
    pub sign_command: Option<String>,
}

fn stage(launcher: &LauncherFiles, target: &Target, into: &Path) -> Result<(), ToolError> {
    copy(
        &launcher.program,
        &into.join(program_name(target)),
        PROGRAM_MODE,
    )?;
    copy(
        &launcher.cli_program,
        &into.join(cli_program_name(target)),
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

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    options: &Options,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let made = out.join(format!(
        "{PROGRAM}_{VERSION}_{}-setup.exe",
        target.arch.windows()
    ));
    let work = out.join(".nsis");
    build_into(&made, &work, |installer| {
        let staged = work.join("stage");
        stage(launcher, target, &staged)?;
        let script = work.join("installer.nsi");
        write(&script, NSIS_SCRIPT)?;
        let mut command = Command::new("makensis");
        command.args(["-V2", "-INPUTCHARSET", "UTF8"]);
        for (name, value) in defines(target, &staged, &launcher.license(), installer, options) {
            command.arg(format!("-D{name}={value}"));
        }
        run(command.arg(&script))
    })?;
    Ok(vec![made])
}
