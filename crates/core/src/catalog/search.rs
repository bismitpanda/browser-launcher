#[cfg(test)]
mod tests;

use std::cmp::Reverse;
use std::iter;
use std::ops::Range;

use frizbee::{Config, Matcher};
use unicode_segmentation::UnicodeSegmentation;

use crate::catalog::fold::{Folded, fold, folded};
use crate::catalog::profile::Profile;
use crate::catalog::sort::name_key;

pub const LONGEST_QUERY: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found<'a> {
    pub profile: &'a Profile,
    pub emphasis: Vec<Range<usize>>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    score: u32,
    words_in_name: usize,
}

struct Candidate<'a> {
    profile: &'a Profile,
    name: Folded,
    others: Vec<String>,
}

struct Word {
    letters: String,
    matcher: Matcher,
}

#[must_use]
pub fn search<'a>(query: &str, profiles: impl IntoIterator<Item = &'a Profile>) -> Vec<Found<'a>> {
    let candidates: Vec<Candidate<'a>> = profiles
        .into_iter()
        .map(|profile| Candidate {
            profile,
            name: folded(profile.shown_name()),
            others: elsewhere(profile).into_iter().flatten().map(fold).collect(),
        })
        .collect();
    let longest = candidates
        .iter()
        .flat_map(|candidate| iter::once(&candidate.name.text).chain(&candidate.others))
        .map(|field| field.chars().count())
        .max()
        .unwrap_or(0);
    let Some(letters) = words_to_match(query, longest) else {
        return Vec::new();
    };
    let config = Config::default().max_typos(Some(0));
    let mut words: Vec<Word> = letters
        .into_iter()
        .map(|letters| Word {
            matcher: Matcher::new(letters.as_str(), &config),
            letters,
        })
        .collect();
    let mut ranked: Vec<(Rank, Found<'a>)> = candidates
        .iter()
        .filter_map(|candidate| ranked(candidate, &mut words))
        .collect();
    ranked.sort_by_cached_key(|(rank, found)| (Reverse(*rank), name_key(found.profile)));
    ranked.into_iter().map(|(_, found)| found).collect()
}

fn words_to_match(query: &str, longest: usize) -> Option<Vec<String>> {
    if query.chars().count() > LONGEST_QUERY {
        return None;
    }
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    words
        .iter()
        .all(|word| word.chars().count() <= longest)
        .then_some(words)
}

fn elsewhere(profile: &Profile) -> [Option<&str>; 4] {
    [
        profile.account.as_deref(),
        profile.account_name.as_deref(),
        Some(&profile.browser),
        profile.local_name.as_ref().map(|_| profile.name.as_str()),
    ]
}

fn ranked<'a>(candidate: &Candidate<'a>, words: &mut [Word]) -> Option<(Rank, Found<'a>)> {
    let name = &candidate.name;
    let mut rank = Rank::default();
    let mut letters = Vec::new();
    for word in words {
        let in_name = word.matcher.match_one_indices(&name.text, 0);
        let elsewhere = candidate
            .others
            .iter()
            .filter_map(|field| word.matcher.match_one(field, 0))
            .map(|found| found.score)
            .max();
        let best = in_name.as_ref().map(|found| found.score).max(elsewhere)?;
        rank.score += u32::from(best);
        if let Some(found) = in_name.filter(|found| found.score == best) {
            rank.words_in_name += 1;
            let traced: Vec<usize> = found
                .indices
                .into_iter()
                .filter_map(|byte| usize::try_from(byte).ok())
                .collect();
            let letters_traced = traced
                .iter()
                .filter(|&&byte| name.text.is_char_boundary(byte))
                .count();
            let bytes = if letters_traced < word.letters.chars().count() {
                in_order(&name.text, &word.letters)
            } else {
                traced
            };
            letters.extend(
                bytes
                    .into_iter()
                    .filter_map(|byte| name.origins.get(byte))
                    .cloned(),
            );
        }
    }
    Some((
        rank,
        Found {
            profile: candidate.profile,
            emphasis: merged(whole_letters(candidate.profile.shown_name(), letters)),
        },
    ))
}

fn in_order(text: &str, word: &str) -> Vec<usize> {
    let mut wanted = word.chars().peekable();
    let mut bytes = Vec::new();
    for (start, letter) in text.char_indices() {
        if wanted.peek() == Some(&letter) {
            wanted.next();
            bytes.extend(start..start + letter.len_utf8());
        }
    }
    bytes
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
