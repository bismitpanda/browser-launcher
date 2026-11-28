use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use browser_launcher_core::identity::{PROGRAM, WINDOWS_CLIENT};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, System, ZipArchive, ZipWriter};

use crate::clock::build_time;
use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{LICENSE_FILE, LauncherFiles, PUBLISHER, VERSION};
use crate::target::{Os, Target};
use crate::tools::{build_into, sign_with};
use crate::windows::{cli_program_name, program_name};
use crate::zipping::zip_time;

pub mod block_map;
pub mod identity;
pub mod manifest;
pub mod xml;

use block_map::{Mapped, block_hashes, block_map};
use identity::{IdentityError, PackageName, Publisher, quad_version};
use manifest::{Manifest, content_types};

pub const FORMAT: Format = Format {
    kind: Kind::Msix,
    target: Some(Os::Windows),
    builds_on: None,
};

pub const MANIFEST: &str = "AppxManifest.xml";
pub const BLOCK_MAP: &str = "AppxBlockMap.xml";
pub const CONTENT_TYPES: &str = "[Content_Types].xml";
const STORE_LOGO: u32 = 64;
const SQUARE_150_LOGO: u32 = 256;
const SQUARE_44_LOGO: u32 = 48;

#[derive(Debug, thiserror::Error)]
pub enum MsixError {
    #[error(transparent)]
    Identity(#[from] IdentityError),
    #[error("the package cannot be written: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0} was written with a local header of another size than its block map records")]
    HeaderMismatch(String),
}

#[derive(Debug, Clone, clap::Args)]
pub struct Options {
    #[arg(long, value_name = "SUBJECT")]
    #[doc = "The package's publisher, exactly the subject of the certificate that signs it, such as \"CN=Name, O=Company, C=US\""]
    pub publisher: Publisher,
    #[arg(long, value_name = "NAME", default_value = PUBLISHER)]
    #[doc = "The publisher's name as Windows shows it"]
    pub publisher_display_name: String,
    #[arg(long, value_name = "NAME", default_value = WINDOWS_CLIENT)]
    #[doc = "The package's name in its identity, which the Microsoft Store assigns to a package it lists"]
    pub identity_name: PackageName,
    #[arg(long, value_name = "COMMAND")]
    #[doc = "A command that signs a file named by %1, run on the package; when not given, the package is not signed"]
    pub sign_command: Option<String>,
}

struct Tracked<W> {
    inner: W,
    position: u64,
}

impl<W: Write> Write for Tracked<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let count = self.inner.write(buf)?;
        self.position += count as u64;
        Ok(count)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

impl<W: Seek> Seek for Tracked<W> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.position = self.inner.seek(to)?;
        Ok(self.position)
    }
}

fn logo(size: u32) -> String {
    format!("Assets/logo-{size}.png")
}

fn payload(launcher: &LauncherFiles, target: &Target) -> Result<Vec<(String, Vec<u8>)>, MsixError> {
    let sources = [
        (program_name(target), launcher.program.clone()),
        (cli_program_name(target), launcher.cli_program.clone()),
        (LICENSE_FILE.to_owned(), launcher.license()),
    ]
    .into_iter()
    .chain(
        launcher
            .notices()
            .into_iter()
            .map(|(source, name)| (name.to_owned(), source)),
    )
    .chain(
        [STORE_LOGO, SQUARE_150_LOGO, SQUARE_44_LOGO].map(|size| (logo(size), launcher.icon(size))),
    );
    sources
        .map(|(name, source)| {
            std::fs::read(&source)
                .map(|bytes| (name, bytes))
                .map_err(|error| MsixError::Io {
                    path: source,
                    source: error,
                })
        })
        .collect()
}

fn stored(mtime: u32) -> SimpleFileOptions {
    SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .system(System::Dos)
        .external_attributes(0)
        .large_file(true)
        .last_modified_time(zip_time(mtime))
}

fn deflated(mtime: u32) -> SimpleFileOptions {
    stored(mtime).compression_method(CompressionMethod::Deflated)
}

