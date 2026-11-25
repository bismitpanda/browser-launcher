use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::str::Utf8Error;

use crate::firefox::profile::{
    FirefoxProfile, ListedProfiles, SkippedProfile, name_from_directory, relative_directory,
};

const BYTE_ORDER_MARK: char = '\u{feff}';
const PROFILE_SECTION_PREFIX: &str = "Profile";
const INSTALL_SECTION_PREFIX: &str = "Install";

type Section<'a> = HashMap<&'a str, &'a str>;

#[derive(Debug, thiserror::Error)]
pub enum ProfilesIniError {
    #[error("The browser’s profile file is not text")]
    NotText(#[source] Utf8Error),
    #[error("The browser’s profile file holds no sections")]
    NoSection,
}

pub fn parse_profiles_ini(
    bytes: &[u8],
    browser_dir: &Path,
) -> Result<ListedProfiles, ProfilesIniError> {
    let text = std::str::from_utf8(bytes).map_err(ProfilesIniError::NotText)?;
    let sections = sections(text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text));
    if sections.is_empty() {
        return Err(ProfilesIniError::NoSection);
    }

    let install_defaults: Vec<&str> = sections
        .iter()
        .filter(|(name, _)| name.starts_with(INSTALL_SECTION_PREFIX))
        .filter_map(|(_, section)| section.get("Default").copied())
        .collect();

    let mut profile_sections: Vec<(usize, &str, &Section<'_>)> = sections
        .iter()
        .filter_map(|(name, section)| {
            let path = section
                .get("Path")
                .copied()
                .filter(|path| !path.is_empty())?;
            Some((profile_number(name)?, path, section))
        })
        .collect();
    profile_sections.sort_by_key(|(number, _, _)| *number);
    let mut listed = ListedProfiles::default();
    for (_, path, section) in profile_sections {
        match read_profile(path, section, browser_dir, &install_defaults) {
            Ok(profile) => listed.profiles.push(profile),
            Err(skipped) => listed.skipped.push(skipped),
        }
    }
    Ok(listed)
}

fn sections(text: &str) -> HashMap<&str, Section<'_>> {
    let mut sections: HashMap<&str, Section<'_>> = HashMap::new();
    let mut current = None;
    for line in text.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[') {
            current = header.strip_suffix(']');
            if let Some(name) = current {
                sections.entry(name).or_default();
            }
        } else if let (Some(name), Some((key, value))) = (current, line.split_once('=')) {
            sections
                .entry(name)
                .or_default()
                .insert(key.trim(), value.trim());
        }
    }
    sections
}

fn profile_number(section_name: &str) -> Option<usize> {
    let digits = section_name.strip_prefix(PROFILE_SECTION_PREFIX)?;
    let number: usize = digits.parse().ok()?;
    (number.to_string() == digits).then_some(number)
}

fn read_profile(
    path: &str,
    section: &Section<'_>,
    browser_dir: &Path,
    install_defaults: &[&str],
) -> Result<FirefoxProfile, SkippedProfile> {
    let marked_absolute = section.get("IsRelative").copied() == Some("0");
    let directory = if marked_absolute {
        PathBuf::from(path)
    } else {
        relative_directory(browser_dir, path)
    };
    let name = section
        .get("Name")
        .copied()
        .filter(|name| !name.is_empty())
        .map_or_else(|| name_from_directory(&directory, path), str::to_owned);
    if marked_absolute && !directory.is_absolute() {
        return Err(SkippedProfile {
            name,
            written: path.to_owned(),
        });
    }

    Ok(FirefoxProfile {
        name,
        is_default: section.get("Default").copied() == Some("1")
            || install_defaults.contains(&path),
        directory,
        avatar: None,
        theme_foreground: None,
        theme_background: None,
    })
}
