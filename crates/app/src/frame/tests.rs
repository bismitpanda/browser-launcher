use browser_launcher_core::settings::{Geometry, Position, Size};
use browser_launcher_core::window::Controls;
use gpui_kit::{Bounds, Edges, Pixels, point, px, size};
use proptest::prelude::*;

use super::{
    Buttons, DoublePress, Least, around, buttons, content, double_press, drag_band, leading, least,
    marked, room_for_content, within,
};

fn shadow(top: f32, right: f32, bottom: f32, left: f32) -> Edges<Pixels> {
    Edges {
        top: px(top),
        right: px(right),
        bottom: px(bottom),
        left: px(left),
    }
}

#[test]
fn the_content_is_the_window_less_the_shadow_and_its_edge_on_every_side() {
    assert_eq!(
        content(size(px(838.), px(622.)), shadow(20., 20., 20., 20.)),
        Bounds::new(point(px(21.), px(21.)), size(px(796.), px(580.)))
    );
}

#[test]
fn a_side_against_the_screen_edge_has_no_shadow_and_no_edge() {
    assert_eq!(
        content(size(px(817.), px(1000.)), shadow(0., 20., 0., 0.)),
        Bounds::new(point(px(0.), px(0.)), size(px(796.), px(1000.)))
    );
}

#[test]
fn a_window_whose_frame_the_system_draws_is_all_content() {
    assert_eq!(
        content(size(px(796.), px(580.)), shadow(0., 0., 0., 0.)),
        Bounds::new(point(px(0.), px(0.)), size(px(796.), px(580.)))
    );
}

#[test]
fn a_window_drawing_its_own_frame_opens_that_much_larger_than_its_content() {
    assert_eq!(
        around(size(px(796.), px(580.)), shadow(20., 20., 20., 20.)),
        size(px(838.), px(622.))
    );
}

#[test]
fn a_minimum_counted_over_the_whole_window_takes_in_the_shadow_and_the_edge() {
    assert_eq!(
        least(size(px(796.), px(400.)), true, Least::Whole),
        size(px(838.), px(442.))
    );
}

#[test]
fn a_minimum_counted_over_the_visible_frame_takes_in_the_edge_alone() {
    assert_eq!(
        least(size(px(796.), px(400.)), true, Least::Visible),
        size(px(798.), px(402.))
    );
}

#[test]
fn a_window_whose_frame_the_system_draws_keeps_the_content_minimum() {
    for counted in [Least::Whole, Least::Visible] {
        assert_eq!(
            least(size(px(796.), px(400.)), false, counted),
            size(px(796.), px(400.))
        );
    }
}

proptest! {
    #[test]
    fn the_content_of_the_window_opened_around_it_is_itself(
        width in 1_u16..4000,
        height in 1_u16..4000,
        sides in proptest::array::uniform4(prop_oneof![Just(0_u8), 1_u8..40]),
    ) {
        let inner = size(px(f32::from(width)), px(f32::from(height)));
        let [top, right, bottom, left] = sides.map(|side| px(f32::from(side)));
        let shadow = Edges { top, right, bottom, left };
        prop_assert_eq!(content(around(inner, shadow), shadow).size, inner);
    }
}

#[test]
fn macos_buttons_sit_where_the_kit_puts_them_centred_on_the_search_field() {
    assert_eq!(
        buttons(Controls::System),
        Buttons::System {
            at: point(px(9.), px(26.))
        }
    );
}

#[test]
fn beside_macos_buttons_a_row_starts_after_the_room_the_kit_keeps_for_them() {
    assert_eq!(leading(Controls::System, px(20.)), px(80.));
}

#[test]
fn where_the_launcher_draws_its_buttons_a_row_keeps_its_own_start() {
    for controls in [Controls::Acted, Controls::Marked] {
        assert_eq!(leading(controls, px(20.)), px(20.));
    }
}

#[test]
fn linux_draws_its_buttons_and_acts_on_them_windows_draws_them_for_the_system() {
    assert_eq!(buttons(Controls::Acted), Buttons::Own { acted: true });
    assert_eq!(buttons(Controls::Marked), Buttons::Own { acted: false });
}

#[test]
fn a_double_press_zooms_on_linux_asks_macos_and_is_left_to_windows() {
    assert_eq!(double_press(Controls::Acted), DoublePress::Zoom);
    assert_eq!(double_press(Controls::System), DoublePress::TitleBar);
    assert_eq!(double_press(Controls::Marked), DoublePress::LeftToTheSystem);
}

fn geometry(x: i32, y: i32, width: i32, height: i32) -> Geometry {
    Geometry {
        position: Position { x, y },
        size: Size::new(width, height).unwrap(),
    }
}

#[test]
fn a_window_drawing_its_frame_fits_its_content_into_the_display_less_that_frame() {
    assert_eq!(
        room_for_content(geometry(1920, 32, 1280, 768), true),
        geometry(1920, 32, 1238, 726)
    );
}

#[test]
fn a_window_whose_frame_the_system_draws_fits_its_content_into_the_whole_display() {
    assert_eq!(
        room_for_content(geometry(0, 0, 1280, 800), false),
        geometry(0, 0, 1280, 800)
    );
}

#[test]
fn the_grids_drag_band_ends_where_the_list_of_profiles_begins() {
    assert_eq!(drag_band(px(16.)), px(52.));
    assert_eq!(drag_band(px(12.)), px(48.));
}

#[test]
fn windows_takes_the_marked_areas_only_while_no_menu_covers_them() {
    assert!(marked(Controls::Marked, false));
    assert!(!marked(Controls::Marked, true));
    for layer in [false, true] {
        assert!(!marked(Controls::Acted, layer));
        assert!(!marked(Controls::System, layer));
    }
}

#[test]
fn a_window_grown_by_its_frame_is_held_inside_the_display() {
    assert_eq!(
        within(size(px(838.), px(622.)), Some(size(px(800.), px(600.)))),
        size(px(800.), px(600.))
    );
    assert_eq!(
        within(size(px(838.), px(622.)), Some(size(px(1280.), px(768.)))),
        size(px(838.), px(622.))
    );
    assert_eq!(
        within(size(px(838.), px(622.)), None),
        size(px(838.), px(622.))
    );
}
