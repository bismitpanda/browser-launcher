use browser_launcher_core::settings::Spacing;
use gpui_kit::{Pixels, px};
use proptest::prelude::*;

use super::{SUBMENU_WIDEST, SUBMENU_WIDTH, cell, columns, name_field_left, submenu_width, tiles};

const STEPS: [Spacing; 3] = [Spacing::Compact, Spacing::Comfortable, Spacing::Spacious];

fn tenths(length: Pixels) -> i32 {
    (length * 10.).round().to_i32()
}

#[test]
fn each_step_fills_the_default_width_to_both_margins_with_its_own_count() {
    for (spacing, count, width) in [
        (Spacing::Compact, 7, 1080),
        (Spacing::Comfortable, 6, 1260),
        (Spacing::Spacious, 5, 1512),
    ] {
        let fitted = columns(px(796.), tiles(spacing));

        assert_eq!(fitted, count, "{spacing:?}");
        assert_eq!(tenths(cell(px(796.), fitted)), width, "{spacing:?}");
    }
}

#[test]
fn a_wider_window_takes_as_many_cells_as_fit_and_flexes_them_to_fill_the_row() {
    for (spacing, width, count, wide) in [
        (Spacing::Compact, 1000., 8, 1200),
        (Spacing::Compact, 1200., 10, 1160),
        (Spacing::Compact, 1280., 11, 1127),
        (Spacing::Comfortable, 1000., 7, 1371),
        (Spacing::Comfortable, 1200., 9, 1289),
        (Spacing::Comfortable, 1280., 9, 1378),
        (Spacing::Spacious, 1000., 6, 1600),
        (Spacing::Spacious, 1200., 7, 1657),
        (Spacing::Spacious, 1280., 8, 1550),
    ] {
        let fitted = columns(px(width), tiles(spacing));

        assert_eq!(fitted, count, "{spacing:?} at {width}");
        assert_eq!(
            tenths(cell(px(width), fitted)),
            wide,
            "{spacing:?} at {width}"
        );
    }
}

#[test]
fn a_default_window_read_back_a_fraction_under_796_keeps_each_steps_own_count() {
    for (spacing, count) in [
        (Spacing::Compact, 7),
        (Spacing::Comfortable, 6),
        (Spacing::Spacious, 5),
    ] {
        assert_eq!(columns(px(795.84), tiles(spacing)), count, "{spacing:?}");
    }
}

#[test]
fn a_width_a_fraction_under_the_next_cell_takes_that_cell() {
    for (spacing, width, count) in [
        (Spacing::Compact, 903.8, 8),
        (Spacing::Comfortable, 921.8, 7),
        (Spacing::Spacious, 947.0, 6),
    ] {
        assert_eq!(
            columns(px(width), tiles(spacing)),
            count,
            "{spacing:?} at {width}"
        );
    }
}

#[test]
fn a_window_a_whole_pixel_short_of_a_cell_does_not_take_it() {
    for (spacing, width, count) in [
        (Spacing::Compact, 794.9, 6),
        (Spacing::Comfortable, 920.9, 6),
        (Spacing::Spacious, 946.1, 5),
    ] {
        assert_eq!(
            columns(px(width), tiles(spacing)),
            count,
            "{spacing:?} at {width}"
        );
    }
}

#[test]
fn a_window_narrower_than_one_cell_still_holds_one() {
    assert_eq!(columns(px(120.), tiles(Spacing::Spacious)), 1);
}

#[test]
fn the_profile_scales_with_the_step_and_its_name_starts_under_its_disc() {
    let drawn: Vec<[i32; 9]> = STEPS
        .iter()
        .map(|spacing| {
            let tiles = tiles(*spacing);
            [
                tiles.disc,
                tiles.badge,
                tiles.initials,
                tiles.height,
                tiles.mark,
                tiles.mark_glyph,
                tiles.person,
                tiles.badge_offset(),
                tiles.name_top(),
            ]
            .map(|length| length.round().to_i32())
        })
        .collect();

    assert_eq!(
        drawn,
        [
            [48, 18, 16, 96, 14, 12, 46, 34, 63],
            [56, 21, 19, 112, 16, 14, 54, 39, 71],
            [67, 25, 22, 134, 20, 17, 64, 46, 82],
        ]
    );
}

proptest! {
    #[test]
    fn the_cells_fill_the_row_and_share_at_most_a_pixel_less_than_the_steps_own(
        width in 796_f32..4000.,
        step in prop::sample::select(STEPS.as_slice()),
    ) {
        let tiles = tiles(step);
        let fitted = columns(px(width), tiles);
        let least = cell(px(796.), usize::from(tiles.per_row));
        let wide = cell(px(width), fitted);

        let short = (0..fitted).fold(Pixels::ZERO, |row, _| row + (least - wide));
        prop_assert!(short <= px(1.01), "{wide:?} under {least:?}");
        prop_assert!(wide < least * (1. + 1. / f32::from(u16::try_from(fitted).unwrap())));
        let row = (0..fitted).fold(Pixels::ZERO, |row, _| row + wide);
        prop_assert!((f32::from(row) - (width - 40.)).abs() < 0.05);
    }

    #[test]
    fn the_submenu_is_never_narrower_than_its_least_nor_wider_than_its_most(row in 0_f32..2000.) {
        let width = submenu_width(px(row));
        prop_assert!(width >= SUBMENU_WIDTH && width <= SUBMENU_WIDEST, "{width:?}");
    }
}

#[test]
fn the_name_field_is_centred_on_its_tile_and_kept_twelve_pixels_inside_the_window() {
    let cell = px(108.);

    assert_eq!(
        [0, 1, 3, 6].map(|column| tenths(name_field_left(column, cell, px(796.)))),
        [-80, -660, -660, -1240]
    );
}

#[test]
fn a_window_narrower_than_the_name_field_keeps_it_at_the_left_margin() {
    assert_eq!(tenths(name_field_left(1, px(108.), px(200.))), -1160);
}
