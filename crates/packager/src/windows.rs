use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::{PRODUCT, PROGRAM, WINDOWS_CLASS, WINDOWS_CLIENT};

use crate::app::{AppFiles, LICENSE_FILE, NOTICES, PUBLISHER, SUMMARY, VERSION};
use crate::ico::{ICO_SIZES, ico};
use crate::layout::{FILE_MODE, PROGRAM_MODE};
use crate::target::Target;
use crate::tools::{ToolError, copy, fresh_dir, io_error, remove_dir, run, write};

const NSIS_SCRIPT: &str = include_str!("../windows/installer.nsi");
const ICON: &str = "browser-launcher.ico";

fn program_name(target: &Target) -> String {
    format!("{PROGRAM}{}", target.exe())
}

fn stage(app: &AppFiles, target: &Target, into: &Path) -> Result<(), ToolError> {
    copy(&app.program, &into.join(program_name(target)), PROGRAM_MODE)?;
    copy(&app.license(), &into.join(LICENSE_FILE), FILE_MODE)?;
    for (source, name) in app.notices() {
        copy(&source, &into.join(name), FILE_MODE)?;
    }
    let mut images = Vec::new();
    for size in ICO_SIZES {
        let path = app.icon(size);
        images.push((size, std::fs::read(&path).map_err(io_error(&path))?));
    }
    write(&into.join(ICON), ico(&images))
}

fn defines(
    target: &Target,
    stage: &Path,
    license: &Path,
    out_file: &Path,
) -> Vec<(String, String)> {
    [
        ("PRODUCT", PRODUCT.to_owned()),
        ("PROGRAM", program_name(target)),
        ("CLIENT", WINDOWS_CLIENT.to_owned()),
        ("CLASS", WINDOWS_CLASS.to_owned()),
        ("VERSION", VERSION.to_owned()),
        ("PUBLISHER", PUBLISHER.to_owned()),
        ("SUMMARY", SUMMARY.to_owned()),
        ("ICON", ICON.to_owned()),
        ("LICENSE_NAME", LICENSE_FILE.to_owned()),
        ("STAGE", stage.to_string_lossy().into_owned()),
        ("LICENSE_FILE", license.to_string_lossy().into_owned()),
        ("OUTFILE", out_file.to_string_lossy().into_owned()),
    ]
    .into_iter()
    .chain(
        NOTICES
            .iter()
            .map(|notice| (notice.define, notice.file.to_owned())),
    )
    .map(|(name, value)| (name.to_owned(), value))
    .collect()
}

pub fn build_nsis(app: &AppFiles, target: &Target, out: &Path) -> Result<PathBuf, ToolError> {
    let work = fresh_dir(&out.join(".nsis"))?;
    let staged = work.join("stage");
    stage(app, target, &staged)?;
    let script = work.join("installer.nsi");
    write(&script, NSIS_SCRIPT)?;
    let made = out.join(format!(
        "{PROGRAM}_{VERSION}_{}-setup.exe",
        target.windows_arch()
    ));
    let mut command = Command::new("makensis");
    command.args(["-V2", "-INPUTCHARSET", "UTF8"]);
    for (name, value) in defines(target, &staged, &app.license(), &made) {
        command.arg(format!("-D{name}={value}"));
    }
    run(command.arg(&script))?;
    remove_dir(&work)?;
    Ok(made)
}

#[cfg(test)]
mod tests;
