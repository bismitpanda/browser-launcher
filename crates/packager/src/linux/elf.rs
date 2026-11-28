use std::io::Read;
use std::path::{Path, PathBuf};

use crate::target::Arch;

const MAGIC: &[u8; 4] = b"\x7fELF";
const CLASS_64: u8 = 2;
const LITTLE_ENDIAN: u8 = 1;
const VERSION_NEEDS: u32 = 0x6fff_fffe;
const SECTION_HEADER: usize = 64;
const MACHINE: u64 = 0x12;
const HEADER: u64 = 64;
const X86_64: u16 = 62;
const AARCH64: u16 = 183;

#[derive(Debug, thiserror::Error)]
pub enum ElfError {
    #[error("{path} cannot be read: {source}")]
    Unreadable {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0} is not a 64-bit little-endian Linux program")]
    NotElf64(PathBuf),
    #[error("{0} ends inside one of its own tables, so it is cut short or damaged")]
    Truncated(PathBuf),
    #[error("{path} is a program for {found}, and the target triple names {expected}")]
    WrongMachine {
        path: PathBuf,
        found: String,
        expected: Arch,
    },
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl Reader<'_> {
    fn take<const N: usize>(&self, at: u64) -> Option<[u8; N]> {
        let start = usize::try_from(at).ok()?;
        self.bytes
            .get(start..start.checked_add(N)?)?
            .try_into()
            .ok()
    }

    fn u16(&self, at: u64) -> Option<u16> {
        self.take(at).map(u16::from_le_bytes)
    }

    fn u32(&self, at: u64) -> Option<u32> {
        self.take(at).map(u32::from_le_bytes)
    }

    fn u64(&self, at: u64) -> Option<u64> {
        self.take(at).map(u64::from_le_bytes)
    }

    fn text(&self, at: u64) -> Option<&str> {
        let start = usize::try_from(at).ok()?;
        let rest = self.bytes.get(start..)?;
        let end = rest.iter().position(|byte| *byte == 0)?;
        std::str::from_utf8(&rest[..end]).ok()
    }
}

struct Section {
    kind: u32,
    offset: u64,
    link: u32,
    info: u32,
}

fn section(reader: &Reader<'_>, table: u64, index: u64) -> Option<Section> {
    let at = table.checked_add(index.checked_mul(SECTION_HEADER as u64)?)?;
    Some(Section {
        kind: reader.u32(at + 4)?,
        offset: reader.u64(at + 0x18)?,
        link: reader.u32(at + 0x28)?,
        info: reader.u32(at + 0x2c)?,
    })
}

fn needs(reader: &Reader<'_>) -> Option<Vec<String>> {
    let table = reader.u64(0x28)?;
    let count = reader.u16(0x3c)?;
    let mut versions = Vec::new();
    for index in 0..u64::from(count) {
        let needs = section(reader, table, index)?;
        if needs.kind != VERSION_NEEDS {
            continue;
        }
        let strings = section(reader, table, u64::from(needs.link))?.offset;
        let mut need = needs.offset;
        for _ in 0..needs.info {
            let aux_count = reader.u16(need + 2)?;
            let mut aux = need.checked_add(u64::from(reader.u32(need + 8)?))?;
            for _ in 0..aux_count {
                let name = strings.checked_add(u64::from(reader.u32(aux + 8)?))?;
                versions.push(reader.text(name)?.to_owned());
                aux = aux.checked_add(u64::from(reader.u32(aux + 12)?))?;
            }
            need = need.checked_add(u64::from(reader.u32(need + 12)?))?;
        }
    }
    Some(versions)
}

fn check_elf64(bytes: &[u8], path: &Path) -> Result<(), ElfError> {
    if bytes.get(..4) != Some(MAGIC.as_slice())
        || bytes.get(4) != Some(&CLASS_64)
        || bytes.get(5) != Some(&LITTLE_ENDIAN)
    {
        return Err(ElfError::NotElf64(path.to_owned()));
    }
    Ok(())
}

const fn machine_code(arch: Arch) -> u16 {
    match arch {
        Arch::X86_64 => X86_64,
        Arch::Aarch64 => AARCH64,
    }
}

fn machine_name(code: u16) -> String {
    match code {
        X86_64 => Arch::X86_64.to_string(),
        AARCH64 => Arch::Aarch64.to_string(),
        other => format!("the processor numbered {other} in its ELF header"),
    }
}

pub fn check_machine_in(bytes: &[u8], path: &Path, arch: Arch) -> Result<(), ElfError> {
    check_elf64(bytes, path)?;
    let code = Reader { bytes }
        .u16(MACHINE)
        .ok_or_else(|| ElfError::Truncated(path.to_owned()))?;
    if code == machine_code(arch) {
        Ok(())
    } else {
        Err(ElfError::WrongMachine {
            path: path.to_owned(),
            found: machine_name(code),
            expected: arch,
        })
    }
}

pub fn check_machine(path: &Path, arch: Arch) -> Result<(), ElfError> {
    let unreadable = |source| ElfError::Unreadable {
        path: path.to_owned(),
        source,
    };
    let mut header = Vec::new();
    std::fs::File::open(path)
        .map_err(unreadable)?
        .take(HEADER)
        .read_to_end(&mut header)
        .map_err(unreadable)?;
    check_machine_in(&header, path, arch)
}

