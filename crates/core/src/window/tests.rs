use proptest::prelude::*;

use super::{Activations, Frame, Framing, Placed, Settle, fit, settle};
use crate::settings::{Geometry, Position, SettingsEdit, Size};

fn geometry(x: i32, y: i32, width: i32, height: i32) -> Geometry {
    Geometry {
        position: Position { x, y },
        size: Size::new(width, height).unwrap(),
    }
}

fn frame(x: i32, y: i32, width: i32, height: i32) -> Frame {
    Frame {
        position: Position { x, y },
        width,
        height,
    }
}

fn record(x: i32, y: i32, width: i32, height: i32) -> Settle {
    Settle::Wait(SettingsEdit::RecordGeometry {
        position: Position { x, y },
        width,
        height,
    })
}

fn lies_within(inner: Geometry, outer: Geometry) -> bool {
    let start = |at: i32| i64::from(at);
    start(inner.position.x) >= start(outer.position.x)
        && start(inner.position.y) >= start(outer.position.y)
        && start(inner.position.x) + start(inner.size.width())
            <= start(outer.position.x) + start(outer.size.width())
        && start(inner.position.y) + start(inner.size.height())
            <= start(outer.position.y) + start(outer.size.height())
}

fn any_geometry() -> impl Strategy<Value = Geometry> {
    (
        any::<i32>(),
        any::<i32>(),
        1_i32..=i32::MAX,
        1_i32..=i32::MAX,
    )
        .prop_map(|(x, y, width, height)| geometry(x, y, width, height))
}

fn placed(geometry: Geometry, display: usize) -> Placed {
    Placed {
        geometry,
        display: Some(display),
    }
}

#[test]
fn a_window_that_fits_on_its_display_opens_where_it_was_recorded() {
    let display = geometry(0, 0, 1920, 1080);

    assert_eq!(
        fit(geometry(310, 145, 960, 640), &[display], Some(0)),
        placed(geometry(310, 145, 960, 640), 0)
    );
}

#[test]
fn a_window_lying_past_the_right_and_bottom_edges_is_moved_back_onto_its_display() {
    let display = geometry(0, 0, 1920, 1080);

    assert_eq!(
        fit(geometry(1500, 900, 960, 640), &[display], Some(0)),
        placed(geometry(960, 440, 960, 640), 0)
    );
}

#[test]
fn a_window_larger_than_its_display_shrinks_to_the_display() {
    let display = geometry(0, 30, 1280, 770);

    assert_eq!(
        fit(geometry(12, 40, 2400, 1600), &[display], Some(0)),
        placed(geometry(0, 30, 1280, 770), 0)
    );
}

#[test]
fn a_window_recorded_on_a_second_display_opens_on_that_display() {
    let primary = geometry(0, 0, 1920, 1080);
    let second = geometry(1920, -200, 1440, 900);

    assert_eq!(
        fit(geometry(2900, 500, 960, 640), &[primary, second], Some(0)),
        placed(geometry(2400, 60, 960, 640), 1)
    );
}

#[test]
fn a_window_recorded_on_a_display_no_longer_attached_opens_on_the_primary() {
    let primary = geometry(0, 0, 1920, 1080);
    let left = geometry(-1600, 0, 1600, 900);

    assert_eq!(
        fit(geometry(4000, -300, 960, 640), &[left, primary], Some(1)),
        placed(geometry(960, 0, 960, 640), 1)
    );
}

#[test]
fn a_window_recorded_on_no_display_opens_unchanged_on_no_chosen_display_when_no_primary_is_known() {
    let left = geometry(-1600, 0, 1600, 900);

    assert_eq!(
        fit(geometry(4000, -300, 960, 640), &[left], None),
        Placed {
            geometry: geometry(4000, -300, 960, 640),
            display: None,
        }
    );
}

#[test]
fn a_primary_that_is_not_among_the_displays_leaves_the_window_unchanged() {
    let left = geometry(-1600, 0, 1600, 900);

    assert_eq!(
        fit(geometry(4000, -300, 960, 640), &[left], Some(1)),
        Placed {
            geometry: geometry(4000, -300, 960, 640),
            display: None,
        }
    );
}

#[test]
fn a_position_on_the_far_edge_of_a_display_belongs_to_the_next_display() {
    let primary = geometry(0, 0, 1920, 1080);
    let right = geometry(1920, 0, 1920, 1080);

    assert_eq!(
        fit(geometry(1920, 0, 2000, 640), &[primary, right], Some(0)),
        placed(geometry(1920, 0, 1920, 640), 1)
    );
}

#[test]
fn a_position_on_the_far_bottom_edge_of_a_display_is_not_on_it() {
    let primary = geometry(0, 0, 1920, 1080);
    let top = geometry(0, -1080, 1920, 1080);

    assert_eq!(
        fit(geometry(100, 0, 960, 640), &[top, primary], Some(1)),
        placed(geometry(100, 0, 960, 640), 1)
    );
}

