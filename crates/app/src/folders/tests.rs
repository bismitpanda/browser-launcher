use std::collections::BTreeMap;
use std::path::PathBuf;

use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::layout::{Folder, FolderIcon, FolderId, Layout, LayoutError};
use browser_launcher_core::session::SessionError;
use browser_launcher_core::store::EditError;

use super::{delete_label, folder_refusal};

fn in_quillmere(selector: &str) -> ProfileId {
    ProfileId {
        data_dir: PathBuf::from("/srv/wren/.quillmere"),
        selector: selector.into(),
    }
}

fn filed(folders: &[u64]) -> Layout {
    Layout {
        folders: vec![
            Folder {
                id: FolderId(3),
                name: "Tidewater".to_owned(),
                icon: FolderIcon::Leaf,
            },
            Folder {
                id: FolderId(8),
                name: "Kiln".to_owned(),
                icon: FolderIcon::Leaf,
            },
        ],
        filed: folders
            .iter()
            .enumerate()
            .map(|(index, folder)| (in_quillmere(&format!("Profile {index}")), FolderId(*folder)))
            .collect::<BTreeMap<_, _>>(),
        ..Layout::default()
    }
}

fn refused(error: LayoutError) -> SessionError {
    SessionError::Edit(EditError::Layout(error))
}

#[test]
fn deleting_a_folder_holding_no_profile_names_no_count() {
    assert_eq!(delete_label(&filed(&[8, 8]), FolderId(3)), "Delete");
}

#[test]
fn deleting_a_folder_holding_one_profile_names_one_profile() {
    assert_eq!(
        delete_label(&filed(&[8, 3, 8]), FolderId(3)),
        "Delete and unfile 1 profile"
    );
}

#[test]
fn deleting_a_folder_holding_several_profiles_names_how_many_only_of_that_folder() {
    assert_eq!(
        delete_label(&filed(&[8, 3, 8, 8]), FolderId(8)),
        "Delete and unfile 3 profiles"
    );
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
        "Another folder is already named Kiln. Choose a different name."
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
