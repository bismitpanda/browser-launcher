#[cfg(test)]
mod tests;

use browser_launcher_core::launch::{Link, LinkParts};
use gpui_kit::{FontWeight, Pixels};

const ELLIPSIS: &str = "…";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub scheme: String,
    pub domain: String,
    pub rest: String,
}

#[must_use]
pub fn fitted(link: &Link, room: Pixels, measure: impl Fn(&str, FontWeight) -> Pixels) -> Address {
    let LinkParts {
        scheme,
        host,
        port,
        path,
    } = link.parts();
    let plain = |text: &str| measure(text, FontWeight::NORMAL);
    let strong = |text: &str| measure(text, FontWeight::MEDIUM);
    let address = |domain: String, path: &str| Address {
        scheme: scheme.to_owned(),
        domain,
        rest: format!("{port}{path}"),
    };
    let kept = plain(scheme) + strong(host) + plain(port);
    if path.is_empty() || kept + plain(path) <= room {
        return address(host.to_owned(), path);
    }
    if kept + plain(ELLIPSIS) <= room {
        let cut = |end: usize| format!("{}{ELLIPSIS}", &path[..end]);
        let ends: Vec<usize> = path.char_indices().map(|(at, _)| at).collect();
        let fitting = ends.partition_point(|end| kept + plain(&cut(*end)) <= room);
        return address(host.to_owned(), &cut(ends[fitting.saturating_sub(1)]));
    }
    let around = plain(scheme) + plain(port) + plain(ELLIPSIS);
    let cut = |start: usize| format!("{ELLIPSIS}{}", &host[start..]);
    let starts: Vec<usize> = host
        .char_indices()
        .map(|(at, _)| at)
        .skip(1)
        .chain([host.len()])
        .collect();
    let fitting = starts.partition_point(|start| around + strong(&cut(*start)) > room);
    let start = starts.get(fitting).copied().unwrap_or(host.len());
    address(cut(start), ELLIPSIS)
}

#[must_use]
pub fn fitted_middle(text: &str, room: Pixels, measure: impl Fn(&str) -> Pixels) -> String {
    cut_middle(text, room, |kept| kept / 3, measure)
}

#[must_use]
pub fn fitted_keeping_end(text: &str, room: Pixels, measure: impl Fn(&str) -> Pixels) -> String {
    cut_middle(text, room, |kept| kept * 2 / 3, measure)
}

#[must_use]
pub fn fitted_longest_word(text: &str, room: Pixels, measure: impl Fn(&str) -> Pixels) -> String {
    if measure(text) <= room {
        return text.to_owned();
    }
    let Some((start, word)) = text
        .split(' ')
        .scan(0, |at, word| {
            let start = *at;
            *at += word.len() + 1;
            Some((start, word))
        })
        .max_by_key(|(_, word)| word.len())
    else {
        return text.to_owned();
    };
    let (before, after) = (&text[..start], &text[start + word.len()..]);
    let left = room - measure(&format!("{before}{after}"));
    format!(
        "{before}{}{after}",
        fitted_keeping_end(word, left, &measure)
    )
}

fn cut_middle(
    text: &str,
    room: Pixels,
    tail_of: impl Fn(usize) -> usize,
    measure: impl Fn(&str) -> Pixels,
) -> String {
    if measure(text) <= room {
        return text.to_owned();
    }
    let letters: Vec<char> = text.chars().collect();
    let cut = |kept: usize| {
        let tail = tail_of(kept);
        let head = kept - tail;
        let mut shown: String = letters[..head].iter().collect();
        shown.push_str(ELLIPSIS);
        shown.extend(&letters[letters.len() - tail..]);
        shown
    };
    let counts: Vec<usize> = (0..letters.len()).collect();
    let fitting = counts.partition_point(|kept| measure(&cut(*kept)) <= room);
    cut(fitting.saturating_sub(1))
}
