use gpui_kit::px;
use proptest::prelude::*;

use super::{SUBMENU_WIDEST, SUBMENU_WIDTH, columns, submenu_width};

#[test]
fn the_columns_follow_the_width_and_never_drop_below_the_quick_row() {
    for (width, expected) in [(px(796.), 7), (px(1336.), 12), (px(420.), 7)] {
        assert_eq!(columns(width), expected, "at a width of {width:?}");
    }
}

proptest! {
    #[test]
    fn the_submenu_is_never_narrower_than_its_least_nor_wider_than_its_most(row in 0_f32..2000.) {
        let width = submenu_width(px(row));
        prop_assert!(width >= SUBMENU_WIDTH && width <= SUBMENU_WIDEST, "{width:?}");
    }
}
