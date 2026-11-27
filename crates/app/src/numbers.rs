#[cfg(test)]
mod tests;

use std::ops::Range;
use std::time::Duration;

use gpui_kit::{Pixels, px};

const SLACK: Pixels = px(1.);

#[must_use]
pub fn rows_in_view(
    lines: impl IntoIterator<Item = (Pixels, bool)>,
    top: Pixels,
    scrolled: Pixels,
    height: Pixels,
) -> Range<usize> {
    let bottom = (height > Pixels::ZERO).then(|| scrolled + height);
    let (mut row, mut at) = (0, top);
    let (mut first, mut end) = (None, 0);
    for (tall, tiles) in lines {
        if tiles {
            let seen = at + SLACK >= scrolled && bottom.is_none_or(|bottom| at < bottom);
            if seen {
                first.get_or_insert(row);
                end = row + 1;
            }
            row += 1;
        }
        at += tall;
    }
    first.map_or(0..0, |first| first..end)
}

pub const SHOWN_AFTER: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Primary {
    #[default]
    Up,
    Waiting,
    Shown,
    Spent,
}

impl Primary {
    #[must_use]
    pub const fn modifiers(self, primary_alone: bool) -> Self {
        match (self, primary_alone) {
            (_, false) => Self::Up,
            (Self::Up, true) => Self::Waiting,
            (held, true) => held,
        }
    }

    #[must_use]
    pub const fn waited(self) -> Self {
        match self {
            Self::Waiting => Self::Shown,
            held => held,
        }
    }

    #[must_use]
    pub const fn key(self) -> Self {
        match self {
            Self::Up => Self::Up,
            Self::Waiting | Self::Shown | Self::Spent => Self::Spent,
        }
    }

    #[must_use]
    pub const fn shown(self) -> bool {
        matches!(self, Self::Shown)
    }
}
