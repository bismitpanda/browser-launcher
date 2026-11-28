use std::fmt::Write as _;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};

use crate::formats::msix::xml::escaped;

pub const BLOCK: usize = 65_536;
const NAMESPACE: &str = "http://schemas.microsoft.com/appx/2010/blockmap";
const SHA256: &str = "http://www.w3.org/2001/04/xmlenc#sha256";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapped {
    pub name: String,
    pub size: u64,
    pub local_header: u64,
    pub hashes: Vec<String>,
}

#[must_use]
pub fn block_hashes(bytes: &[u8]) -> Vec<String> {
    bytes
        .chunks(BLOCK)
        .map(|block| STANDARD.encode(Sha256::digest(block)))
        .collect()
}

#[must_use]
pub fn block_map(files: &[Mapped]) -> String {
    let mut text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<BlockMap xmlns=\"{NAMESPACE}\" HashMethod=\"{SHA256}\">"
    );
    for file in files {
        let _ = write!(
            text,
            "<File Name=\"{}\" Size=\"{}\" LfhSize=\"{}\">",
            escaped(&file.name.replace('/', "\\")),
            file.size,
            file.local_header
        );
        for hash in &file.hashes {
            let _ = write!(text, "<Block Hash=\"{hash}\"/>");
        }
        text.push_str("</File>");
    }
    text.push_str("</BlockMap>");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_hashed_in_blocks_of_64_kibibytes_with_the_last_one_short() {
        let mut bytes = vec![0u8; BLOCK];
        bytes.extend_from_slice(b"abc");
        assert_eq!(
            block_hashes(&bytes),
            [
                "3i8lYGSgr3l3R8K5dQXcC5898N5PSJ6scxwjrpypzDE=",
                "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=",
            ]
        );
    }

    #[test]
    fn an_empty_file_has_no_block() {
        assert_eq!(block_hashes(b""), Vec::<String>::new());
    }

    #[test]
    fn the_block_map_names_each_file_with_backslashes_and_lists_its_blocks_in_order() {
        assert_eq!(
            block_map(&[
                Mapped {
                    name: "kestrel.exe".to_owned(),
                    size: 65_539,
                    local_header: 84,
                    hashes: vec!["one=".to_owned(), "two=".to_owned()],
                },
                Mapped {
                    name: "Assets/logo-48.png".to_owned(),
                    size: 0,
                    local_header: 92,
                    hashes: Vec::new(),
                },
            ]),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <BlockMap xmlns=\"http://schemas.microsoft.com/appx/2010/blockmap\" \
             HashMethod=\"http://www.w3.org/2001/04/xmlenc#sha256\">\
             <File Name=\"kestrel.exe\" Size=\"65539\" LfhSize=\"84\">\
             <Block Hash=\"one=\"/><Block Hash=\"two=\"/></File>\
             <File Name=\"Assets\\logo-48.png\" Size=\"0\" LfhSize=\"92\"></File>\
             </BlockMap>"
        );
    }
}
