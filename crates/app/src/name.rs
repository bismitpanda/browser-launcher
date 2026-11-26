#[cfg(test)]
mod tests;

use std::cmp::Ordering;

use gpui_kit::Pixels;

const ELLIPSIS: char = '…';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Whole,
    Cut,
    CutOnOneLine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameLines {
    pub text: String,
    pub kept: usize,
    pub fit: Fit,
}

#[must_use]
pub fn lay_out(
    name: &str,
    width: Pixels,
    measure: impl Fn(&str) -> Pixels,
    breaks_inside: impl Fn(&str) -> bool,
) -> NameLines {
    let fits = |text: &str| measure(text) <= width;
    let whole = |text: String, fit| NameLines {
        text,
        kept: name.len(),
        fit,
    };
    if fits(name) {
        return whole(name.to_owned(), Fit::Whole);
    }
    let first = name.split(' ').next().unwrap_or(name);
    if !fits(first) {
        let ends: Vec<usize> = first
            .char_indices()
            .map(|(at, _)| at)
            .skip(1)
            .chain([first.len()])
            .collect();
        let fitting = ends.partition_point(|end| fits(&first[..*end]));
        if !breaks_inside(&first[..ends[fitting.saturating_sub(1)]]) {
            return whole(name.to_owned(), Fit::CutOnOneLine);
        }
    }
    let spaces: Vec<usize> = name.match_indices(' ').map(|(at, _)| at).collect();
    let balanced = spaces
        .iter()
        .filter_map(|at| {
            let longer = measure(&name[..*at]).max(measure(&name[at + 1..]));
            (longer <= width).then_some((*at, longer))
        })
        .min_by(|one, other| one.1.partial_cmp(&other.1).unwrap_or(Ordering::Equal));
    if let Some((at, _)) = balanced {
        let mut lines = name.to_owned();
        lines.replace_range(at..=at, "\n");
        return whole(lines, Fit::Whole);
    }
    let clamped = spaces
        .iter()
        .rev()
        .find(|at| fits(&name[..**at]))
        .and_then(|first| {
            let rest = &name[first + 1..];
            rest.match_indices(' ')
                .map(|(at, _)| at)
                .rev()
                .find(|end| fits(&format!("{}{ELLIPSIS}", &rest[..*end])))
                .map(|end| NameLines {
                    text: format!("{}\n{}{ELLIPSIS}", &name[..*first], &rest[..end]),
                    kept: first + 1 + end,
                    fit: Fit::Cut,
                })
        });
    clamped.unwrap_or_else(|| whole(name.to_owned(), Fit::Cut))
}
