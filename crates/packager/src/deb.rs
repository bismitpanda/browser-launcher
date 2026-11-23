use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::PROGRAM;

use crate::app::{AppFiles, DESCRIPTION, PUBLISHER, SUMMARY, VERSION};
use crate::layout::{stage_linux, tree_size};
use crate::linux_deps::{deb_depends, glibc_needed};
use crate::target::Target;
use crate::tools::{ToolError, fresh_dir, remove_dir, run, write};

const SECTION: &str = "web";

#[must_use]
pub fn control(depends: &[String], arch: &str, installed_kib: u64) -> String {
    [
        format!("Package: {PROGRAM}"),
        format!("Version: {VERSION}"),
        format!("Architecture: {arch}"),
        format!("Maintainer: {PUBLISHER}"),
        format!("Installed-Size: {installed_kib}"),
        format!("Depends: {}", depends.join(", ")),
        format!("Section: {SECTION}"),
        "Priority: optional".to_owned(),
        format!("Description: {SUMMARY}"),
        format!(" {DESCRIPTION}"),
        String::new(),
    ]
    .join("\n")
}

pub fn build_deb(app: &AppFiles, target: &Target, out: &Path) -> Result<PathBuf, ToolError> {
    let work = fresh_dir(&out.join(".deb"))?;
    let root = work.join("root");
    stage_linux(app, &root)?;
    let installed_kib = tree_size(&root)?.div_ceil(1024);
    write(
        &root.join("DEBIAN").join("control"),
        control(
            &deb_depends(glibc_needed(&app.program)?.as_ref()),
            target.deb_arch(),
            installed_kib,
        ),
    )?;
    let deb = out.join(format!("{PROGRAM}_{VERSION}_{}.deb", target.deb_arch()));
    run(Command::new("dpkg-deb")
        .args(["--root-owner-group", "-Zzstd", "--build"])
        .arg(&root)
        .arg(&deb))?;
    remove_dir(&work)?;
    Ok(deb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_control_file_names_the_package_its_size_and_its_dependencies() {
        let text = control(&["libc6".to_owned(), "libxcb1".to_owned()], "arm64", 12);
        assert_eq!(
            text,
            format!(
                "Package: browser-launcher\n\
                 Version: {}\n\
                 Architecture: arm64\n\
                 Maintainer: Bismit Panda\n\
                 Installed-Size: 12\n\
                 Depends: libc6, libxcb1\n\
                 Section: web\n\
                 Priority: optional\n\
                 Description: Choose the browser profile a link opens in\n \
                 Browser Launcher shows the profiles of every browser on the computer in one grid, \
                 with search, folders and pins, and starts the chosen browser in the chosen profile. \
                 Chosen as the default browser, it asks which profile each link opens in.\n",
                env!("CARGO_PKG_VERSION")
            )
        );
    }
}
