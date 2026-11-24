#[cfg(test)]
mod tests;

use browser_launcher_core::layout::{FolderIcon, FolderId, Layout, LayoutError};
use browser_launcher_core::session::{SessionError, Step};
use browser_launcher_core::store::EditError;
use gpui_kit::Pixels;

use crate::metrics::{CHOOSER_COLUMNS, SPACE_M, SPACE_XS};
use crate::notice::edit_line;

#[must_use]
pub fn filed_count(layout: &Layout, folder: FolderId) -> usize {
    layout
        .filed
        .values()
        .filter(|filed| **filed == folder)
        .count()
}

#[must_use]
pub fn profile_count(count: usize) -> String {
    if count == 1 {
        "1 profile".to_owned()
    } else {
        format!("{count} profiles")
    }
}

#[must_use]
pub fn undo_line(name: &str, count: usize) -> String {
    match count {
        0 => format!("Deleted “{name}”."),
        1 => format!("Deleted “{name}”. Its profile is still under All."),
        count => format!("Deleted “{name}”. Its {count} profiles are still under All."),
    }
}

#[must_use]
pub fn folder_refusal(error: &SessionError) -> String {
    match error {
        SessionError::Edit(EditError::Layout(LayoutError::BlankName)) => {
            "Give the folder a name.".to_owned()
        }
        SessionError::Edit(EditError::Layout(LayoutError::NameTaken { name })) => {
            format!("Another folder is already named {name}. Choose a different name.")
        }
        other => edit_line(other),
    }
}

#[must_use]
pub fn icon_index(icon: FolderIcon) -> usize {
    FolderIcon::ALL
        .iter()
        .position(|each| *each == icon)
        .unwrap_or_default()
}

#[must_use]
pub fn stepped_icon(at: usize, step: Step) -> usize {
    let wanted = match step {
        Step::Left => at.checked_sub(1),
        Step::Right => Some(at + 1),
        Step::Up => at.checked_sub(CHOOSER_COLUMNS),
        Step::Down => Some(at + CHOOSER_COLUMNS),
    };
    wanted
        .filter(|index| *index < FolderIcon::ALL.len())
        .unwrap_or(at)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub row_top: Pixels,
    pub row_bottom: Pixels,
    pub list_bottom: Pixels,
    pub height: Pixels,
    pub window: Pixels,
}

#[must_use]
pub fn chooser_top(room: Room) -> Pixels {
    let below_list = room.list_bottom + SPACE_XS;
    let above_row = room.row_top - SPACE_XS - room.height;
    if below_list + room.height + SPACE_M <= room.window {
        below_list
    } else if above_row >= SPACE_M {
        above_row
    } else {
        (room.row_bottom + SPACE_XS)
            .min(room.window - SPACE_M - room.height)
            .max(SPACE_M)
    }
}