fn position<W>(zip: &ZipWriter<Tracked<W>>) -> u64
where
    Tracked<W>: Write + Seek,
{
    zip.get_ref().map_or(0, |tracked| tracked.position)
}

pub fn write_package(
    files: &[(String, Vec<u8>)],
    manifest: &str,
    path: &Path,
    mtime: u32,
) -> Result<Vec<Mapped>, MsixError> {
    let file = std::fs::File::create(path).map_err(|source| MsixError::Io {
        path: path.to_owned(),
        source,
    })?;
    let mut zip = ZipWriter::new(Tracked {
        inner: file,
        position: 0,
    });
    let mut mapped = Vec::new();
    let mut end = 0;
    let mapped_files = files
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .chain([(MANIFEST, manifest.as_bytes())]);
    for (name, bytes) in mapped_files {
        zip.start_file(name, stored(mtime))?;
        let start = position(&zip);
        zip.write_all(bytes).map_err(|source| MsixError::Io {
            path: path.to_owned(),
            source,
        })?;
        mapped.push(Mapped {
            name: name.to_owned(),
            size: bytes.len() as u64,
            local_header: start - end,
            hashes: block_hashes(bytes),
        });
        end = start + bytes.len() as u64;
    }
    let names: Vec<&str> = mapped.iter().map(|file| file.name.as_str()).collect();
    let types = content_types(&names, BLOCK_MAP);
    for (name, text) in [(BLOCK_MAP, block_map(&mapped)), (CONTENT_TYPES, types)] {
        zip.start_file(name, deflated(mtime))?;
        zip.write_all(text.as_bytes())
            .map_err(|source| MsixError::Io {
                path: path.to_owned(),
                source,
            })?;
    }
    zip.finish()?;
    check_headers(path, &mapped)?;
    Ok(mapped)
}

