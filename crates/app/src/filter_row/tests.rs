use browser_launcher_core::layout::{Folder, FolderIcon, FolderId, Layout};
use browser_launcher_core::session::Filter;
use gpui_kit::px;
use proptest::prelude::*;

use super::{
    LinePlace, Under, edge_band, edge_depth, edge_shown, entries, filter_left, filter_lift,
    filter_room_at, kept, label_line, label_shows, line_label, line_place, line_top, pinned_away,
    revealed_at, room, surviving,
};
use crate::metrics::BAR;

fn filed() -> Layout {
    Layout {
        folders: vec![
            Folder {
                id: FolderId(9),
                name: "Tidewater".to_owned(),
                icon: FolderIcon::Leaf,
            },
            Folder {
                id: FolderId(4),
                name: "Kiln".to_owned(),
                icon: FolderIcon::Leaf,
            },
        ],
        ..Layout::default()
    }
}

#[test]
fn a_layout_without_folders_has_no_filter_row() {
    assert_eq!(entries(&Layout::default()), Vec::new());
}

#[test]
fn a_selected_folder_still_in_the_layout_stays_selected() {
    assert_eq!(
        surviving(Filter::Folder(FolderId(4)), &filed()),
        Filter::Folder(FolderId(4))
    );
}

#[test]
fn a_selected_folder_gone_from_the_layout_returns_the_selection_to_all() {
    assert_eq!(
        surviving(Filter::Folder(FolderId(5)), &filed()),
        Filter::Every
    );
}

#[test]
fn segments_that_fit_the_room_are_all_kept() {
    let widths = [px(60.), px(100.), px(80.)];

    assert_eq!(kept(&widths, px(4.), px(248.), |_| px(90.)), 3);
}

#[test]
fn segments_past_the_room_fold_into_the_more_segment_beside_those_kept() {
    let widths = [px(60.), px(100.), px(80.), px(120.), px(70.)];

    assert_eq!(kept(&widths, px(4.), px(300.), |_| px(90.)), 2);
}

#[test]
fn the_more_segment_grows_with_its_count_and_folds_one_more() {
    let widths = [px(60.), px(100.), px(80.), px(120.)];

    assert_eq!(
        kept(&widths, px(4.), px(258.), |hidden| [
            px(80.),
            px(90.),
            px(100.)
        ][hidden - 1]),
        2
    );
    assert_eq!(
        kept(&widths, px(4.), px(258.), |hidden| [
            px(100.),
            px(120.),
            px(140.)
        ][hidden - 1]),
        1
    );
}

#[test]
fn the_first_segment_is_kept_however_narrow_the_room() {
    let widths = [px(60.), px(100.)];

    assert_eq!(kept(&widths, px(4.), px(10.), |_| px(90.)), 1);
}

#[test]
fn beside_a_label_the_filter_takes_what_the_label_leaves_inside_its_padding() {
    assert_eq!(room(px(756.), Some(px(560.))), px(172.));
}

#[test]
fn beside_a_short_label_the_filter_is_held_to_its_most() {
    assert_eq!(room(px(756.), Some(px(98.))), px(596.));
}

#[test]
fn a_line_without_a_label_gives_the_filter_its_whole_width_inside_its_padding() {
    assert_eq!(room(px(756.), None), px(752.));
}

#[test]
fn a_label_line_with_the_filter_keeps_its_height_in_the_usual_spacing() {
    assert_eq!(label_line(false, false), px(24.));
    assert_eq!(label_line(false, true), px(24.));
}

#[test]
fn in_the_compact_spacing_a_label_line_with_the_filter_grows_to_hold_it() {
    assert_eq!(label_line(true, false), px(20.));
    assert_eq!(label_line(true, true), px(22.));
}

#[test]
fn one_row_of_pins_is_away_once_it_has_scrolled_wholly_under_the_line() {
    assert!(!pinned_away(px(95.), 1, px(96.)));
    assert!(pinned_away(px(96.), 1, px(96.)));
}

#[test]
fn a_pinned_section_of_three_rows_is_away_only_once_all_three_have_scrolled() {
    assert!(!pinned_away(px(134.), 3, px(134.)));
    assert!(!pinned_away(px(401.), 3, px(134.)));
    assert!(pinned_away(px(402.), 3, px(134.)));
}

#[test]
fn without_a_pin_nothing_is_away() {
    assert!(!pinned_away(px(400.), 0, px(96.)));
}

#[test]
fn the_filter_starts_at_the_lines_right_end_and_slides_to_its_start() {
    assert_eq!(filter_left(0., px(756.), px(220.)), px(536.));
    assert_eq!(filter_left(0.5, px(756.), px(220.)), px(268.));
    assert_eq!(filter_left(1., px(756.), px(300.)), px(0.));
}

#[test]
fn the_filters_room_opens_from_beside_the_label_to_the_whole_line() {
    assert_eq!(filter_room_at(0., px(596.), px(752.)), px(596.));
    assert_eq!(filter_room_at(0.5, px(596.), px(752.)), px(674.));
    assert_eq!(filter_room_at(1., px(596.), px(752.)), px(752.));
}

