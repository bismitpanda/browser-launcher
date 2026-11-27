#[cfg(test)]
mod tests;

use browser_launcher_core::settings::{Geometry, Size as Extent};
use browser_launcher_core::window::Controls;
use gpui_kit::{Bounds, Edges, Pixels, Point, Size, point, px, size};

use crate::metrics::{CONTROL, HAIRLINE, SPACE_2XL, WINDOW_SHADOW};

// NOTE: the kit's `TitleBar` keeps 80 px for macOS's buttons at (9, 9) in a 34 px bar, so 16 px tall.
const SYSTEM_BUTTONS_ROOM: Pixels = px(80.);
const SYSTEM_BUTTONS_LEFT: Pixels = px(9.);
const SYSTEM_BUTTON_HEIGHT: Pixels = px(16.);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Buttons {
    Own { acted: bool },
    System { at: Point<Pixels> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoublePress {
    Zoom,
    TitleBar,
    LeftToTheSystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Least {
    Whole,
    Visible,
}

#[must_use]
pub fn insets(shadow: Edges<Pixels>) -> Edges<Pixels> {
    let side = |shadow: Pixels| {
        if shadow > Pixels::ZERO {
            shadow + HAIRLINE
        } else {
            Pixels::ZERO
        }
    };
    Edges {
        top: side(shadow.top),
        right: side(shadow.right),
        bottom: side(shadow.bottom),
        left: side(shadow.left),
    }
}

#[must_use]
pub fn content(window: Size<Pixels>, shadow: Edges<Pixels>) -> Bounds<Pixels> {
    let around = insets(shadow);
    Bounds::new(
        point(around.left, around.top),
        size(
            window.width - around.left - around.right,
            window.height - around.top - around.bottom,
        ),
    )
}

#[must_use]
pub fn around(content: Size<Pixels>, shadow: Edges<Pixels>) -> Size<Pixels> {
    let around = insets(shadow);
    size(
        content.width + around.left + around.right,
        content.height + around.top + around.bottom,
    )
}

#[must_use]
pub fn least(content: Size<Pixels>, drawn: bool, counted: Least) -> Size<Pixels> {
    if !drawn {
        return content;
    }
    let shadow = match counted {
        Least::Whole => WINDOW_SHADOW,
        Least::Visible => Pixels::ZERO,
    };
    let side = shadow + HAIRLINE;
    size(content.width + side * 2., content.height + side * 2.)
}

#[must_use]
pub fn buttons(controls: Controls) -> Buttons {
    match controls {
        Controls::Acted => Buttons::Own { acted: true },
        Controls::Marked => Buttons::Own { acted: false },
        Controls::System => Buttons::System {
            at: point(
                SYSTEM_BUTTONS_LEFT,
                SPACE_2XL + (CONTROL - SYSTEM_BUTTON_HEIGHT) / 2.,
            ),
        },
    }
}

#[must_use]
pub fn leading(controls: Controls, usual: Pixels) -> Pixels {
    match buttons(controls) {
        Buttons::System { .. } => SYSTEM_BUTTONS_ROOM,
        Buttons::Own { .. } => usual,
    }
}

#[must_use]
pub const fn double_press(controls: Controls) -> DoublePress {
    match controls {
        Controls::Acted => DoublePress::Zoom,
        Controls::Marked => DoublePress::LeftToTheSystem,
        Controls::System => DoublePress::TitleBar,
    }
}

#[must_use]
pub fn room_for_content(display: Geometry, drawn: bool) -> Geometry {
    let frame = ((WINDOW_SHADOW + HAIRLINE) * 2.).round().to_i32();
    let room = Extent::new(display.size.width() - frame, display.size.height() - frame);
    match room {
        Some(size) if drawn => Geometry { size, ..display },
        _ => display,
    }
}

#[must_use]
pub fn drag_band(top_space: Pixels) -> Pixels {
    top_space + CONTROL
}

#[must_use]
pub fn marked(controls: Controls, covered: bool) -> bool {
    controls == Controls::Marked && !covered
}

#[must_use]
pub fn within(window: Size<Pixels>, display: Option<Size<Pixels>>) -> Size<Pixels> {
    display.map_or(window, |display| {
        size(
            window.width.min(display.width),
            window.height.min(display.height),
        )
    })
}
