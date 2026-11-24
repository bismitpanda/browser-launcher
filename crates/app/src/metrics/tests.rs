use gpui_kit::px;

use super::columns;

#[test]
fn the_columns_follow_the_width_and_never_drop_below_the_quick_row() {
    for (width, expected) in [(px(796.), 7), (px(1336.), 12), (px(420.), 7)] {
        assert_eq!(columns(width), expected, "at a width of {width:?}");
    }
}
