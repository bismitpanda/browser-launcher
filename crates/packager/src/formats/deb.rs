use std::path::{Path, PathBuf};

use browser_launcher_core::identity::PROGRAM;

use crate::clock::build_time;
use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{DESCRIPTION, LauncherFiles, Packager, ProjectUrl, SUMMARY, URL, VERSION};
use crate::linux::deps::{deb_depends, glibc_needed};
use crate::linux::layout::{Item, Node, installed_size, linux_tree, walk};
use crate::tarball::{Style, Tarball, TarballError, zstd_encoder};
use crate::target::{Os, Target};
use crate::tools::{DIR_MODE, FILE_MODE, build_into, write};

pub mod ar;

pub const FORMAT: Format = Format {
    kind: Kind::Deb,
    target: Some(Os::Linux),
    builds_on: None,
};

#[derive(Debug, Clone, clap::Args)]
pub struct Options {
    #[arg(long, value_name = "PACKAGER")]
    #[doc = "Who builds the package, as a name and an email address: \"Name <name@example.org>\""]
    pub packager: Packager,
    #[arg(long, value_name = "URL", default_value = URL)]
    #[doc = "The project's web address, starting with http:// or https://"]
    pub url: ProjectUrl,
}

const SECTION: &str = "web";
const FORMAT_VERSION: &[u8] = b"2.0\n";
const HERE: &str = "./";

#[must_use]
pub fn control(depends: &[String], arch: &str, installed_kib: u64, options: &Options) -> String {
    [
        format!("Package: {PROGRAM}"),
        format!("Version: {VERSION}"),
        format!("Architecture: {arch}"),
        format!("Maintainer: {}", options.packager),
        format!("Installed-Size: {installed_kib}"),
        format!("Depends: {}", depends.join(", ")),
        format!("Section: {SECTION}"),
        "Priority: optional".to_owned(),
        format!("Homepage: {}", options.url.as_str()),
        format!("Description: {SUMMARY}"),
        format!(" {DESCRIPTION}"),
        String::new(),
    ]
    .join("\n")
}

fn compressed(
    fill: impl FnOnce(&mut Tarball<zstd::stream::Encoder<'static, Vec<u8>>>) -> Result<(), TarballError>,
    mtime: u32,
) -> Result<Vec<u8>, TarballError> {
    let mut tarball = Tarball::new(zstd_encoder(Vec::new())?, Style::Gnu, mtime);
    fill(&mut tarball)?;
    Ok(tarball.finish()?.finish()?)
}

fn data(tree: &[Item], mtime: u32) -> Result<Vec<u8>, TarballError> {
    compressed(
        |tarball| {
            tarball.directory(HERE, DIR_MODE)?;
            for node in walk(tree) {
                match node {
                    Node::Directory(path) => {
                        tarball.directory(&format!("{HERE}{path}/"), DIR_MODE)?;
                    }
                    Node::File(item) => {
                        tarball.file(&format!("{HERE}{}", item.path), item.mode, &item.bytes)?;
                    }
                }
            }
            Ok(())
        },
        mtime,
    )
}

fn control_archive(control: &str, mtime: u32) -> Result<Vec<u8>, TarballError> {
    compressed(
        |tarball| {
            tarball.directory(HERE, DIR_MODE)?;
            tarball.file("./control", FILE_MODE, control.as_bytes())
        },
        mtime,
    )
}

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    options: &Options,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let deb = out.join(format!("{PROGRAM}_{VERSION}_{}.deb", target.arch.debian()));
    build_into(&deb, &out.join(".deb"), |staged| {
        let mtime = build_time()?;
        let tree = linux_tree(launcher)?;
        let control = control(
            &deb_depends(glibc_needed(&launcher.program)?.as_ref()),
            target.arch.debian(),
            installed_size(&tree).div_ceil(1024),
            options,
        );
        let control_tar = control_archive(&control, mtime)?;
        let data_tar = data(&tree, mtime)?;
        let mut package = Vec::new();
        ar::write_archive(
            &mut package,
            mtime,
            &[
                ar::Member {
                    identifier: "debian-binary",
                    data: FORMAT_VERSION,
                },
                ar::Member {
                    identifier: "control.tar.zst",
                    data: &control_tar,
                },
                ar::Member {
                    identifier: "data.tar.zst",
                    data: &data_tar,
                },
            ],
        )?;
        write(staged, package)?;
        Ok::<(), PackagerError>(())
    })?;
    Ok(vec![deb])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_control_file_names_the_package_its_maintainer_its_homepage_and_its_dependencies() {
        let text = control(
            &["libc6".to_owned(), "libxcb1".to_owned()],
            "arm64",
            12,
            &Options {
                packager: "Wren Halloway <wren@kestrel.example>".parse().unwrap(),
                url: "https://kestrel.example/launcher".parse().unwrap(),
            },
        );
        assert_eq!(
            text,
            format!(
                "Package: browser-launcher\n\
                 Version: {}\n\
                 Architecture: arm64\n\
                 Maintainer: Wren Halloway <wren@kestrel.example>\n\
                 Installed-Size: 12\n\
                 Depends: libc6, libxcb1\n\
                 Section: web\n\
                 Priority: optional\n\
                 Homepage: https://kestrel.example/launcher\n\
                 Description: Choose the browser profile a link opens in\n \
                 Browser Launcher shows the profiles of every browser on the computer in one grid, \
                 with search, folders and pins, and starts the chosen browser in the chosen profile. \
                 Chosen as the default browser, it asks which profile each link opens in.\n",
                env!("CARGO_PKG_VERSION")
            )
        );
    }
}
