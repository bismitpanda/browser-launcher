use std::io::{self, Write};

use tar::{EntryType, Header};

pub const ZSTD_LEVEL: i32 = 19;
pub const RECORD: u64 = 10_240;
const OWNER: &str = "root";
const NAME_FIELD: usize = 100;

#[derive(Debug, thiserror::Error)]
pub enum TarballError {
    #[error("{0} is longer than the 100 bytes a tar name holds")]
    NameTooLong(String),
    #[error("the archive cannot be written: {0}")]
    Io(#[from] io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Gnu,
    Ustar,
}

struct Counting<W> {
    inner: W,
    written: u64,
}

impl<W: Write> Write for Counting<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let count = self.inner.write(buf)?;
        self.written += count as u64;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

pub struct Tarball<W: Write> {
    builder: tar::Builder<Counting<W>>,
    style: Style,
    mtime: u32,
}

impl<W: Write> Tarball<W> {
    pub fn new(writer: W, style: Style, mtime: u32) -> Self {
        Self {
            builder: tar::Builder::new(Counting {
                inner: writer,
                written: 0,
            }),
            style,
            mtime,
        }
    }

    fn header(
        &self,
        name: &str,
        kind: EntryType,
        mode: u32,
        size: u64,
    ) -> Result<Header, TarballError> {
        let mut header = match self.style {
            Style::Gnu => Header::new_gnu(),
            Style::Ustar => Header::new_ustar(),
        };
        if name.len() > NAME_FIELD {
            return Err(TarballError::NameTooLong(name.to_owned()));
        }
        header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_entry_type(kind);
        header.set_mode(mode);
        header.set_uid(0);
        header.set_gid(0);
        header.set_username(OWNER)?;
        header.set_groupname(OWNER)?;
        header.set_mtime(u64::from(self.mtime));
        header.set_size(size);
        header.set_cksum();
        Ok(header)
    }

    pub fn directory(&mut self, name: &str, mode: u32) -> Result<(), TarballError> {
        let header = self.header(name, EntryType::Directory, mode, 0)?;
        self.builder.append(&header, io::empty())?;
        Ok(())
    }

    pub fn file(&mut self, name: &str, mode: u32, bytes: &[u8]) -> Result<(), TarballError> {
        let header = self.header(name, EntryType::Regular, mode, bytes.len() as u64)?;
        self.builder.append(&header, bytes)?;
        Ok(())
    }

    pub fn finish(self) -> Result<W, TarballError> {
        let mut counted = self.builder.into_inner()?;
        let short = (RECORD - counted.written % RECORD) % RECORD;
        counted.write_all(&vec![0; usize::try_from(short).unwrap_or(0)])?;
        Ok(counted.inner)
    }
}

pub fn zstd_encoder<W: Write>(writer: W) -> io::Result<zstd::stream::Encoder<'static, W>> {
    let mut encoder = zstd::stream::Encoder::new(writer, ZSTD_LEVEL)?;
    encoder.include_checksum(true)?;
    Ok(encoder)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(block: &[u8], start: usize, length: usize) -> String {
        String::from_utf8_lossy(&block[start..start + length])
            .trim_end_matches('\0')
            .to_owned()
    }

    fn window(frame: &[u8]) -> u64 {
        assert_eq!(&frame[..4], b"\x28\xb5\x2f\xfd");
        assert_eq!(frame[4] & 0x20, 0, "a streamed frame names its window");
        let exponent = u32::from(frame[5] >> 3);
        let base = 1u64 << (10 + exponent);
        base + base / 8 * u64::from(frame[5] & 7)
    }

    #[test]
    fn the_zstd_stream_is_written_at_level_19_whose_window_is_8_mebibytes() {
        let mut encoder = zstd_encoder(Vec::new()).unwrap();
        encoder.write_all(&vec![3; 1 << 20]).unwrap();
        assert_eq!(window(&encoder.finish().unwrap()), 8 << 20);
    }

    #[test]
    fn an_archive_is_padded_to_whole_records_of_ten_kibibytes() {
        let mut tarball = Tarball::new(Vec::new(), Style::Gnu, 1_767_225_600);
        tarball.file("./kestrel", 0o644, &[1; 700]).unwrap();
        assert_eq!(tarball.finish().unwrap().len(), 10_240);
    }

    #[test]
    fn each_entry_keeps_its_name_as_given_and_is_owned_by_root() {
        let mut tarball = Tarball::new(Vec::new(), Style::Gnu, 1_767_225_600);
        tarball.directory("./usr/", 0o755).unwrap();
        let written = tarball.finish().unwrap();
        let block = &written[..512];
        assert_eq!(
            [
                field(block, 0, 100),
                field(block, 100, 8),
                field(block, 108, 8),
                field(block, 116, 8),
                field(block, 136, 12),
                field(block, 156, 1),
                field(block, 257, 8),
                field(block, 265, 32),
                field(block, 297, 32),
            ],
            [
                "./usr/",
                "0000755",
                "0000000",
                "0000000",
                "15125334400",
                "5",
                "ustar  ",
                "root",
                "root"
            ]
        );
    }

    #[test]
    fn a_ustar_entry_carries_the_posix_magic() {
        let mut tarball = Tarball::new(Vec::new(), Style::Ustar, 0);
        tarball
            .file(".PKGINFO", 0o644, b"pkgname = kestrel\n")
            .unwrap();
        let written = tarball.finish().unwrap();
        assert_eq!(&written[257..265], b"ustar\x0000");
    }

    #[test]
    fn a_name_longer_than_the_field_is_refused() {
        let mut tarball = Tarball::new(Vec::new(), Style::Ustar, 0);
        let long = format!("usr/{}", "k".repeat(100));
        assert!(matches!(
            tarball.file(&long, 0o644, b""),
            Err(TarballError::NameTooLong(name)) if name == long
        ));
    }
}