pub fn check_headers(path: &Path, mapped: &[Mapped]) -> Result<(), MsixError> {
    let file = std::fs::File::open(path).map_err(|source| MsixError::Io {
        path: path.to_owned(),
        source,
    })?;
    let mut archive = ZipArchive::new(file)?;
    for file in mapped {
        let entry = archive.by_name(&file.name)?;
        let header = entry.data_start().map(|start| start - entry.header_start());
        if header != Some(file.local_header) {
            return Err(MsixError::HeaderMismatch(file.name.clone()));
        }
    }
    Ok(())
}

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    options: &Options,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let version = quad_version(VERSION).map_err(MsixError::from)?;
    let program = program_name(target);
    let cli_program = cli_program_name(target);
    let publisher = options.publisher.to_string();
    let name = options.identity_name.to_string();
    let manifest = manifest::manifest(&Manifest {
        name: &name,
        publisher: &publisher,
        publisher_display_name: &options.publisher_display_name,
        version: &version,
        architecture: target.arch.windows(),
        program: &program,
        cli_program: &cli_program,
        store_logo: &logo(STORE_LOGO),
        square_150_logo: &logo(SQUARE_150_LOGO),
        square_44_logo: &logo(SQUARE_44_LOGO),
    });
    let name = format!("{PROGRAM}_{VERSION}_{}.msix", target.arch.windows());
    let made = out.join(&name);
    build_into(&made, &out.join(".msix"), |staged| {
        let mtime = build_time()?;
        write_package(&payload(launcher, target)?, &manifest, staged, mtime)?;
        if let Some(command) = &options.sign_command {
            sign_with(command, staged)?;
        }
        Ok::<(), PackagerError>(())
    })?;
    Ok(vec![made])
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    fn read_entry(archive: &mut ZipArchive<std::fs::File>, name: &str) -> Vec<u8> {
        let mut bytes = Vec::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        bytes
    }

    #[test]
    fn the_package_holds_the_files_then_the_manifest_the_block_map_and_the_content_types() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kestrel.msix");
        let files = vec![
            ("kestrel.exe".to_owned(), vec![9; 70_000]),
            ("Assets/logo-48.png".to_owned(), b"png".to_vec()),
        ];

        let mapped = write_package(&files, "<Package/>", &path, 1_767_225_600).unwrap();

        let mut archive = ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        assert_eq!(
            (0..archive.len())
                .map(|index| archive
                    .by_index(index)
                    .unwrap()
                    .name()
                    .unwrap()
                    .into_owned())
                .collect::<Vec<_>>(),
            [
                "kestrel.exe",
                "Assets/logo-48.png",
                "AppxManifest.xml",
                "AppxBlockMap.xml",
                "[Content_Types].xml"
            ]
        );
        assert_eq!(
            mapped
                .iter()
                .map(|file| (file.name.as_str(), file.size, file.hashes.len()))
                .collect::<Vec<_>>(),
            [
                ("kestrel.exe", 70_000, 2),
                ("Assets/logo-48.png", 3, 1),
                ("AppxManifest.xml", 10, 1)
            ]
        );
        assert_eq!(read_entry(&mut archive, "AppxManifest.xml"), b"<Package/>");
        let written_map = String::from_utf8(read_entry(&mut archive, BLOCK_MAP)).unwrap();
        assert!(
            written_map.contains("<File Name=\"Assets\\logo-48.png\" Size=\"3\""),
            "{written_map}"
        );
    }

    #[test]
    fn each_local_header_size_in_the_block_map_is_the_one_in_the_archive() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kestrel.msix");
        let files = vec![
            ("kestrel.exe".to_owned(), vec![9; 70_000]),
            (
                "Assets/kestrel-logo-of-a-longer-name.png".to_owned(),
                b"png".to_vec(),
            ),
        ];

        let mapped = write_package(&files, "<Package/>", &path, 1_767_225_600).unwrap();

        let mut archive = ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let in_archive: Vec<(String, u64)> = mapped
            .iter()
            .map(|file| {
                let entry = archive.by_name(&file.name).unwrap();
                (
                    file.name.clone(),
                    entry.data_start().unwrap() - entry.header_start(),
                )
            })
            .collect();
        assert_eq!(
            mapped
                .iter()
                .map(|file| (file.name.clone(), file.local_header))
                .collect::<Vec<_>>(),
            in_archive
        );
        assert_eq!(
            in_archive.iter().map(|(_, size)| *size).collect::<Vec<_>>(),
            [30 + 11 + 20, 30 + 40 + 20, 30 + 16 + 20]
        );
    }

    #[test]
    fn a_block_map_naming_another_local_header_size_than_the_archive_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kestrel.msix");
        let mut mapped = write_package(
            &[("kestrel.exe".to_owned(), vec![1; 10])],
            "<Package/>",
            &path,
            1_767_225_600,
        )
        .unwrap();
        mapped[0].local_header += 1;

        assert!(matches!(
            check_headers(&path, &mapped),
            Err(MsixError::HeaderMismatch(name)) if name == "kestrel.exe"
        ));
    }

    #[test]
    fn every_entry_is_written_in_a_form_windows_reads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kestrel.msix");

        write_package(
            &[("kestrel.exe".to_owned(), vec![1; 10])],
            "<Package/>",
            &path,
            1_767_225_600,
        )
        .unwrap();

        let mut archive = ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let methods: Vec<(String, CompressionMethod)> = (0..archive.len())
            .map(|index| {
                let entry = archive.by_index(index).unwrap();
                (entry.name().unwrap().into_owned(), entry.compression())
            })
            .collect();
        assert_eq!(
            methods,
            [
                ("kestrel.exe".to_owned(), CompressionMethod::Stored),
                ("AppxManifest.xml".to_owned(), CompressionMethod::Stored),
                ("AppxBlockMap.xml".to_owned(), CompressionMethod::Deflated),
                (
                    "[Content_Types].xml".to_owned(),
                    CompressionMethod::Deflated
                ),
            ]
        );
        let bytes = std::fs::read(&path).unwrap();
        let versions_needed: Vec<u16> = bytes
            .windows(4)
            .enumerate()
            .filter(|(_, window)| *window == b"PK\x03\x04")
            .map(|(at, _)| u16::from_le_bytes([bytes[at + 4], bytes[at + 5]]))
            .collect();
        assert_eq!(versions_needed, [45, 45, 45, 45]);
    }
}
