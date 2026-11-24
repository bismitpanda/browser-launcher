use browser_launcher_core::session::QUICK_ROW;
use browser_launcher_core::settings::{Geometry, Position, Size};
use browser_launcher_core::window::{Frame, Framing, fit};
use gpui_kit::{App, Bounds, DisplayId, Pixels, Window, WindowBounds, point, size};

use crate::metrics::{LOWEST_HEIGHT, OPENING_HEIGHT, width_for};

#[must_use]
pub fn default_size() -> gpui_kit::Size<Pixels> {
    size(width_for(QUICK_ROW), OPENING_HEIGHT)
}

#[must_use]
pub fn min_size() -> gpui_kit::Size<Pixels> {
    size(width_for(QUICK_ROW), LOWEST_HEIGHT)
}

pub fn opening(recorded: Option<Geometry>, cx: &App) -> (WindowBounds, Option<DisplayId>) {
    recorded.map_or_else(
        || (WindowBounds::centered(default_size(), cx), None),
        |recorded| {
            let (ids, displays): (Vec<DisplayId>, Vec<Geometry>) = cx
                .displays()
                .iter()
                .filter_map(|display| Some((display.id(), geometry(display.visible_bounds())?)))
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
    Frame {
        position: position(bounds),
        width: whole(bounds.size.width),
        height: whole(bounds.size.height),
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
