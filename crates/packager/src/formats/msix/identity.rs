use std::fmt;
use std::str::FromStr;

const RDN_KEYS: [&str; 20] = [
    "CN",
    "L",
    "O",
    "OU",
    "E",
    "C",
    "S",
    "STREET",
    "T",
    "G",
    "I",
    "SN",
    "DC",
    "SERIALNUMBER",
    "Description",
    "PostalCode",
    "POBox",
    "Phone",
    "X21Address",
    "dnQualifier",
];
const UNQUOTED_FORBIDDEN: [char; 8] = [',', '+', '=', '"', '<', '>', '#', ';'];
const SEPARATOR: &str = ", ";
const PUBLISHER_MAX: usize = 8192;
const NAME_MIN: usize = 3;
const NAME_MAX: usize = 50;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum IdentityError {
    #[error(
        "{0:?} is not a certificate subject such as \"CN=Name, O=Company, C=US\", as the signing certificate names it"
    )]
    NotSubject(String),
    #[error("{0:?} is not a package name: 3 to 50 letters, digits, dots and dashes")]
    NotPackageName(String),
    #[error("{0:?} is not a version of three numbers up to 65535 between dots")]
    NotVersion(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publisher(String);

fn arc_end(text: &str, at: usize) -> Option<usize> {
    let digits = text[at..].bytes().take_while(u8::is_ascii_digit).count();
    match (digits, text.as_bytes().get(at)) {
        (0, _) => None,
        (1.., Some(b'0')) if digits > 1 => None,
        _ => Some(at + digits),
    }
}

fn oid_end(text: &str, at: usize) -> Option<usize> {
    let mut end = arc_end(
        text,
        at.checked_add(4)
            .filter(|_| text[at..].starts_with("OID."))?,
    )?;
    let mut arcs = 1;
    while text[end..].starts_with('.') {
        end = arc_end(text, end + 1)?;
        arcs += 1;
    }
    (arcs > 1).then_some(end)
}

fn value_start(text: &str, at: usize) -> Option<usize> {
    let key_end = RDN_KEYS
        .iter()
        .filter(|key| text[at..].starts_with(**key))
        .map(|key| at + key.len())
        .chain(oid_end(text, at))
        .find(|end| text[*end..].starts_with('='))?;
    Some(key_end + 1)
}

fn value_ends(text: &str, at: usize) -> Vec<usize> {
    if text[at..].starts_with('"') {
        return text[at + 1..]
            .match_indices('"')
            .map(|(offset, _)| at + 1 + offset + 1)
            .collect();
    }
    let run = text[at..]
        .char_indices()
        .find(|(_, letter)| UNQUOTED_FORBIDDEN.contains(letter))
        .map_or(text.len() - at, |(offset, _)| offset);
    if run == 0 { Vec::new() } else { vec![at + run] }
}

fn subject_from(text: &str, at: usize) -> bool {
    value_start(text, at).is_some_and(|start| {
        value_ends(text, start).into_iter().any(|end| {
            end == text.len()
                || (text[end..].starts_with(SEPARATOR) && subject_from(text, end + SEPARATOR.len()))
        })
    })
}

fn is_subject(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= PUBLISHER_MAX
        && !text.starts_with(char::is_whitespace)
        && !text.ends_with(char::is_whitespace)
        && !text.contains(['\n', '\r'])
        && subject_from(text, 0)
}

impl FromStr for Publisher {
    type Err = IdentityError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if is_subject(text) {
            Ok(Self(text.to_owned()))
        } else {
            Err(IdentityError::NotSubject(text.to_owned()))
        }
    }
}

impl fmt::Display for Publisher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageName(String);

impl FromStr for PackageName {
    type Err = IdentityError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let fits = (NAME_MIN..=NAME_MAX).contains(&text.len())
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-');
        if fits {
            Ok(Self(text.to_owned()))
        } else {
            Err(IdentityError::NotPackageName(text.to_owned()))
        }
    }
}

impl fmt::Display for PackageName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub fn quad_version(version: &str) -> Result<String, IdentityError> {
    let parts: Option<Vec<u16>> = version
        .split('.')
        .map(|part| {
            part.bytes()
                .all(|byte| byte.is_ascii_digit())
                .then(|| part.parse().ok())
                .flatten()
        })
        .collect();
    match parts.as_deref() {
        Some([major, minor, patch]) => Ok(format!("{major}.{minor}.{patch}.0")),
        _ => Err(IdentityError::NotVersion(version.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_certificate_subject_is_taken_as_written() {
        for subject in [
            "CN=Kestrel Works, O=\"Kestrel, Ltd\", L=Lisbon, C=PT, OID.2.5.4.97=VATPT-1",
            "CN=Kestrel",
            "OID.0.10=Kestrel, PostalCode=1000-001, SERIALNUMBER=42",
        ] {
            assert_eq!(subject.parse::<Publisher>().unwrap().to_string(), subject);
        }
    }

    #[test]
    fn text_that_is_not_a_certificate_subject_is_refused() {
        for text in [
            "",
            "Kestrel Works",
            "XX=Kestrel",
            "CN=",
            "CN=Kestrel; O=Works",
            "CN=Kestrel\nO=Works",
            "CN=Kestrel, OID.2=Works",
            "CN=Kestrel,O=Works",
            "CN=Kestrel,    O=Works",
            " CN=Kestrel",
            "CN=Kestrel ",
            "CN=Kestrel, OID.01.2=x",
            "CN=Kestrel, O=\"Works",
            "cn=Kestrel",
        ] {
            assert_eq!(
                text.parse::<Publisher>(),
                Err(IdentityError::NotSubject(text.to_owned())),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_package_name_of_letters_digits_dots_and_dashes_is_taken() {
        assert_eq!(
            "Kestrel.Launcher-2"
                .parse::<PackageName>()
                .unwrap()
                .to_string(),
            "Kestrel.Launcher-2"
        );
    }

    #[test]
    fn a_package_name_too_short_too_long_or_with_other_characters_is_refused() {
        for text in [
            "Ks",
            &"k".repeat(51),
            "Kestrel Launcher",
            "Kestrel_Launcher",
        ] {
            assert_eq!(
                text.parse::<PackageName>(),
                Err(IdentityError::NotPackageName(text.to_owned()))
            );
        }
    }

    #[test]
    fn a_three_part_version_gains_a_zero_revision() {
        assert_eq!(quad_version("4.12.65535"), Ok("4.12.65535.0".to_owned()));
    }

    #[test]
    fn a_version_that_is_not_three_numbers_up_to_65535_is_refused() {
        for text in ["1.2", "1.2.3.4", "1.2.65536", "1.2.3-beta", "1..3"] {
            assert_eq!(
                quad_version(text),
                Err(IdentityError::NotVersion(text.to_owned()))
            );
        }
    }
}
