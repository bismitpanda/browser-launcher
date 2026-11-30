use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use browser_launcher_core::identity::PROGRAM;
use rpm::{BuildConfig, CompressionWithLevel, Dependency, FileOptions, PackageBuilder};

use crate::clock::build_time;
use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{
    DESCRIPTION, LauncherFiles, PUBLISHER, Packager, ProjectUrl, SUMMARY, URL, VERSION, licences,
};
use crate::linux::deps::{glibc_needed, rpm_requires};
use crate::linux::layout::{Item, licence_dir, linux_tree};
use crate::tarball::ZSTD_LEVEL;
use crate::target::{Os, Target};
use crate::tools::{DIR_MODE, build_into};

pub const FORMAT: Format = Format {
    kind: Kind::Rpm,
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
    #[arg(long, value_name = "NUMBER", default_value_t = NonZeroU32::MIN)]
    #[doc = "The package's revision, raised for each new package of the same version"]
    pub revision: NonZeroU32,
}

fn mode(item: &Item) -> u16 {
    u16::try_from(item.mode & 0o7777).unwrap_or(0o644)
}

pub fn package(
    tree: Vec<Item>,
    requires: Vec<String>,
    arch: &str,
    mtime: u32,
    options: &Options,
) -> Result<rpm::Package, rpm::Error> {
    let mut builder =
        PackageBuilder::new(PROGRAM, VERSION, &licences().join(" AND "), arch, SUMMARY);
    builder
        .using_config(
            BuildConfig::v4()
                .compression(CompressionWithLevel::Zstd(ZSTD_LEVEL))
                .source_date(mtime),
        )
        .release(options.revision.to_string())
        .description(DESCRIPTION)
        .vendor(PUBLISHER)
        .packager(options.packager.to_string())
        .url(options.url.as_str());
    for name in requires {
        builder.requires(Dependency::any(name));
    }
    for item in tree {
        let permissions = mode(&item);
        builder.with_file_contents(
            item.bytes,
            FileOptions::new(format!("/{}", item.path)).permissions(permissions),
        )?;
    }
    builder.with_dir_entry(
        FileOptions::dir(licence_dir()).permissions(DIR_MODE.try_into().unwrap_or(0o755)),
    )?;
    builder.build()
}

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    options: &Options,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let path = out.join(format!(
        "{PROGRAM}-{VERSION}-{}.{}.rpm",
        options.revision, target.arch
    ));
    build_into(&path, &out.join(".rpm"), |staged| {
        let mtime = build_time()?;
        package(
            linux_tree(launcher)?,
            rpm_requires(glibc_needed(&launcher.program)?.as_ref()),
            target.arch.name(),
            mtime,
            options,
        )?
        .write_file(staged)?;
        Ok::<(), PackagerError>(())
    })?;
    Ok(vec![path])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Options {
        Options {
            packager: "Wren Halloway <wren@kestrel.example>".parse().unwrap(),
            url: "https://kestrel.example/launcher?q=%7Bnil%7D"
                .parse()
                .unwrap(),
            revision: NonZeroU32::new(7).unwrap(),
        }
    }

    fn tree() -> Vec<Item> {
        vec![
            Item {
                path: "usr/bin/kestrel".to_owned(),
                mode: 0o755,
                bytes: b"#!/bin/sh\n".to_vec(),
            },
            Item {
                path: "usr/share/licenses/browser-launcher/LICENSE".to_owned(),
                mode: 0o644,
                bytes: b"Kestrel licence\n".to_vec(),
            },
        ]
    }

    #[test]
    fn the_header_names_the_packager_url_revision_vendor_and_every_licence() {
        let made = package(tree(), Vec::new(), "aarch64", 1_767_225_600, &options()).unwrap();
        let header = &made.metadata;
        assert_eq!(
            (
                header.get_name().unwrap(),
                header.get_release().unwrap(),
                header.get_arch().unwrap(),
                header.get_packager().unwrap(),
                header.get_url().unwrap(),
                header.get_vendor().unwrap(),
                header.get_license().unwrap(),
                header.get_build_time().unwrap(),
            ),
            (
                "browser-launcher",
                "7",
                "aarch64",
                "Wren Halloway <wren@kestrel.example>",
                "https://kestrel.example/launcher?q=%7Bnil%7D",
                PUBLISHER,
                "GPL-3.0-or-later AND OFL-1.1 AND BSD-3-Clause AND MPL-2.0",
                1_767_225_600,
            )
        );
    }

    #[test]
    fn the_package_is_written_in_format_4_with_a_level_19_zstd_payload() {
        let made = package(tree(), Vec::new(), "x86_64", 1_767_225_600, &options()).unwrap();
        let header = &made.metadata;
        assert_eq!(
            header.get_payload_compressor().unwrap(),
            rpm::CompressionType::Zstd
        );
        assert_eq!(
            header
                .header
                .get_entry_data_as_string(rpm::IndexTag::RPMTAG_PAYLOADFLAGS)
                .unwrap(),
            "19"
        );
        assert!(
            header
                .header
                .get_entry_data_as_u32(rpm::IndexTag::RPMTAG_RPMFORMAT)
                .is_err(),
            "a format 6 package names its format"
        );
        assert!(
            header
                .signature
                .get_entry_data_as_u32(rpm::IndexSignatureTag::RPMSIGTAG_SIZE)
                .is_ok(),
            "a format 4 package records its length in the signature"
        );
    }

    #[test]
    fn the_package_requires_each_name_given_and_owns_each_file_and_the_licence_folder() {
        let made = package(
            tree(),
            vec!["libxcb.so.1()(64bit)".to_owned()],
            "x86_64",
            1_767_225_600,
            &options(),
        )
        .unwrap();
        let header = &made.metadata;
        assert!(
            header
                .get_requires()
                .unwrap()
                .iter()
                .any(|dependency| dependency.name == "libxcb.so.1()(64bit)")
        );
        assert_eq!(
            header
                .get_file_entries()
                .unwrap()
                .iter()
                .map(|entry| (
                    entry.path().to_string_lossy().into_owned(),
                    entry.permissions(),
                    entry.user().to_owned(),
                    entry.modified_at().0
                ))
                .collect::<Vec<_>>(),
            [
                (
                    "/usr/bin/kestrel".to_owned(),
                    0o755,
                    "root".to_owned(),
                    1_767_225_600
                ),
                (
                    "/usr/share/licenses/browser-launcher".to_owned(),
                    0o755,
                    "root".to_owned(),
                    1_767_225_600
                ),
                (
                    "/usr/share/licenses/browser-launcher/LICENSE".to_owned(),
                    0o644,
                    "root".to_owned(),
                    1_767_225_600
                ),
            ]
        );
    }
}
