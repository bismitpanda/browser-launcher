#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::catalog::{FoundFolder, Origin, Profile, ProfileId, Source};
use crate::launch::printable;
use crate::settings::BrowserId;
use crate::table::{Sandbox, browser};

const ADDED: &str = "added";

const SEPARATOR: char = '/';

pub trait BrowserFolder {
    fn origin(&self) -> Origin;

    fn browser(&self) -> &str;
}

impl BrowserFolder for Source {
    fn origin(&self) -> Origin {
        self.origin
    }

    fn browser(&self) -> &str {
        &self.browser
    }
}

impl BrowserFolder for FoundFolder {
    fn origin(&self) -> Origin {
        self.origin
    }

    fn browser(&self) -> &str {
        &self.browser
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named<'a, F = Source> {
    pub reference: String,
    pub source: &'a F,
    accepted: Vec<String>,
    shared: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReferenceError {
    #[error("No browser is called “{}”", printable(.text))]
    NoBrowser { text: String },
    #[error("“{}” names several browsers: {}", printable(.text), .matches.join(", "))]
    SeveralBrowsers { text: String, matches: Vec<String> },
    #[error("No profile matches “{}”", printable(.text))]
    NoProfile { text: String },
    #[error("“{}” matches several profiles: {}", printable(.text), .matches.join(", "))]
    SeveralProfiles { text: String, matches: Vec<String> },
}

#[must_use]
pub fn named<'a, F: BrowserFolder>(sources: &[&'a F]) -> Vec<Named<'a, F>> {
    let mut ids: HashMap<&str, usize> = HashMap::new();
    let mut kinds: HashMap<(&str, Option<Sandbox>), usize> = HashMap::new();
    let mut slugs: HashMap<String, usize> = HashMap::new();
    for source in sources {
        match source.origin() {
            Origin::Listed { id, sandbox, .. } => {
                *ids.entry(id).or_default() += 1;
                *kinds.entry((id, sandbox)).or_default() += 1;
            }
            Origin::Unlisted => *slugs.entry(slug(source.browser())).or_default() += 1,
            Origin::Added(_) => {}
        }
    }
    let mut accepted: Vec<Vec<String>> = sources
        .iter()
        .map(|source| match source.origin() {
            Origin::Listed { id, sandbox, place } => {
                let kind = format!("{id}.{}", kind(sandbox));
                let placed = format!("{kind}.{}", place + 1);
                [
                    (ids[id] == 1).then(|| id.to_owned()),
                    (kinds[&(id, sandbox)] == 1).then_some(kind),
                    Some(placed),
                ]
                .into_iter()
                .flatten()
                .collect()
            }
            Origin::Added(id) => vec![added_reference(id)],
            Origin::Unlisted => Vec::new(),
        })
        .collect();
    let mut taken: HashSet<String> = accepted.iter().flatten().cloned().collect();
    let unlisted: Vec<usize> = (0..sources.len())
        .filter(|at| sources[*at].origin() == Origin::Unlisted)
        .collect();
    for at in &unlisted {
        let plain = slug(sources[*at].browser());
        if slugs[&plain] == 1 && !reserved(&plain) && taken.insert(plain.clone()) {
            accepted[*at] = vec![plain];
        }
    }
    for at in unlisted {
        if accepted[at].is_empty() {
            let plain = slug(sources[at].browser());
            let numbered = (1..=taken.len() + 1)
                .map(|count: usize| format!("{plain}-{count}"))
                .find(|each| !taken.contains(each))
                .unwrap_or(plain);
            taken.insert(numbered.clone());
            accepted[at] = vec![numbered];
        }
    }
    sources
        .iter()
        .copied()
        .zip(accepted)
        .map(|(source, accepted)| Named {
            reference: accepted[0].clone(),
            source,
            shared: match source.origin() {
                Origin::Listed { id, sandbox, .. } => {
                    vec![id.to_owned(), format!("{id}.{}", kind(sandbox))]
                }
                Origin::Unlisted | Origin::Added(_) => Vec::new(),
            },
            accepted,
        })
        .collect()
}

#[must_use]
pub fn added_reference(browser: BrowserId) -> String {
    format!("{ADDED}.{}", browser.0)
}

#[must_use]
pub fn added_browser(text: &str) -> Option<BrowserId> {
    let (word, number) = text.split_once('.')?;
    if !word.eq_ignore_ascii_case(ADDED) || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    number
        .parse()
        .ok()
        .map(BrowserId)
        .filter(|browser| added_reference(*browser).eq_ignore_ascii_case(text))
}

