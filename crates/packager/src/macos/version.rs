use std::fmt;
use std::path::Path;
use std::process::Command;
use std::str::FromStr;

use crate::tools::{ToolError, output};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum VersionError {
    #[error("{0:?} is not a macOS version, such as 11.0")]
    NotAVersion(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacosVersion(Vec<u32>);

impl FromStr for MacosVersion {
    type Err = VersionError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.split('.')
            .map(|part| {
                part.bytes()
                    .all(|byte| byte.is_ascii_digit())
                    .then(|| part.parse::<u32>().ok())
                    .flatten()
            })
            .collect::<Option<Vec<u32>>>()
            .map(Self)
            .ok_or_else(|| VersionError::NotAVersion(text.to_owned()))
    }
}

impl fmt::Display for MacosVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.0.iter().map(u32::to_string).collect();
        f.write_str(&parts.join("."))
    }
}

#[must_use]
pub fn newest_minimum(otool: &str) -> Option<MacosVersion> {
    let mut wanted = None;
    otool
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            match (words.next(), words.next()) {
                (Some("cmd"), Some(command)) => {
                    wanted = match command {
                        "LC_BUILD_VERSION" => Some("minos"),
                        "LC_VERSION_MIN_MACOSX" => Some("version"),
                        _ => None,
                    };
                    None
                }
                (Some(key), Some(value)) if wanted == Some(key) => {
                    wanted = None;
                    value.parse().ok()
                }
                _ => None,
            }
        })
        .max()
}

pub fn minimum_needed(program: &Path) -> Result<Option<MacosVersion>, ToolError> {
    output(Command::new("otool").arg("-l").arg(program)).map(|text| newest_minimum(&text))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const BUILD_VERSION: &str = "/work/kestrel:
Load command 9
      cmd LC_BUILD_VERSION
  cmdsize 32
 platform 1
    minos 11.4
      sdk 15.2
   ntools 1
     tool 3
  version 1115.7.3
Load command 10
      cmd LC_SOURCE_VERSION
  cmdsize 16
  version 0.0
";

    const VERSION_MIN: &str = "/work/kestrel:
Load command 8
      cmd LC_VERSION_MIN_MACOSX
  cmdsize 16
  version 10.13
      sdk 10.15
";

    fn version(parts: &[u32]) -> MacosVersion {
        MacosVersion(parts.to_vec())
    }

    proptest! {
        #[test]
        fn a_version_reads_back_from_the_text_it_is_written_as(parts in prop::collection::vec(0u32..200, 1..4)) {
            let written = version(&parts).to_string();
            prop_assert_eq!(written.parse::<MacosVersion>(), Ok(version(&parts)));
        }
    }

    #[test]
    fn the_minimum_is_read_from_the_build_version_command_and_not_its_tools() {
        assert_eq!(newest_minimum(BUILD_VERSION), Some(version(&[11, 4])));
    }

    #[test]
    fn the_minimum_is_read_from_the_older_minimum_version_command() {
        assert_eq!(newest_minimum(VERSION_MIN), Some(version(&[10, 13])));
    }

    #[test]
    fn a_program_holding_two_architectures_needs_the_newer_minimum() {
        assert_eq!(
            newest_minimum(&format!("{VERSION_MIN}{BUILD_VERSION}")),
            Some(version(&[11, 4]))
        );
    }

    #[test]
    fn a_program_naming_no_minimum_needs_none() {
        assert_eq!(
            newest_minimum(
                "/work/kestrel:\nLoad command 10\n      cmd LC_SOURCE_VERSION\n  version 0.0\n"
            ),
            None
        );
    }

    #[test]
    fn a_version_with_anything_but_numbers_between_its_dots_is_refused() {
        for text in ["", "11.", "eleven", "11.0 beta", "+11.0"] {
            assert_eq!(
                text.parse::<MacosVersion>(),
                Err(VersionError::NotAVersion(text.to_owned())),
                "{text:?}"
            );
        }
    }
}
