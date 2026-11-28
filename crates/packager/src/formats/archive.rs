use std::io::Write as _;
use std::path::{Path, PathBuf};

use browser_launcher_core::identity::PROGRAM;
use flate2::Compression;
use flate2::write::GzEncoder;

use crate::clock::build_time;
use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{LauncherFiles, VERSION};
use crate::tarball::{Style, Tarball, TarballError};
use crate::target::{Os, Target};
use crate::tools::{PROGRAM_MODE, build_into, io_error, write};
use crate::windows::{cli_program_name, program_name};
use crate::zipping::zip_files;

pub const FORMAT: Format = Format {
    kind: Kind::Archive,
    target: None,
    builds_on: None,
};

#[must_use]
pub fn archive_name(target: &Target) -> String {
    match target.os {
        Os::Windows => format!(
            "{PROGRAM}_{VERSION}_{}_{}.zip",
            target.os,
            target.arch.windows()
        ),
        Os::Linux | Os::Macos => {
            format!("{PROGRAM}_{VERSION}_{}_{}.tar.gz", target.os, target.arch)
        }
    }
}

fn tar_gz(files: &[(String, Vec<u8>, u32)], mtime: u32) -> Result<Vec<u8>, TarballError> {
    let mut tarball = Tarball::new(
        GzEncoder::new(Vec::new(), Compression::best()),
        Style::Ustar,
        mtime,
    );
    for (name, bytes, mode) in files {
        tarball.file(name, *mode, bytes)?;
    }
    let mut gz = tarball.finish()?;
    gz.flush()?;
    Ok(gz.finish()?)
}

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let made = out.join(archive_name(target));
    build_into(&made, &out.join(".archive"), |staged| {
        let mtime = build_time()?;
        let files = [
            (program_name(target), &launcher.program),
            (cli_program_name(target), &launcher.cli_program),
        ]
        .into_iter()
        .map(|(name, source)| {
            std::fs::read(source)
                .map(|bytes| (name, bytes, PROGRAM_MODE))
                .map_err(io_error(source))
        })
        .collect::<Result<Vec<_>, _>>()?;
        match target.os {
            Os::Windows => zip_files(&files, staged, mtime)?,
            Os::Linux | Os::Macos => write(staged, tar_gz(&files, mtime)?)?,
        }
        Ok::<(), PackagerError>(())
    })?;
    Ok(vec![made])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_archive_is_named_by_version_system_and_processor() {
        assert_eq!(
            [
                "x86_64-unknown-linux-gnu",
                "aarch64-apple-darwin",
                "x86_64-pc-windows-msvc"
            ]
            .map(|triple| archive_name(&Target::parse(triple).unwrap())),
            [
                format!(
                    "browser-launcher_{}_linux_x86_64.tar.gz",
                    env!("CARGO_PKG_VERSION")
                ),
                format!(
                    "browser-launcher_{}_macos_aarch64.tar.gz",
                    env!("CARGO_PKG_VERSION")
                ),
                format!(
                    "browser-launcher_{}_windows_x64.zip",
                    env!("CARGO_PKG_VERSION")
                ),
            ]
        );
    }
}
