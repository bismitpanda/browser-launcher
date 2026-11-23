use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::str::Utf8Error;

use crate::firefox::profile::FirefoxProfile;

const BYTE_ORDER_MARK: char = '\u{feff}';
const PROFILE_SECTION_PREFIX: &str = "Profile";
const INSTALL_SECTION_PREFIX: &str = "Install";

type Section<'a> = HashMap<&'a str, &'a str>;

#[derive(Debug, thiserror::Error)]
pub enum ProfilesIniError {
    #[error("The browser's profile file is not text")]
    NotText(#[source] Utf8Error),
    #[error("The browser's profile file holds no sections")]
    NoSection,
}

pub fn parse_profiles_ini(
    bytes: &[u8],
    browser_dir: &Path,
) -> Result<Vec<FirefoxProfile>, ProfilesIniError> {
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

    let mut profiles: Vec<FirefoxProfile> = sections
        .iter()
        .filter_map(|(name, section)| {
            read_profile(
                profile_number(name)?,
                section,
                browser_dir,
                &install_defaults,
            )
        })
        .collect();
    profiles.sort_by_key(|profile| profile.browser_order);
    Ok(profiles)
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
    browser_order: usize,
    section: &Section<'_>,
    browser_dir: &Path,
    install_defaults: &[&str],
) -> Option<FirefoxProfile> {
    let path = section
        .get("Path")
        .copied()
        .filter(|path| !path.is_empty())?;
    let directory = if section.get("IsRelative").copied() == Some("0") {
        PathBuf::from(path)
    } else {
        path.split('/')
            .fold(browser_dir.to_path_buf(), |directory, component| {
                directory.join(component)
            })
    };
    let name = section
        .get("Name")
        .copied()
        .filter(|name| !name.is_empty())
        .map_or_else(
            || {
                directory.file_name().map_or_else(
                    || path.to_owned(),
                    |last| last.to_string_lossy().into_owned(),
                )
            },
            str::to_owned,
        );

    Some(FirefoxProfile {
        name,
        is_default: section.get("Default").copied() == Some("1")
            || install_defaults.contains(&path),
        store_id: section
            .get("StoreID")
            .filter(|store_id| !store_id.is_empty())
            .map(|store_id| (*store_id).to_owned()),
        directory,
        browser_order,
    })
}
