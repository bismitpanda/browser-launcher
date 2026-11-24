#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::path::Path;

const ELLIPSIS: char = '…';

const HIDDEN: [char; 15] = [
    '\u{00AD}', '\u{061C}', '\u{200B}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}',
    '\u{202D}', '\u{202E}', '\u{2060}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
];

const JOINERS: [char; 3] = ['\u{200C}', '\u{200D}', '\u{FEFF}'];

#[must_use]
pub fn shown(text: &str) -> String {
    let mut cleaned = String::with_capacity(text.len());
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '\r' if letters.peek() == Some(&'\n') => {}
            '\n' | '\r' | '\t' => cleaned.push(' '),
            '\u{FEFF}' => {}
            letter if letter.is_control() || HIDDEN.contains(&letter) => {}
            letter => cleaned.push(letter),
        }
    }
    cleaned
}

#[must_use]
pub fn drawable(text: &str) -> bool {
    text.chars().any(|letter| {
        !letter.is_whitespace()
            && !letter.is_control()
            && !HIDDEN.contains(&letter)
            && !JOINERS.contains(&letter)
            && !('\u{FE00}'..='\u{FE0F}').contains(&letter)
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub text: String,
    pub stand_in: bool,
}

#[must_use]
pub fn label(name: &str, selector: &OsStr) -> Label {
    let key = Path::new(selector)
        .file_name()
        .unwrap_or(selector)
        .to_string_lossy();
    if drawable(name) && name != key {
        return Label {
            text: shown(name),
            stand_in: false,
        };
    }
    Label {
        text: shown(&key),
        stand_in: true,
    }
}

#[must_use]
pub fn clipped(text: &str, most: usize) -> String {
    let shown = shown(text);
    if shown.chars().count() <= most {
        return shown;
    }
    let mut cut: String = shown.chars().take(most.saturating_sub(1)).collect();
    cut.truncate(cut.trim_end().len());
    cut.push(ELLIPSIS);
    cut
}
