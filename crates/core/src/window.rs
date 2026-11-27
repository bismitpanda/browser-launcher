#[cfg(test)]
mod tests;

use std::time::Duration;

use crate::settings::{Geometry, Position, SettingsEdit};

pub const SETTLING: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    Windowed,
    Maximised,
    FullScreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controls {
    Acted,
    Marked,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub position: Position,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub geometry: Geometry,
    pub display: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settle {
    Keep,
    Wait(SettingsEdit),
    Drop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Activations {
    active: bool,
    activated_before: bool,
}

#[must_use]
pub fn fit(recorded: Geometry, displays: &[Geometry], primary: Option<usize>) -> Placed {
    let Some((index, display)) = displays
        .iter()
        .copied()
        .enumerate()
        .find(|(_, display)| holds(*display, recorded.position))
        .or_else(|| primary.and_then(|index| Some((index, *displays.get(index)?))))
    else {
        return Placed {
            geometry: recorded,
            display: None,
        };
    };
    let size = recorded.size.within(display.size);
    let onto = |at: i32, start: i32, room: i32| at.clamp(start, start.saturating_add(room));
    Placed {
        geometry: Geometry {
            position: Position {
                x: onto(
                    recorded.position.x,
                    display.position.x,
                    display.size.width() - size.width(),
                ),
                y: onto(
                    recorded.position.y,
                    display.position.y,
                    display.size.height() - size.height(),
                ),
            },
            size,
        },
        display: Some(index),
    }
}

fn holds(display: Geometry, point: Position) -> bool {
    let spans = |start: i32, length: i32, at: i32| {
        (i64::from(start)..i64::from(start) + i64::from(length)).contains(&i64::from(at))
    };
    spans(display.position.x, display.size.width(), point.x)
        && spans(display.position.y, display.size.height(), point.y)
}

#[must_use]
pub fn settle(before: Frame, now: Frame, framing: Framing) -> Settle {
    match framing {
        Framing::Maximised | Framing::FullScreen => Settle::Drop,
        Framing::Windowed if now == before => Settle::Keep,
        Framing::Windowed => Settle::Wait(SettingsEdit::RecordGeometry {
            position: now.position,
            width: now.width,
            height: now.height,
        }),
    }
}

impl Activations {
    #[must_use]
    pub const fn opened(active: bool) -> Self {
        Self {
            active,
            activated_before: active,
        }
    }

    pub const fn refreshes(&mut self, active: bool) -> bool {
        let returned = active && !self.active && self.activated_before;
        self.active = active;
        self.activated_before |= active;
        returned
    }
}
