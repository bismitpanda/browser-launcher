use browser_launcher_core::layout::{FolderId, LayoutError};
use browser_launcher_core::session::{SessionError, Step};
use browser_launcher_core::store::EditError;
use gpui_kit::px;

use super::{Room, chooser_top, folder_refusal, stepped_icon};

fn refused(error: LayoutError) -> SessionError {
    SessionError::Edit(EditError::Layout(error))
}

#[test]
fn a_blank_folder_name_is_refused_by_asking_for_a_name() {
    assert_eq!(
        folder_refusal(&refused(LayoutError::BlankName)),
        "Give the folder a name."
    );
}

#[test]
fn a_folder_name_another_folder_has_is_refused_by_naming_it() {
    assert_eq!(
        folder_refusal(&refused(LayoutError::NameTaken {
            name: "Kiln".to_owned(),
        })),
        "There is already a folder named “Kiln”. Choose a different name."
    );
}

#[test]
fn any_other_refused_folder_change_says_the_change_was_not_kept_and_why() {
    assert_eq!(
        folder_refusal(&refused(LayoutError::NoSuchFolder {
            folder: FolderId(12),
        })),
        "The change was not kept. There is no folder with the id 12."
    );
}

#[test]
fn the_icon_cursor_moves_over_six_columns_and_stays_put_at_an_edge() {
    let cases = [
        (7, Step::Right, 8),
        (6, Step::Left, 5),
        (8, Step::Up, 2),
        (8, Step::Down, 14),
        (0, Step::Left, 0),
        (3, Step::Up, 3),
        (29, Step::Right, 29),
        (26, Step::Down, 26),
    ];
    for (at, step, expected) in cases {
        assert_eq!(stepped_icon(at, step), expected, "{step:?} from {at}");
    }
}

#[test]
fn the_icon_chooser_opens_below_the_list_then_above_its_row_then_over_what_follows() {
    let room = |row_top: f32, list_bottom: f32| Room {
        row_top: px(row_top),
        row_bottom: px(row_top + 40.),
        list_bottom: px(list_bottom),
        height: px(250.),
        window: px(580.),
    };
    let cases = [
        (room(104., 224.), px(228.)),
        (room(424., 504.), px(170.)),
        (room(184., 504.), px(228.)),
        (room(104., 544.), px(148.)),
    ];
    for (room, expected) in cases {
        assert_eq!(chooser_top(room), expected, "{room:?}");
    }
}
