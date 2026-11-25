use gpui_kit::{Bounds, Pixels, point, px, size};

use super::{Across, Down, Room, Side, placed};

fn room() -> Room {
    Room {
        window: size(px(796.), px(580.)),
        floor: px(68.),
        margin: px(12.),
    }
}

fn over(x: f32, y: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(40.), px(40.)))
}

#[test]
fn a_tip_with_room_above_its_control_sits_above_it_centred() {
    assert_eq!(
        placed(
            over(380., 300.),
            size(px(120.), px(30.)),
            px(6.),
            room(),
            Side::Above
        ),
        (Across::Centre(px(400.)), Down::BottomAt(px(294.)))
    );
}

#[test]
fn a_tip_that_would_rise_past_the_floor_sits_below_its_control() {
    assert_eq!(
        placed(
            over(380., 90.),
            size(px(120.), px(30.)),
            px(6.),
            room(),
            Side::Above
        ),
        (Across::Centre(px(400.)), Down::TopAt(px(136.)))
    );
}

#[test]
fn a_tip_near_a_side_keeps_the_margin_from_that_side() {
    assert_eq!(
        [2., 770.].map(|x| placed(
            over(x, 300.),
            size(px(300.), px(30.)),
            px(6.),
            room(),
            Side::Above
        )
        .0),
        [Across::Left(px(12.)), Across::Right(px(784.))]
    );
}

#[test]
fn a_tip_too_tall_for_either_side_starts_no_higher_than_the_floor() {
    assert_eq!(
        placed(
            over(380., 300.),
            size(px(700.), px(520.)),
            px(6.),
            room(),
            Side::Above
        )
        .1,
        Down::TopAt(px(68.))
    );
}

#[test]
fn a_tip_asked_below_its_control_sits_below_it_where_the_window_has_room() {
    assert_eq!(
        placed(
            over(380., 300.),
            size(px(120.), px(30.)),
            px(6.),
            room(),
            Side::Below
        ),
        (Across::Centre(px(400.)), Down::TopAt(px(346.)))
    );
}

#[test]
fn a_tip_asked_below_a_control_near_the_bottom_sits_above_it() {
    assert_eq!(
        placed(
            over(380., 520.),
            size(px(120.), px(30.)),
            px(6.),
            room(),
            Side::Below
        ),
        (Across::Centre(px(400.)), Down::BottomAt(px(514.)))
    );
}
