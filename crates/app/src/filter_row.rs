#[cfg(test)]
mod tests;

use std::iter;

use browser_launcher_core::layout::Layout;
use browser_launcher_core::session::Filter;
use gpui_kit::Pixels;
use gpui_kit::assets::IconName;

use crate::assets::folder_icon;
use crate::metrics::{
    EDGE_FADE, EDGE_GAP, FILTER_ON_LINE_MOST, LINE, SEGMENT, SPACE_2XS, SPACE_M, SPACE_XL, SPACE_XS,
};
use crate::text::shown;

const EVERY: &str = "All";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub filter: Filter,
    pub label: String,
    pub icon: IconName,
}

#[must_use]
pub fn entries(layout: &Layout) -> Vec<Entry> {
    if layout.folders.is_empty() {
        return Vec::new();
    }
    let every = Entry {
        filter: Filter::Every,
        label: EVERY.to_owned(),
        icon: IconName::LayoutGrid,
    };
    let folders = layout.folders.iter().map(|folder| Entry {
        filter: Filter::Folder(folder.id),
        label: shown(&folder.name),
        icon: folder_icon(folder.icon),
    });
    iter::once(every).chain(folders).collect()
}

#[must_use]
pub fn surviving(selected: Filter, layout: &Layout) -> Filter {
    match selected {
        Filter::Folder(folder) if layout.folder(folder).is_none() => Filter::Every,
        kept => kept,
    }
}

#[must_use]
pub fn kept(widths: &[Pixels], gap: Pixels, room: Pixels, more: impl Fn(usize) -> Pixels) -> usize {
    let span = |count: usize| {
        widths[..count]
            .iter()
            .fold(Pixels::ZERO, |total, width| total + *width + gap)
    };
    if span(widths.len()) <= room + gap {
        return widths.len();
    }
    (1..widths.len())
        .rev()
        .find(|count| span(*count) + more(widths.len() - count) <= room)
        .unwrap_or(1)
}

#[must_use]
pub fn room(line: Pixels, label: Option<Pixels>) -> Pixels {
    let beside = label.map_or(line, |label| {
        (line - SPACE_M - label - SPACE_XL).min(FILTER_ON_LINE_MOST)
    });
    beside - SPACE_2XS * 2.
}

#[must_use]
pub fn filter_lift() -> Pixels {
    (SEGMENT - LINE) / 2.
}

#[must_use]
pub fn line_top(tight: bool) -> Pixels {
    if tight {
        SPACE_XL
    } else {
        SPACE_XL + filter_lift()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    Line,
    Bar,
}

#[must_use]
pub fn edge_band(under: Under, tight: bool) -> Pixels {
    match under {
        Under::Line => EDGE_GAP - (label_line(tight, true) - (SEGMENT - filter_lift())),
        Under::Bar => EDGE_GAP,
    }
}

#[must_use]
pub fn edge_depth(under: Under, tight: bool) -> Pixels {
    edge_band(under, tight) + EDGE_FADE
}

#[must_use]
pub fn revealed_at(row: Pixels, scrolled: Pixels, depth: Pixels) -> Option<Pixels> {
    (row - scrolled < depth).then(|| (row - depth).max(Pixels::ZERO))
}

#[must_use]
pub fn edge_shown(scrolled: Pixels) -> f32 {
    (f32::from(scrolled) / f32::from(EDGE_GAP + EDGE_FADE)).clamp(0., 1.)
}

#[must_use]
pub fn label_line(tight: bool, filtered: bool) -> Pixels {
    let line = LINE + if tight { SPACE_XS } else { SPACE_M };
    if filtered {
        line.max(LINE + filter_lift())
    } else {
        line
    }
}

#[must_use]
pub fn pinned_away(scrolled: Pixels, pin_rows: usize, row: Pixels) -> bool {
    pin_rows > 0 && scrolled >= row * f32::from(u16::try_from(pin_rows).unwrap_or(u16::MAX))
}

#[must_use]
pub fn filter_room_at(slid: f32, beside_label: Pixels, whole: Pixels) -> Pixels {
    beside_label + (whole - beside_label) * slid
}

#[must_use]
pub fn filter_left(slid: f32, line: Pixels, width: Pixels) -> Pixels {
    (line - width) * (1. - slid)
}

#[must_use]
pub fn label_shows(slid: f32) -> bool {
    slid <= 0.
}

#[must_use]
pub fn line_label(text: Option<&str>, slid: f32) -> String {
    text.filter(|_| label_shows(slid))
        .unwrap_or_default()
        .to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinePlace {
    Fixed,
    Scrolls,
    Absent,
}

#[must_use]
pub const fn line_place(label: bool, filter: bool) -> LinePlace {
    match (label, filter) {
        (_, true) => LinePlace::Fixed,
        (true, false) => LinePlace::Scrolls,
        (false, false) => LinePlace::Absent,
    }
}
