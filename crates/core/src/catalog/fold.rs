use std::iter;
use std::ops::{Range, RangeInclusive};

use unicode_normalization::char::decompose_canonical;

const DIACRITICS: [RangeInclusive<char>; 5] = [
    '\u{0300}'..='\u{036F}',
    '\u{1AB0}'..='\u{1AFF}',
    '\u{1DC0}'..='\u{1DFF}',
    '\u{20D0}'..='\u{20FF}',
    '\u{FE20}'..='\u{FE2F}',
];

pub(super) struct Folded {
    pub text: String,
    pub origins: Vec<Range<usize>>,
}

#[must_use]
pub fn fold(text: &str) -> String {
    folded(text).text
}

pub(super) fn folded(text: &str) -> Folded {
    let mut folded = Folded {
        text: String::new(),
        origins: Vec::new(),
    };
    for (start, letter) in text.char_indices() {
        let origin = start..start + letter.len_utf8();
        for lower in letter.to_lowercase() {
            decompose_canonical(lower, |part| {
                if DIACRITICS.iter().any(|block| block.contains(&part)) {
                    return;
                }
                let part = if part == 'ς' { 'σ' } else { part };
                folded.text.push(part);
                folded
                    .origins
                    .extend(iter::repeat_n(origin.clone(), part.len_utf8()));
            });
        }
    }
    folded
}
