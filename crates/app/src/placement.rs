use browser_launcher_core::session::QUICK_ROW;
use browser_launcher_core::settings::{Geometry, Position, Size};
use browser_launcher_core::window::{Controls, Frame, Framing, fit};
use gpui_kit::component::window_paddings;
use gpui_kit::{App, Bounds, DisplayId, Pixels, Window, WindowBounds, point, size};

use crate::frame::{Least, around, content as inside, least, room_for_content, within};
use crate::metrics::{LOWEST_HEIGHT, OPENING_HEIGHT, width_for};

// NOTE: Wayland sets a minimum on the frame the person sees, X11 on the whole window with its shadow.
const WAYLAND: &str = "Wayland";

#[must_use]
pub fn default_size() -> gpui_kit::Size<Pixels> {
    size(width_for(QUICK_ROW), OPENING_HEIGHT)
}

#[must_use]
pub fn min_size() -> gpui_kit::Size<Pixels> {
    size(width_for(QUICK_ROW), LOWEST_HEIGHT)
}

#[must_use]
pub fn least_size(controls: Controls, cx: &App) -> gpui_kit::Size<Pixels> {
    let counted = if cx.compositor_name() == WAYLAND {
        Least::Visible
    } else {
        Least::Whole
    };
    least(min_size(), controls == Controls::Acted, counted)
}

pub fn draw_frame_around(window: &mut Window, cx: &App) {
    let shadow = window_paddings(window);
    let content = window.viewport_size();
    let display = window
        .display(cx)
        .map(|display| display.visible_bounds().size);
    let whole = within(around(content, shadow), display);
    if whole != content {
        window.resize(whole);
    }
}

#[must_use]
pub fn content(window: &Window) -> Bounds<Pixels> {
    inside(window.viewport_size(), window_paddings(window))
}

pub fn opening(
    recorded: Option<Geometry>,
    controls: Controls,
    cx: &App,
) -> (WindowBounds, Option<DisplayId>) {
    let drawn = controls == Controls::Acted && cx.compositor_name() == WAYLAND;
    recorded.map_or_else(
        || (WindowBounds::centered(default_size(), cx), None),
        |recorded| {
            let (ids, displays): (Vec<DisplayId>, Vec<Geometry>) = cx
                .displays()
                .iter()
                .filter_map(|display| {
                    let room = room_for_content(geometry(display.visible_bounds())?, drawn);
                    Some((display.id(), room))
                })
                .unzip();
            let primary = cx
                .primary_display()
                .and_then(|primary| ids.iter().position(|id| *id == primary.id()));
            let placed = fit(recorded, &displays, primary);
            (
                WindowBounds::Windowed(bounds(placed.geometry)),
                placed.display.and_then(|index| ids.get(index).copied()),
            )
        },
    )
}

pub fn frame(window: &Window) -> Frame {
    let bounds = window.window_bounds().get_bounds();
    let shown = inside(bounds.size, window_paddings(window)).size;
    Frame {
        position: position(bounds),
        width: whole(shown.width),
        height: whole(shown.height),
    }
}

pub fn framing(window: &Window) -> Framing {
    if window.is_fullscreen() {
        Framing::FullScreen
    } else if window.is_maximized() {
        Framing::Maximised
    } else {
        Framing::Windowed
    }
}

fn geometry(bounds: Bounds<Pixels>) -> Option<Geometry> {
    Some(Geometry {
        position: position(bounds),
        size: Size::new(whole(bounds.size.width), whole(bounds.size.height))?,
    })
}

fn position(bounds: Bounds<Pixels>) -> Position {
    Position {
        x: whole(bounds.origin.x),
        y: whole(bounds.origin.y),
    }
}

fn bounds(geometry: Geometry) -> Bounds<Pixels> {
    Bounds::new(
        point(pixels(geometry.position.x), pixels(geometry.position.y)),
        size(
            pixels(geometry.size.width()),
            pixels(geometry.size.height()),
        ),
    )
}

fn whole(length: Pixels) -> i32 {
    length.round().to_i32()
}

fn pixels(length: i32) -> Pixels {
    Pixels::from(f64::from(length))
}
