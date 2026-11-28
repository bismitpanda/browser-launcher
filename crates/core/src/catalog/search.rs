#[cfg(test)]
mod tests;

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use crate::catalog::fold::{fold, folded};
use crate::catalog::profile::Profile;
use crate::catalog::sort::name_key;

pub const LONGEST_QUERY: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found<'a> {
    pub profile: &'a Profile,
    pub emphasis: Vec<Range<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    NameStart,
    WordStart,
    InName,
    Elsewhere,
}

impl Place {
    const fn weight(self) -> usize {
        match self {
            Self::NameStart => 1,
            Self::WordStart => 2,
            Self::InName => 3,
            Self::Elsewhere => 4,
        }
    }
}

#[must_use]
pub fn search<'a>(query: &str, profiles: impl IntoIterator<Item = &'a Profile>) -> Vec<Found<'a>> {
    let Some(words) = words_to_match(query) else {
        return Vec::new();
    };
    let mut ranked: Vec<(usize, Found<'a>)> = profiles
        .into_iter()
        .filter_map(|profile| ranked(profile, &words))
        .collect();
    ranked.sort_by_cached_key(|(sum, found)| (*sum, name_key(found.profile)));
    ranked.into_iter().map(|(_, found)| found).collect()
}

fn words_to_match(query: &str) -> Option<Vec<String>> {
    (query.chars().count() <= LONGEST_QUERY).then(|| query.split_whitespace().map(fold).collect())
}

fn elsewhere(profile: &Profile) -> [Option<&str>; 4] {
    [
        profile.account.as_deref(),
        profile.account_name.as_deref(),
        Some(&profile.browser),
        profile.local_name.as_ref().map(|_| profile.name.as_str()),
    ]
}

fn ranked<'a>(profile: &'a Profile, words: &[String]) -> Option<(usize, Found<'a>)> {
    let name = folded(profile.shown_name());
    let others: Vec<String> = elsewhere(profile).into_iter().flatten().map(fold).collect();
    let mut sum = 0;
    let mut letters = Vec::new();
    for word in words {
        if let Some((place, at)) = in_name(&name.text, word) {
            sum += place.weight();
            letters.extend(
                name.origins
                    .get(at..at + word.len())
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
        } else if others.iter().any(|text| text.contains(word.as_str())) {
            sum += Place::Elsewhere.weight();
        } else {
            return None;
        }
    }
    Some((
        sum,
        Found {
            profile,
            emphasis: merged(whole_letters(profile.shown_name(), letters)),
        },
    ))
}

fn in_name(name: &str, word: &str) -> Option<(Place, usize)> {
    name.char_indices()
        .map(|(at, _)| at)
        .chain([name.len()])
        .filter(|&at| name[at..].starts_with(word))
        .map(|at| (place_at(name, at), at))
        .min()
}

fn place_at(name: &str, at: usize) -> Place {
    match name[..at].chars().next_back() {
        None => Place::NameStart,
        Some(before) if !before.is_alphanumeric() => Place::WordStart,
        Some(_) => Place::InName,
    }
}

fn whole_letters(name: &str, ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    let clusters: Vec<Range<usize>> = name
        .grapheme_indices(true)
        .map(|(start, cluster)| start..start + cluster.len())
        .collect();
    ranges
        .into_iter()
        .filter_map(|range| {
            clusters
                .iter()
                .find(|cluster| cluster.contains(&range.start))
                .cloned()
        })
        .collect()
}

fn merged(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = range.end,
            _ => merged.push(range),
        }
    }
    merged
}
