#[cfg(test)]
mod tests;

use browser_launcher_core::layout::{FolderId, Layout, LayoutError};
use browser_launcher_core::session::SessionError;
use browser_launcher_core::store::EditError;

use crate::notice::edit_line;

#[must_use]
pub fn delete_label(layout: &Layout, folder: FolderId) -> String {
    match layout
        .filed
        .values()
        .filter(|filed| **filed == folder)
        .count()
    {
        0 => "Delete".to_owned(),
        1 => "Delete and unfile 1 profile".to_owned(),
        count => format!("Delete and unfile {count} profiles"),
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
