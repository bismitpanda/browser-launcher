use std::io::{Seek, Write};
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::tz::Offset;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

const BEST: i64 = 9;
const LINK_MODE: u32 = 0o777;

#[derive(Debug, thiserror::Error)]
pub enum ZippingError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0} has a name that is not text, which a zip entry cannot hold")]
    NotText(PathBuf),
    #[error("the zip archive cannot be written: {0}")]
    Zip(#[from] zip::result::ZipError),
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> ZippingError + '_ {
    move |source| ZippingError::Io {
        path: path.to_owned(),
        source,
    }
}

#[must_use]
pub fn zip_time(seconds: u32) -> DateTime {
    Timestamp::from_second(i64::from(seconds))
        .ok()
        .map(|instant| Offset::UTC.to_datetime(instant))
        .and_then(|time| {
            let field = |value: i8| u8::try_from(value).ok();
            DateTime::from_date_and_time(
                u16::try_from(time.year()).ok()?,
                field(time.month())?,
                field(time.day())?,
                field(time.hour())?,
                field(time.minute())?,
                field(time.second())?,
            )
            .ok()
        })
        .unwrap_or_default()
}

#[must_use]
pub fn deflated(mode: u32, mtime: u32) -> SimpleFileOptions {
    SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(BEST))
        .unix_permissions(mode)
        .last_modified_time(zip_time(mtime))
}

fn text(path: &Path, name: &std::ffi::OsStr) -> Result<String, ZippingError> {
    name.to_str()
        .map(str::to_owned)
        .ok_or_else(|| ZippingError::NotText(path.to_owned()))
}

#[cfg(unix)]
fn mode_of(meta: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode()
}

#[cfg(not(unix))]
fn mode_of(meta: &std::fs::Metadata) -> u32 {
    if meta.is_dir() { 0o755 } else { 0o644 }
}

fn add<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    path: &Path,
    name: &str,
    mtime: u32,
) -> Result<(), ZippingError> {
    let meta = std::fs::symlink_metadata(path).map_err(io(path))?;
    if meta.file_type().is_symlink() {
        let target = std::fs::read_link(path).map_err(io(path))?;
        let target = text(path, target.as_os_str())?;
        zip.add_symlink(name, target, deflated(LINK_MODE, mtime))?;
    } else if meta.is_dir() {
        zip.add_directory(format!("{name}/"), deflated(mode_of(&meta), mtime))?;
        let mut children = std::fs::read_dir(path)
            .map_err(io(path))?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(io(path))?;
        children.sort();
        for child in children {
            let file_name = child.file_name().unwrap_or_default().to_owned();
            let child_name = format!("{name}/{}", text(&child, &file_name)?);
            add(zip, &child, &child_name, mtime)?;
        }
    } else {
        zip.start_file(name, deflated(mode_of(&meta), mtime))?;
        let bytes = std::fs::read(path).map_err(io(path))?;
        zip.write_all(&bytes).map_err(io(path))?;
    }
    Ok(())
}

pub fn zip_folder(folder: &Path, archive: &Path, mtime: u32) -> Result<(), ZippingError> {
    let file = std::fs::File::create(archive).map_err(io(archive))?;
    let mut zip = ZipWriter::new(file);
    let name = folder.file_name().unwrap_or_default().to_owned();
    add(&mut zip, folder, &text(folder, &name)?, mtime)?;
    zip.finish()?;
    Ok(())
}

pub fn zip_files(
    files: &[(String, Vec<u8>, u32)],
    archive: &Path,
    mtime: u32,
) -> Result<(), ZippingError> {
    let file = std::fs::File::create(archive).map_err(io(archive))?;
    let mut zip = ZipWriter::new(file);
    for (name, bytes, mode) in files {
        zip.start_file(name, deflated(*mode, mtime))?;
        zip.write_all(bytes).map_err(io(archive))?;
    }
    zip.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zip_time_is_the_utc_date_and_time_of_the_seconds() {
        let time = zip_time(1_795_835_853);
        assert_eq!(
            (
                time.year(),
                time.month(),
                time.day(),
                time.hour(),
                time.minute(),
                time.second()
            ),
            (2026, 11, 28, 3, 17, 32)
        );
    }

    #[test]
    fn a_leap_day_is_written_as_the_29th_of_february() {
        let time = zip_time(951_782_400);
        assert_eq!(
            (time.year(), time.month(), time.day(), time.hour()),
            (2000, 2, 29, 0)
        );
    }

    #[test]
    fn the_latest_build_time_is_written_with_its_seconds_rounded_down_to_even() {
        let time = zip_time(u32::MAX);
        assert_eq!(
            (
                time.year(),
                time.month(),
                time.day(),
                time.hour(),
                time.minute(),
                time.second()
            ),
            (2106, 2, 7, 6, 28, 14)
        );
    }

    #[test]
    fn a_time_before_1980_is_written_as_the_first_time_a_zip_holds() {
        let time = zip_time(86_400);
        assert_eq!((time.year(), time.month(), time.day()), (1980, 1, 1));
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_is_zipped_under_its_own_name_with_its_modes_and_links() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Kestrel.app");
        std::fs::create_dir_all(folder.join("Contents/MacOS")).unwrap();
        let program = folder.join("Contents/MacOS/kestrel");
        std::fs::write(&program, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(folder.join("Contents/Info.plist"), "<plist/>").unwrap();
        std::fs::set_permissions(
            folder.join("Contents/Info.plist"),
            std::fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        std::os::unix::fs::symlink("MacOS/kestrel", folder.join("Contents/current")).unwrap();
        std::fs::set_permissions(
            folder.join("Contents/MacOS"),
            std::fs::Permissions::from_mode(0o750),
        )
        .unwrap();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(
            folder.join("Contents"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let archive = dir.path().join("kestrel.zip");

        zip_folder(&folder, &archive, 1_767_225_600).unwrap();

        let mut read = zip::ZipArchive::new(std::fs::File::open(&archive).unwrap()).unwrap();
        let entries: Vec<(String, u32, bool)> = (0..read.len())
            .map(|index| {
                let entry = read.by_index(index).unwrap();
                (
                    entry.name().unwrap().into_owned(),
                    entry.unix_mode().unwrap(),
                    entry.is_symlink(),
                )
            })
            .collect();
        assert_eq!(
            entries,
            [
                ("Kestrel.app/".to_owned(), 0o40_755, false),
                ("Kestrel.app/Contents/".to_owned(), 0o40_755, false),
                (
                    "Kestrel.app/Contents/Info.plist".to_owned(),
                    0o100_644,
                    false
                ),
                ("Kestrel.app/Contents/MacOS/".to_owned(), 0o40_750, false),
                (
                    "Kestrel.app/Contents/MacOS/kestrel".to_owned(),
                    0o100_755,
                    false
                ),
                ("Kestrel.app/Contents/current".to_owned(), 0o120_777, true),
            ]
        );
        let mut link = String::new();
        std::io::Read::read_to_string(
            &mut read.by_name("Kestrel.app/Contents/current").unwrap(),
            &mut link,
        )
        .unwrap();
        assert_eq!(link, "MacOS/kestrel");
    }
}