fn screen_geometry() -> impl Strategy<Value = Geometry> {
    (
        -100_000_i32..100_000,
        -100_000_i32..100_000,
        1_i32..100_000,
        1_i32..100_000,
    )
        .prop_map(|(x, y, width, height)| geometry(x, y, width, height))
}

fn display_and_window_inside() -> impl Strategy<Value = (Geometry, Geometry)> {
    screen_geometry().prop_flat_map(|display| {
        let (room_x, room_y) = (display.size.width(), display.size.height());
        (1..=room_x, 1..=room_y).prop_flat_map(move |(width, height)| {
            (0..=room_x - width, 0..=room_y - height).prop_map(move |(right, down)| {
                (
                    display,
                    geometry(
                        display.position.x + right,
                        display.position.y + down,
                        width,
                        height,
                    ),
                )
            })
        })
    })
}

proptest! {
    #[test]
    fn a_fitted_window_lies_within_the_display_and_is_never_larger(
        recorded in any_geometry(),
        display in any_geometry(),
    ) {
        let fitted = fit(recorded, &[display], Some(0));

        prop_assert_eq!(fitted.display, Some(0));
        prop_assert!(lies_within(fitted.geometry, display));
    }

    #[test]
    fn a_window_fitted_among_several_displays_lies_within_the_one_chosen(
        recorded in any_geometry(),
        displays in prop::collection::vec(any_geometry(), 0..4),
        primary in any_geometry(),
    ) {
        let mut displays = displays;
        displays.push(primary);
        let fitted = fit(recorded, &displays, Some(displays.len() - 1));
        let chosen = fitted.display.map(|index| displays[index]);

        prop_assert!(chosen.is_some_and(|display| lies_within(fitted.geometry, display)));
    }

    #[test]
    fn a_window_already_inside_its_display_comes_back_unchanged(
        (display, recorded) in display_and_window_inside(),
    ) {
        prop_assert_eq!(fit(recorded, &[display], Some(0)), placed(recorded, 0));
    }
}

#[test]
fn a_windowed_frame_that_moved_waits_to_be_recorded() {
    assert_eq!(
        settle(
            frame(100, 80, 960, 640),
            frame(140, 95, 960, 640),
            Framing::Windowed
        ),
        record(140, 95, 960, 640)
    );
}

#[test]
fn a_windowed_frame_that_was_resized_waits_to_be_recorded() {
    assert_eq!(
        settle(
            frame(100, 80, 960, 640),
            frame(100, 80, 1100, 720),
            Framing::Windowed
        ),
        record(100, 80, 1100, 720)
    );
}

#[test]
fn a_windowed_frame_that_did_not_change_keeps_the_wait_already_running() {
    assert_eq!(
        settle(
            frame(100, 80, 960, 640),
            frame(100, 80, 960, 640),
            Framing::Windowed
        ),
        Settle::Keep
    );
}

#[test]
fn a_maximised_window_drops_the_wait_and_records_nothing() {
    assert_eq!(
        settle(
            frame(100, 80, 960, 640),
            frame(0, 0, 1920, 1080),
            Framing::Maximised
        ),
        Settle::Drop
    );
}

#[test]
fn a_full_screen_window_drops_the_wait_and_records_nothing() {
    assert_eq!(
        settle(
            frame(100, 80, 960, 640),
            frame(0, 0, 1920, 1080),
            Framing::FullScreen
        ),
        Settle::Drop
    );
}

#[test]
fn a_frame_of_no_area_is_passed_on_for_the_settings_to_refuse() {
    assert_eq!(
        settle(
            frame(100, 80, 960, 640),
            frame(100, 80, 0, 640),
            Framing::Windowed
        ),
        record(100, 80, 0, 640)
    );
}

#[test]
fn the_activation_a_window_opens_with_does_not_refresh() {
    let mut activations = Activations::opened(false);

    assert!(!activations.refreshes(true));
}

#[test]
fn a_window_active_as_it_opens_does_not_refresh_when_told_so_again() {
    let mut activations = Activations::opened(true);

    assert!(!activations.refreshes(true));
}

#[test]
fn returning_to_a_window_after_leaving_it_refreshes() {
    let mut activations = Activations::opened(false);
    activations.refreshes(true);
    activations.refreshes(false);

    assert!(activations.refreshes(true));
}

#[test]
fn returning_to_a_window_that_was_active_as_it_opened_refreshes() {
    let mut activations = Activations::opened(true);
    activations.refreshes(false);

    assert!(activations.refreshes(true));
}

#[test]
fn leaving_a_window_does_not_refresh() {
    let mut activations = Activations::opened(true);

    assert!(!activations.refreshes(false));
}

#[test]
fn being_told_twice_that_a_returned_window_is_active_refreshes_once() {
    let mut activations = Activations::opened(true);
    activations.refreshes(false);
    activations.refreshes(true);

    assert!(!activations.refreshes(true));
}

#[test]
fn a_window_left_before_it_was_ever_active_does_not_refresh_on_its_first_activation() {
    let mut activations = Activations::opened(false);
    activations.refreshes(false);

    assert!(!activations.refreshes(true));
}
