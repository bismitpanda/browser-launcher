// NOTE: taken from the ar crate 0.9.0's common variant.
use std::io::{self, Write};

const GLOBAL_HEADER: &[u8; 8] = b"!<arch>\n";
const IDENTIFIER_FIELD: usize = 16;
const MODE: u32 = 0o100_644;

#[derive(Debug, thiserror::Error)]
pub enum ArError {
    #[error("{0:?} does not fit an archive member's 16-byte name with no space in it")]
    BadIdentifier(String),
    #[error("the archive cannot be written: {0}")]
    Io(#[from] io::Error),
}

pub struct Member<'a> {
    pub identifier: &'a str,
    pub data: &'a [u8],
}

fn header(identifier: &str, mtime: u32, size: usize) -> Result<Vec<u8>, ArError> {
    if identifier.len() > IDENTIFIER_FIELD || identifier.contains(' ') {
        return Err(ArError::BadIdentifier(identifier.to_owned()));
    }
    Ok(format!(
        "{identifier:<16}{mtime:<12}{:<6}{:<6}{MODE:<8o}{size:<10}`\n",
        0, 0
    )
    .into_bytes())
}

pub fn write_archive(
    writer: &mut impl Write,
    mtime: u32,
    members: &[Member<'_>],
) -> Result<(), ArError> {
    writer.write_all(GLOBAL_HEADER)?;
    for member in members {
        writer.write_all(&header(member.identifier, mtime, member.data.len())?)?;
        writer.write_all(member.data)?;
        if member.data.len() % 2 != 0 {
            writer.write_all(b"\n")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_member_follows_a_header_and_an_odd_one_is_padded_to_an_even_length() {
        let mut written = Vec::new();
        write_archive(
            &mut written,
            1_767_225_600,
            &[
                Member {
                    identifier: "debian-binary",
                    data: b"2.0\n",
                },
                Member {
                    identifier: "kestrel",
                    data: b"odd",
                },
            ],
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(written).unwrap(),
            "!<arch>\n\
             debian-binary   1767225600  0     0     100644  4         `\n\
             2.0\n\
             kestrel         1767225600  0     0     100644  3         `\n\
             odd\n"
        );
    }

    #[test]
    fn a_name_longer_than_sixteen_bytes_is_refused() {
        assert!(matches!(
            write_archive(
                &mut Vec::new(),
                0,
                &[Member {
                    identifier: "kestrel-launcher-data",
                    data: b""
                }]
            ),
            Err(ArError::BadIdentifier(name)) if name == "kestrel-launcher-data"
        ));
    }

    #[test]
    fn a_name_holding_a_space_is_refused() {
        assert!(matches!(
            write_archive(
                &mut Vec::new(),
                0,
                &[Member {
                    identifier: "a b",
                    data: b""
                }]
            ),
            Err(ArError::BadIdentifier(_))
        ));
    }
}
