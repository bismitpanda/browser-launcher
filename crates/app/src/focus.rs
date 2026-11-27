#[cfg(test)]
mod tests;

use gpui_kit::{Bounds, Pixels};

use crate::metrics::REVEAL_MARGIN;

#[must_use]
pub const fn after_removal(position: usize, left: usize) -> Option<usize> {
    if position < left {
        Some(position)
    } else if left > 0 {
        Some(left - 1)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub top: Pixels,
    pub bottom: Pixels,
}

#[must_use]
pub fn revealing(control: Span, viewport: Span, offset: Pixels, lowest: Pixels) -> Option<Pixels> {
    let moved = if control.top < viewport.top + REVEAL_MARGIN {
        offset + (viewport.top + REVEAL_MARGIN - control.top)
    } else if control.bottom > viewport.bottom - REVEAL_MARGIN {
        offset - (control.bottom - (viewport.bottom - REVEAL_MARGIN))
    } else {
        return None;
    };
    Some(moved.min(Pixels::ZERO).max(lowest))
}

#[must_use]
pub fn wholly_inside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.left() >= outer.left()
        && inner.top() >= outer.top()
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}