pub fn versions_needed_in(bytes: &[u8], path: &Path) -> Result<Vec<String>, ElfError> {
    check_elf64(bytes, path)?;
    needs(&Reader { bytes }).ok_or_else(|| ElfError::Truncated(path.to_owned()))
}

pub fn versions_needed(path: &Path) -> Result<Vec<String>, ElfError> {
    let bytes = std::fs::read(path).map_err(|source| ElfError::Unreadable {
        path: path.to_owned(),
        source,
    })?;
    versions_needed_in(&bytes, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRINGS: &[u8] = b"\0libc.so.6\0GLIBC_2.17\0GLIBC_2.34\0libm.so.6\0GLIBC_2.29\0";
    const LIBC: u32 = 1;
    const GLIBC_2_17: u32 = 11;
    const GLIBC_2_34: u32 = 22;
    const LIBM: u32 = 33;
    const GLIBC_2_29: u32 = 43;

    fn put(bytes: &mut Vec<u8>, at: usize, value: &[u8]) {
        if bytes.len() < at + value.len() {
            bytes.resize(at + value.len(), 0);
        }
        bytes[at..at + value.len()].copy_from_slice(value);
    }

    fn section_header(
        bytes: &mut Vec<u8>,
        at: usize,
        kind: u32,
        offset: u64,
        link: u32,
        info: u32,
    ) {
        put(bytes, at + 4, &kind.to_le_bytes());
        put(bytes, at + 0x18, &offset.to_le_bytes());
        put(bytes, at + 0x28, &link.to_le_bytes());
        put(bytes, at + 0x2c, &info.to_le_bytes());
    }

    fn need(bytes: &mut Vec<u8>, at: usize, file: u32, names: &[u32], next: u32) {
        let count = u16::try_from(names.len()).unwrap();
        put(bytes, at, &1u16.to_le_bytes());
        put(bytes, at + 2, &count.to_le_bytes());
        put(bytes, at + 4, &file.to_le_bytes());
        put(bytes, at + 8, &16u32.to_le_bytes());
        put(bytes, at + 12, &next.to_le_bytes());
        for (index, name) in names.iter().enumerate() {
            let aux = at + 16 + index * 16;
            let following: u32 = if index + 1 == names.len() { 0 } else { 16 };
            put(bytes, aux + 8, &name.to_le_bytes());
            put(bytes, aux + 12, &following.to_le_bytes());
        }
    }

    fn program() -> Vec<u8> {
        let mut bytes = Vec::new();
        put(&mut bytes, 0, b"\x7fELF\x02\x01\x01");
        put(&mut bytes, 0x28, &64u64.to_le_bytes());
        put(&mut bytes, 0x3a, &64u16.to_le_bytes());
        put(&mut bytes, 0x3c, &3u16.to_le_bytes());
        section_header(&mut bytes, 64, 0, 0, 0, 0);
        section_header(&mut bytes, 128, 3, 256, 0, 0);
        section_header(&mut bytes, 192, 0x6fff_fffe, 320, 1, 2);
        put(&mut bytes, 256, STRINGS);
        need(&mut bytes, 320, LIBC, &[GLIBC_2_17, GLIBC_2_34], 48);
        need(&mut bytes, 368, LIBM, &[GLIBC_2_29], 0);
        bytes
    }

    #[test]
    fn every_version_each_library_is_needed_at_is_read_in_the_order_written() {
        assert_eq!(
            versions_needed_in(&program(), Path::new("kestrel")).unwrap(),
            ["GLIBC_2.17", "GLIBC_2.34", "GLIBC_2.29"]
        );
    }

    #[test]
    fn a_file_that_is_not_a_64_bit_elf_program_is_refused() {
        let mut thirty_two = program();
        thirty_two[4] = 1;
        for bytes in [b"#!/bin/sh\n".to_vec(), thirty_two] {
            assert!(matches!(
                versions_needed_in(&bytes, Path::new("kestrel")),
                Err(ElfError::NotElf64(path)) if path == Path::new("kestrel")
            ));
        }
    }

    fn header_for(machine: u16) -> Vec<u8> {
        let mut bytes = program();
        put(&mut bytes, 0x12, &machine.to_le_bytes());
        bytes
    }

    #[test]
    fn a_program_for_the_target_processor_is_taken() {
        assert!(check_machine_in(&header_for(62), Path::new("kestrel"), Arch::X86_64).is_ok());
        assert!(check_machine_in(&header_for(183), Path::new("kestrel"), Arch::Aarch64).is_ok());
    }

    #[test]
    fn a_program_for_another_processor_is_refused_naming_both() {
        let refused = check_machine_in(&header_for(183), Path::new("kestrel"), Arch::X86_64);
        assert_eq!(
            refused.unwrap_err().to_string(),
            "kestrel is a program for aarch64, and the target triple names x86_64"
        );
        assert!(matches!(
            check_machine_in(&header_for(40), Path::new("kestrel"), Arch::Aarch64),
            Err(ElfError::WrongMachine { found, .. })
                if found == "the processor numbered 40 in its ELF header"
        ));
    }

    #[test]
    fn a_program_cut_short_inside_its_version_table_is_refused() {
        let mut bytes = program();
        bytes.truncate(380);
        assert!(matches!(
            versions_needed_in(&bytes, Path::new("kestrel")),
            Err(ElfError::Truncated(_))
        ));
    }
}
