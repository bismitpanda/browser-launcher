#[cfg(test)]
mod tests;

use std::iter;
use std::ops::Range;

use crate::catalog::{Profile, ProfileId};
use crate::launch::Link;
use crate::layout::{Layout, Site};
use crate::session::view::View;

pub const NUMBERED: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Left,
    Right,
    Up,
    Down,
}

#[must_use]
pub fn default_selection<'a>(
    view: &View<'a>,
    layout: &Layout,
    link: Option<&Link>,
) -> Option<&'a Profile> {
    let shown = view.profiles();
    let last_opened = match view {
        View::Zones { .. } => link.and_then(|link| layout.last_opened_for(&link.host())),
        View::Matches(_) => None,
    };
    last_opened
        .and_then(|id| shown.iter().find(|profile| profile.id == *id))
        .or_else(|| shown.first())
        .copied()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arriving {
    ByRule(ProfileId),
    Awaited,
    Ask,
    RuleUnread,
    RuleGone,
}

#[must_use]
pub fn arriving(
    link: &Link,
    layout: &Layout,
    profiles: &[Profile],
    dropped_rules: &[Site],
) -> Arriving {
    let host = link.host();
    match layout.rule_for(&host) {
        Some(ruled) if profiles.iter().any(|profile| profile.id == *ruled) => {
            Arriving::ByRule(ruled.clone())
        }
        Some(_) => Arriving::RuleUnread,
        None if dropped_rules.iter().any(|rule| rule.host == host) => Arriving::RuleGone,
        None => Arriving::Ask,
    }
}

#[must_use]
pub fn kept<'a>(
    selected: Option<&ProfileId>,
    view: &View<'a>,
    layout: &Layout,
    link: Option<&Link>,
) -> Option<&'a Profile> {
    selected
        .and_then(|id| {
            view.profiles()
                .into_iter()
                .find(|profile| profile.id == *id)
        })
        .or_else(|| default_selection(view, layout, link))
}

#[must_use]
pub fn moved<'a>(
    view: &View<'a>,
    columns: usize,
    selected: &ProfileId,
    step: Step,
) -> Option<&'a Profile> {
    let rows = rows(view, columns);
    let (row, column) = rows.iter().enumerate().find_map(|(row, items)| {
        items
            .iter()
            .position(|profile| profile.id == *selected)
            .map(|column| (row, column))
    })?;
    let (row, column) = match step {
        Step::Right if column + 1 < rows[row].len() => (row, column + 1),
        Step::Right if row + 1 < rows.len() => (row + 1, 0),
        Step::Left if column > 0 => (row, column - 1),
        Step::Left if row > 0 => (row - 1, rows[row - 1].len() - 1),
        Step::Down if row + 1 < rows.len() => (row + 1, column.min(rows[row + 1].len() - 1)),
        Step::Up if row > 0 => (row - 1, column.min(rows[row - 1].len() - 1)),
        _ => (row, column),
    };
    Some(rows[row][column])
}

#[must_use]
pub fn numbered<'a>(view: &View<'a>, columns: usize, in_view: Range<usize>) -> Vec<&'a Profile> {
    rows(view, columns)
        .into_iter()
        .enumerate()
        .filter(|(row, _)| in_view.contains(row))
        .flat_map(|(_, row)| row)
        .take(NUMBERED)
        .collect()
}

fn rows<'a>(view: &View<'a>, columns: usize) -> Vec<Vec<&'a Profile>> {
    let columns = columns.max(1);
    match view {
        View::Zones { quick, rest } => iter::once(quick.clone())
            .filter(|quick| !quick.is_empty())
            .chain(rest.chunks(columns).map(<[&Profile]>::to_vec))
            .collect(),
        View::Matches(_) => view
            .profiles()
            .chunks(columns)
            .map(<[&Profile]>::to_vec)
            .collect(),
    }
}