pub fn browser_named<'n, 'a, F>(
    text: &str,
    named: &'n [Named<'a, F>],
) -> Result<&'n Named<'a, F>, ReferenceError> {
    let folded = text.to_lowercase();
    let several = |matching: Vec<&Named<'a, F>>| ReferenceError::SeveralBrowsers {
        text: text.to_owned(),
        matches: matching
            .into_iter()
            .map(|each| each.reference.clone())
            .collect(),
    };
    let matching: Vec<&Named<'a, F>> = named
        .iter()
        .filter(|each| each.accepted.contains(&folded))
        .collect();
    match matching.as_slice() {
        [one] => return Ok(one),
        [] => {}
        _ => return Err(several(matching)),
    }
    let sharing: Vec<&Named<'a, F>> = named
        .iter()
        .filter(|each| each.shared.contains(&folded))
        .collect();
    if sharing.len() > 1 {
        return Err(several(sharing));
    }
    Err(ReferenceError::NoBrowser {
        text: text.to_owned(),
    })
}

#[must_use]
pub fn profile_reference(named: &[Named<'_>], profile: &Profile) -> Option<String> {
    let holder = named
        .iter()
        .find(|each| each.source.data_dir == profile.id.data_dir)?;
    Some(format!(
        "{}{SEPARATOR}{}",
        holder.reference,
        profile_key(&profile.id)
    ))
}

#[must_use]
pub fn profile_key(profile: &ProfileId) -> String {
    let selector = Path::new(&profile.selector);
    match selector.strip_prefix(&profile.data_dir) {
        Ok(inside) if !inside.as_os_str().is_empty() => inside.to_string_lossy().into_owned(),
        _ => selector.to_string_lossy().into_owned(),
    }
}

pub fn profile_named<'p>(
    text: &str,
    named: &[Named<'_>],
    profiles: &'p [Profile],
) -> Result<&'p Profile, ReferenceError> {
    if let Some((browser_part, profile_part)) = text.split_once(SEPARATOR) {
        match browser_named(browser_part, named) {
            Ok(holder) => {
                let within = profiles
                    .iter()
                    .filter(|profile| profile.id.data_dir == holder.source.data_dir);
                return one_of(text, &within_browser(profile_part, within), named);
            }
            Err(ReferenceError::NoBrowser { .. }) => {}
            Err(several) => return Err(several),
        }
    }
    let folded = text.to_lowercase();
    let matching: Vec<&Profile> = profiles
        .iter()
        .filter(|profile| key_matches(profile, &folded) || name_matches(profile, &folded))
        .collect();
    one_of(text, &matching, named)
}

fn within_browser<'p>(part: &str, profiles: impl Iterator<Item = &'p Profile>) -> Vec<&'p Profile> {
    let profiles: Vec<&Profile> = profiles.collect();
    if let Some(exact) = profiles.iter().find(|profile| {
        profile_key(&profile.id) == part || profile.id.selector.to_str() == Some(part)
    }) {
        return vec![exact];
    }
    let folded = part.to_lowercase();
    let keys: Vec<&Profile> = profiles
        .iter()
        .copied()
        .filter(|profile| key_matches(profile, &folded))
        .collect();
    if !keys.is_empty() {
        return keys;
    }
    profiles
        .into_iter()
        .filter(|profile| name_matches(profile, &folded))
        .collect()
}

fn one_of<'p>(
    text: &str,
    matching: &[&'p Profile],
    named: &[Named<'_>],
) -> Result<&'p Profile, ReferenceError> {
    match matching {
        [one] => Ok(one),
        [] => Err(ReferenceError::NoProfile {
            text: text.to_owned(),
        }),
        several => Err(ReferenceError::SeveralProfiles {
            text: text.to_owned(),
            matches: several
                .iter()
                .filter_map(|profile| profile_reference(named, profile))
                .collect(),
        }),
    }
}

fn key_matches(profile: &Profile, folded: &str) -> bool {
    profile_key(&profile.id).to_lowercase() == folded
        || profile.id.selector.to_string_lossy().to_lowercase() == folded
}

fn name_matches(profile: &Profile, folded: &str) -> bool {
    profile.name.to_lowercase() == folded
        || profile
            .local_name
            .as_ref()
            .is_some_and(|own| own.to_lowercase() == folded)
}

const fn kind(sandbox: Option<Sandbox>) -> &'static str {
    match sandbox {
        None => "native",
        Some(Sandbox::Flatpak) => "flatpak",
        Some(Sandbox::Snap) => "snap",
    }
}

fn slug(name: &str) -> String {
    let lowered = name.to_lowercase();
    let words: Vec<&str> = lowered
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        "browser".to_owned()
    } else {
        words.join("-")
    }
}

fn reserved(slug: &str) -> bool {
    slug == ADDED || browser(slug).is_some()
}
