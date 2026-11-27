use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::PROGRAM;

use crate::formats::{Format, Kind, PackagerError, Tools};
use crate::launcher::{DESCRIPTION, LauncherFiles, PUBLISHER, SUMMARY, VERSION, licences};
use crate::linux::deps::{glibc_needed, rpm_requires};
use crate::linux::layout::stage_linux;
use crate::target::{Os, Target};
use crate::tools::{fresh_dir, remove_dir, run, write};

pub const FORMAT: Format = Format {
    kind: Kind::Rpm,
    os: Os::Linux,
    build,
};

const RELEASE: &str = "1";

#[must_use]
pub fn spec(requires: &[String], root: &Path, owned: &[String]) -> String {
    let mut lines = vec![
        "%global debug_package %{nil}".to_owned(),
        "%global __os_install_post %{nil}".to_owned(),
        "%global _build_id_links none".to_owned(),
        "%global _rpmformat 4".to_owned(),
        "%global _binary_payload w19.zstdio".to_owned(),
        format!("Name: {PROGRAM}"),
        format!("Version: {VERSION}"),
        format!("Release: {RELEASE}"),
        format!("Summary: {SUMMARY}"),
        format!("License: {}", licences().join(" AND ")),
        format!("Vendor: {PUBLISHER}"),
        "AutoReqProv: no".to_owned(),
    ];
    lines.extend(requires.iter().map(|soname| format!("Requires: {soname}")));
    lines.extend([
        String::new(),
        "%description".to_owned(),
        DESCRIPTION.to_owned(),
        String::new(),
        "%install".to_owned(),
        format!("cp -a '{}/.' %{{buildroot}}/", root.display()),
        String::new(),
        "%files".to_owned(),
    ]);
    lines.extend(owned.iter().cloned());
    lines.push(String::new());
    lines.join("\n")
}

fn build(
    launcher: &LauncherFiles,
    target: &Target,
    _tools: &Tools,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let work = fresh_dir(&out.join(".rpm"))?;
    let root = work.join("root");
    let owned = stage_linux(launcher, &root)?;
    let spec_file = work.join(format!("{PROGRAM}.spec"));
    write(
        &spec_file,
        spec(
            &rpm_requires(glibc_needed(&launcher.program)?.as_ref()),
            &root,
            &owned,
        ),
    )?;
    let name = format!("{PROGRAM}-{VERSION}-{RELEASE}.{}.rpm", target.arch);
    run(Command::new("rpmbuild")
        .arg("-bb")
        .arg("--define")
        .arg(format!("_topdir {}", work.join("top").display()))
        .arg("--define")
        .arg(format!("_rpmdir {}", out.display()))
        .arg("--define")
        .arg(format!("_build_name_fmt {name}"))
        .arg("--target")
        .arg(target.arch.name())
        .arg(&spec_file))?;
    remove_dir(&work)?;
    Ok(vec![out.join(name)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spec_requires_each_library_copies_the_tree_and_owns_each_path() {
        let text = spec(
            &["libc.so.6()(64bit)".to_owned()],
            Path::new("/work/root"),
            &[
                "/usr/bin/browser-launcher".to_owned(),
                "/usr/share/licenses/browser-launcher".to_owned(),
            ],
        );
        assert_eq!(
            text,
            format!(
                "%global debug_package %{{nil}}\n\
                 %global __os_install_post %{{nil}}\n\
                 %global _build_id_links none\n\
                 %global _rpmformat 4\n\
                 %global _binary_payload w19.zstdio\n\
                 Name: browser-launcher\n\
                 Version: {}\n\
                 Release: 1\n\
                 Summary: Choose the browser profile a link opens in\n\
                 License: GPL-3.0-or-later AND OFL-1.1 AND BSD-3-Clause AND MPL-2.0\n\
                 Vendor: Bismit Panda\n\
                 AutoReqProv: no\n\
                 Requires: libc.so.6()(64bit)\n\
                 \n\
                 %description\n\
                 Browser Launcher shows the profiles of every browser on the computer in one grid, \
                 with search, folders and pins, and starts the chosen browser in the chosen profile. \
                 Chosen as the default browser, it asks which profile each link opens in.\n\
                 \n\
                 %install\n\
                 cp -a '/work/root/.' %{{buildroot}}/\n\
                 \n\
                 %files\n\
                 /usr/bin/browser-launcher\n\
                 /usr/share/licenses/browser-launcher\n",
                env!("CARGO_PKG_VERSION")
            )
        );
    }
}
