#[cfg(test)]
mod tests;

use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};

use unicode_segmentation::UnicodeSegmentation;

pub trait SystemLimits {
    fn length(&self, text: &OsStr) -> usize;

    fn limits(&self) -> Limits;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub name: usize,
    pub path: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    #[error("The name {} in {} is longer than this system allows", name.display(), path.display())]
    NameTooLong { path: PathBuf, name: OsString },
    #[error("The path {} is longer than this system allows", path.display())]
    PathTooLong { path: PathBuf },
}

pub fn path_fits(system: &impl SystemLimits, path: &Path) -> Result<(), PathError> {
    let limits = system.limits();
    if system.length(path.as_os_str()) > limits.path {
        return Err(PathError::PathTooLong {
            path: path.to_path_buf(),
        });
    }
    let long_name = path.components().find_map(|component| match component {
        Component::Normal(name) if system.length(name) > limits.name => Some(name),
        _ => None,
    });
    long_name.map_or(Ok(()), |name| {
        Err(PathError::NameTooLong {
            path: path.to_path_buf(),
            name: name.to_os_string(),
        })
    })
}

#[must_use]
pub fn fitting<'a>(system: &impl SystemLimits, text: &'a str, most: usize) -> &'a str {
    let mut used = 0;
    let end = text
        .char_indices()
        .find(|(at, letter)| {
            used += system.length(OsStr::new(&text[*at..at + letter.len_utf8()]));
            used > most
        })
        .map_or(text.len(), |(at, _)| at);
    &text[..end]
}

#[must_use]
pub fn characters(text: &str) -> usize {
    text.chars().count()
}

#[must_use]
pub fn first_characters(text: &str, most: usize) -> &str {
    let mut used = 0;
    let end = text
        .grapheme_indices(true)
        .find(|(_, cluster)| {
            used += cluster.chars().count();
            used > most
        })
        .map_or(text.len(), |(at, _)| at);
    &text[..end]
}
