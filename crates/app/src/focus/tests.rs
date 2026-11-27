use gpui_kit::{Bounds, point, px, size};

use super::{Span, after_removal, revealing, wholly_inside};

#[test]
fn the_row_that_moves_into_the_removed_place_takes_the_focus() {
    assert_eq!(after_removal(1, 3), Some(1));
    assert_eq!(after_removal(0, 1), Some(0));
}

#[test]
fn removing_the_last_row_hands_the_focus_to_the_row_above() {
    assert_eq!(after_removal(3, 3), Some(2));
    assert_eq!(after_removal(1, 1), Some(0));
}

#[test]
fn removing_the_only_row_leaves_no_row_to_focus() {
    assert_eq!(after_removal(0, 0), None);
}

fn span(top: f32, bottom: f32) -> Span {
    Span {
        top: px(top),
        bottom: px(bottom),
    }
}

#[test]
fn a_control_already_inside_the_viewport_leaves_the_scroll_alone() {
    assert_eq!(
        revealing(span(200., 228.), span(56., 580.), px(-40.), px(-300.)),
        None
    );
}

#[test]
fn a_control_below_the_viewport_scrolls_up_until_it_sits_a_margin_above_the_bottom() {
    assert_eq!(
        revealing(span(600., 628.), span(56., 580.), px(0.), px(-300.)),
        Some(px(-64.))
    );
}

#[test]
fn a_control_above_the_viewport_scrolls_down_until_it_sits_a_margin_below_the_top() {
    assert_eq!(
        revealing(span(40., 68.), span(56., 580.), px(-100.), px(-300.)),
        Some(px(-68.))
    );
}

#[test]
fn the_scroll_never_passes_either_end() {
    assert_eq!(
        revealing(span(900., 928.), span(56., 580.), px(0.), px(-120.)),
        Some(px(-120.))
    );
    assert_eq!(
        revealing(span(20., 48.), span(56., 580.), px(-10.), px(-120.)),
        Some(px(0.))
    );
}

#[test]
fn a_field_counts_as_seen_only_while_all_of_it_lies_inside_the_room() {
    let room = Bounds::new(point(px(0.), px(86.)), size(px(796.), px(450.)));
    let field = |y: f32| Bounds::new(point(px(12.), px(y)), size(px(240.), px(28.)));

    assert_eq!(
        [86., 85., 508., 509.].map(|y| wholly_inside(field(y), room)),
        [true, false, true, false]
    );
}