#[test]
fn the_label_shows_only_while_the_filter_rests_at_the_right_end() {
    assert!(label_shows(0.));
    assert!(!label_shows(0.01));
    assert!(!label_shows(1.));
}

#[test]
fn no_label_shows_on_the_line_while_the_filter_is_away_from_its_right_end() {
    for text in ["Pinned", "14 profiles match"] {
        assert_eq!(line_label(Some(text), 0.4), "", "{text}");
        assert_eq!(line_label(Some(text), 1.), "", "{text}");
        assert_eq!(line_label(Some(text), 0.), text);
    }
    assert_eq!(line_label(None, 0.), "");
}

#[test]
fn a_line_holding_the_filter_stays_above_the_tiles() {
    assert_eq!(line_place(true, true), LinePlace::Fixed);
    assert_eq!(line_place(false, true), LinePlace::Fixed);
}

#[test]
fn a_line_holding_only_a_label_scrolls_away_with_the_tiles() {
    assert_eq!(line_place(true, false), LinePlace::Scrolls);
}

#[test]
fn a_line_with_neither_label_nor_filter_is_not_drawn() {
    assert_eq!(line_place(false, false), LinePlace::Absent);
}

#[test]
fn the_filter_on_the_line_starts_12_px_under_the_bar() {
    assert_eq!(BAR + line_top(false) - filter_lift(), px(56.));
}

#[test]
fn the_first_row_of_tiles_starts_86_px_from_the_top_of_the_window() {
    assert_eq!(BAR + line_top(false) + label_line(false, true), px(86.));
    assert_eq!(BAR + line_top(false) + label_line(false, false), px(86.));
}

#[test]
fn in_the_compact_spacing_the_line_starts_12_px_under_the_cards() {
    assert_eq!(line_top(true), px(12.));
}

#[test]
fn the_plain_band_under_the_fixed_line_ends_4_px_under_the_filter() {
    assert_eq!(edge_band(Under::Line, false), px(2.));
    assert_eq!(edge_band(Under::Line, true), px(4.));
}

#[test]
fn without_a_fixed_line_the_tiles_pass_under_a_4_px_band_below_the_bar() {
    assert_eq!(edge_band(Under::Bar, false), px(4.));
    assert_eq!(edge_band(Under::Bar, true), px(4.));
}

#[test]
fn the_whole_edge_is_its_band_and_a_12_px_fade() {
    assert_eq!(edge_depth(Under::Line, false), px(14.));
    assert_eq!(edge_depth(Under::Line, true), px(16.));
    assert_eq!(edge_depth(Under::Bar, false), px(16.));
}

#[test]
fn a_row_the_keyboard_reveals_from_above_the_view_rests_clear_of_the_edge() {
    assert_eq!(revealed_at(px(224.), px(300.), px(14.)), Some(px(210.)));
}

#[test]
fn a_row_the_keyboard_selects_under_the_edge_moves_down_clear_of_it() {
    assert_eq!(revealed_at(px(224.), px(220.), px(14.)), Some(px(210.)));
}

#[test]
fn a_row_already_clear_of_the_edge_stays_where_it_is() {
    assert_eq!(revealed_at(px(224.), px(200.), px(14.)), None);
}

#[test]
fn a_row_too_near_the_top_to_clear_the_edge_brings_the_grid_to_its_top() {
    assert_eq!(revealed_at(px(10.), px(30.), px(16.)), Some(px(0.)));
}

#[test]
fn the_edge_under_the_fixed_line_is_not_drawn_at_the_top_of_the_grid() {
    assert!(edge_shown(px(0.)) <= 0.);
}

#[test]
fn the_edge_under_the_fixed_line_comes_in_over_the_first_16_px_scrolled() {
    assert!((edge_shown(px(4.)) - 0.25).abs() < f32::EPSILON);
    assert!((edge_shown(px(8.)) - 0.5).abs() < f32::EPSILON);
    assert!((edge_shown(px(16.)) - 1.).abs() < f32::EPSILON);
    assert!((edge_shown(px(400.)) - 1.).abs() < f32::EPSILON);
}

proptest! {
    #[test]
    fn a_row_the_keyboard_reveals_rests_under_the_whole_edge_or_at_the_grids_top(
        row in 0_u16..4000,
        scrolled in 0_u16..4000,
        depth in 0_u16..40,
    ) {
        let (row, scrolled, depth) = (px(f32::from(row)), px(f32::from(scrolled)), px(f32::from(depth)));
        let rests = revealed_at(row, scrolled, depth).unwrap_or(scrolled);
        prop_assert!(row - rests >= depth || rests == px(0.));
        prop_assert!(rests >= px(0.));
    }

    #[test]
    fn the_edge_under_the_fixed_line_only_strengthens_as_the_grid_scrolls(
        nearer in 0_u16..2000,
        further in 0_u16..2000,
    ) {
        let (nearer, further) = (nearer.min(further), nearer.max(further));
        let at = |scrolled: u16| edge_shown(px(f32::from(scrolled)));
        prop_assert!((0. ..=1.).contains(&at(nearer)));
        prop_assert!(at(nearer) <= at(further));
    }
}
