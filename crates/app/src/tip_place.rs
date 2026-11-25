#[cfg(test)]
mod tests;

use gpui_kit::{Bounds, Pixels, Size};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub window: Size<Pixels>,
    pub floor: Pixels,
    pub margin: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Across {
    Centre(Pixels),
    Left(Pixels),
    Right(Pixels),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Down {
    BottomAt(Pixels),
    TopAt(Pixels),
}

#[must_use]
pub fn placed(
    over: Bounds<Pixels>,
    size: Size<Pixels>,
    lift: Pixels,
    room: Room,
    toward: Side,
) -> (Across, Down) {
    let Room {
        window,
        floor,
        margin,
    } = room;
    let centre = over.center().x;
    let across = if centre - size.width / 2. < margin {
        Across::Left(margin)
    } else if centre + size.width / 2. > window.width - margin {
        Across::Right(window.width - margin)
    } else {
        Across::Centre(centre)
    };
    let under = over.bottom() + lift;
    if toward == Side::Below && under + size.height <= window.height - margin {
        return (across, Down::TopAt(under));
    }
    let above = over.top() - lift;
    if above - size.height >= floor {
        return (across, Down::BottomAt(above));
    }
    let lowest = (window.height - margin - size.height).max(floor);
    let below = (over.bottom() + lift).min(lowest).max(floor);
    (across, Down::TopAt(below))
}
