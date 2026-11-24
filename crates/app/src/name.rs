#[cfg(test)]
mod tests;

use std::cmp::Ordering;

use gpui_kit::Pixels;

const ELLIPSIS: char = '…';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameLines {
    pub text: String,
    pub kept: usize,
    pub cut: bool,
}

#[must_use]
pub fn lay_out(name: &str, width: Pixels, measure: impl Fn(&str) -> Pixels) -> NameLines {
    let fits = |text: &str| measure(text) <= width;
    let whole = |text: String, cut| NameLines {
        text,
        kept: name.len(),
        cut,
    };
    if fits(name) {
        return whole(name.to_owned(), false);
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
        return whole(lines, false);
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
                    cut: true,
                })
        });
    clamped.unwrap_or_else(|| whole(name.to_owned(), true))
}
