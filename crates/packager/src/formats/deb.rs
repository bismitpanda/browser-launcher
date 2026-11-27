use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::PROGRAM;

use crate::formats::{Format, Kind, PackagerError, Tools};
use crate::launcher::{DESCRIPTION, LauncherFiles, PUBLISHER, SUMMARY, VERSION};
use crate::linux::deps::{deb_depends, glibc_needed};
use crate::linux::layout::{stage_linux, tree_size};
use crate::target::{Os, Target};
use crate::tools::{fresh_dir, remove_dir, run, write};

pub const FORMAT: Format = Format {
    kind: Kind::Deb,
    os: Os::Linux,
    build,
};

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

fn build(
    launcher: &LauncherFiles,
    target: &Target,
    _tools: &Tools,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let work = fresh_dir(&out.join(".deb"))?;
    let root = work.join("root");
    stage_linux(launcher, &root)?;
    let installed_kib = tree_size(&root)?.div_ceil(1024);
    write(
        &root.join("DEBIAN").join("control"),
        control(
            &deb_depends(glibc_needed(&launcher.program)?.as_ref()),
            target.arch.debian(),
            installed_kib,
        ),
    )?;
    let deb = out.join(format!("{PROGRAM}_{VERSION}_{}.deb", target.arch.debian()));
    run(Command::new("dpkg-deb")
        .args(["--root-owner-group", "-Zzstd", "--build"])
        .arg(&root)
        .arg(&deb))?;
    remove_dir(&work)?;
    Ok(vec![deb])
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
