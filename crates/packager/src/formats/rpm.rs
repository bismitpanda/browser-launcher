use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::PROGRAM;

use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{
    DESCRIPTION, LauncherFiles, PUBLISHER, Packager, ProjectUrl, SUMMARY, URL, VERSION, licences,
};
use crate::linux::deps::{glibc_needed, rpm_requires};
use crate::linux::layout::stage_linux;
use crate::target::{Os, Target};
use crate::tools::{fresh_dir, remove_dir, run, write};

pub const FORMAT: Format = Format {
    kind: Kind::Rpm,
    os: Os::Linux,
};

#[derive(Debug, Clone, clap::Args)]
pub struct Options {
    #[arg(long, value_name = "PACKAGER")]
    #[doc = "Who builds the package, as a name and an email address: \"Name <name@example.org>\""]
    pub packager: Packager,
    #[arg(long, value_name = "URL", default_value = URL)]
    #[doc = "The project's web address, starting with http:// or https://"]
    pub url: ProjectUrl,
    #[arg(long, value_name = "NUMBER", default_value_t = NonZeroU32::MIN)]
    #[doc = "The package's revision, raised for each new package of the same version"]
    pub revision: NonZeroU32,
}

#[must_use]
pub fn spec(requires: &[String], root: &Path, owned: &[String], options: &Options) -> String {
    let mut lines = vec![
        "%global debug_package %{nil}".to_owned(),
        "%global __os_install_post %{nil}".to_owned(),
        "%global _build_id_links none".to_owned(),
        "%global _rpmformat 4".to_owned(),
        "%global _binary_payload w19.zstdio".to_owned(),
        format!("Name: {PROGRAM}"),
        format!("Version: {VERSION}"),
        format!("Release: {}", options.revision),
        format!("Summary: {SUMMARY}"),
        format!("License: {}", licences().join(" AND ")),
        format!("Vendor: {PUBLISHER}"),
        format!("Packager: {}", options.packager),
        format!("URL: {}", options.url.as_str().replace('%', "%%")),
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

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    options: &Options,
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
            options,
        ),
    )?;
    let name = format!(
        "{PROGRAM}-{VERSION}-{}.{}.rpm",
        options.revision, target.arch
    );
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
    fn the_spec_names_its_packager_url_and_revision_requires_each_library_and_owns_each_path() {
        let text = spec(
            &["libc.so.6()(64bit)".to_owned()],
            Path::new("/work/root"),
            &[
                "/usr/bin/browser-launcher".to_owned(),
                "/usr/share/licenses/browser-launcher".to_owned(),
            ],
            &Options {
                packager: "Wren Halloway <wren@kestrel.example>".parse().unwrap(),
                url: "https://kestrel.example/launcher?q=%7Bnil%7D"
                    .parse()
                    .unwrap(),
                revision: NonZeroU32::new(7).unwrap(),
            },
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
                 Release: 7\n\
                 Summary: Choose the browser profile a link opens in\n\
                 License: GPL-3.0-or-later AND OFL-1.1 AND BSD-3-Clause AND MPL-2.0\n\
                 Vendor: Bismit Panda\n\
                 Packager: Wren Halloway <wren@kestrel.example>\n\
                 URL: https://kestrel.example/launcher?q=%%7Bnil%%7D\n\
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
